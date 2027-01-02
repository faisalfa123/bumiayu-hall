use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::Command;

use crate::ai_engine::{
    call_free_ai_with_guardrail, probe_router_models, AiCallOutcome, ChatTurn, ReqwestAiTransport,
    RATE_LIMIT_MSG,
};
use crate::bridge::{
    confirm_draft_with_master, detect_chat_save_confirmation, enforce_anti_hallucination_reply,
    extract_ai_drafts_block, fetch_bridge_directory_users, fetch_bridge_meta_for_profile,
    fetch_bridge_meta_with_master, fetch_bridge_read_context,
    fetch_bridge_read_context_for_device, get_decrypted_master_token, match_instant_app_launch,
    parse_and_store_local_drafts_for_profile, probe_bridge_app, probe_bridge_master_app,
    resolve_bridge_url, store_ai_extracted_drafts, verify_bridge_user_credentials,
    BridgeProbeResult, ConfirmDraftRequest, PendingDraftView,
};
use crate::config::save_config;
use crate::db::{
    AiSettingsView, BridgeAppRow, BridgeDeviceSessionView, BridgeMasterStatusView,
    BridgeProfileAdminView, BridgeProfilePublicView, UpsertBridgeProfileInput, UpsertModelInput,
};
use crate::deps::{
    control_router_service_for_engine, install_batch_dependencies,
    is_router_unit_active_for_engine, scan_system_dependencies,
};
use crate::is_valid_admin;
use crate::privacy::mask_pii;
use crate::rag::{
    detect_red_flags, is_health_query, search_local_kb, search_whitelisted_medical_web,
    MedicalCitation, MEDICAL_DISCLAIMER,
};
use crate::state::AppState;

fn extract_device_token(headers: &HeaderMap) -> String {
    headers
        .get("x-device-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("")
        .to_string()
}

fn anonymous_rate_key(headers: &HeaderMap) -> String {
    let raw = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("local-client");
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"bh_anon_");
    h.update(raw.as_bytes());
    let digest = h.finalize();
    digest
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}

pub async fn chat_status_handler(State(state): State<AppState>) -> impl IntoResponse {
    let settings = state.hall_db.get_ai_settings().ok();
    let models = state.hall_db.list_models_with_usage().unwrap_or_default();
    let zero_id = settings.as_ref().map(|s| s.zero_id_enabled).unwrap_or(true);
    let chat_ai_enabled = settings
        .as_ref()
        .map(|s| s.chat_ai_enabled && s.ai_engine_kind != "none")
        .unwrap_or(true);
    let any_enabled = models.iter().any(|m| m.enabled && m.tier == "free");
    let hybrid_enabled = settings
        .as_ref()
        .map(|s| s.hybrid_direct_fallback)
        .unwrap_or(false);
    let has_direct_ready = hybrid_enabled
        && models.iter().any(|m| {
            m.enabled
                && m.tier == "free"
                && m.route_mode == "direct_openai"
                && m.api_key_set
                && m.guard_status == "Siap (Rp0)"
        });
    let has_router_ready = models.iter().any(|m| {
        m.enabled
            && m.tier == "free"
            && m.route_mode == "9router_go"
            && m.guard_status == "Siap (Rp0)"
    });

    // White-label strictly: NEVER return model, provider, or router names!
    let (status_label, ready) = if !chat_ai_enabled {
        ("Nonaktif", false)
    } else if !any_enabled {
        ("Belum Aktif", false)
    } else if has_direct_ready {
        ("Siap", true)
    } else if has_router_ready {
        if let Some(ref s) = settings {
            let key_opt = state
                .hall_db
                .decrypt_secret(&s.router_api_key_enc)
                .ok()
                .filter(|k| !k.trim().is_empty());
            let probe =
                probe_router_models(&state.http_client, &s.router_base_url, key_opt.as_deref(), 1500)
                    .await;
            if probe.auth_ok && !probe.models.is_empty() {
                ("Siap", true)
            } else {
                ("Belum Terhubung", false)
            }
        } else {
            ("Belum Terhubung", false)
        }
    } else {
        let has_conn_error = models.iter().any(|m| {
            if !m.enabled || m.tier != "free" {
                return false;
            }
            let err = m.last_error.to_ascii_lowercase();
            !err.is_empty()
                && !err.contains("kuota")
                && !err.contains("batas aman")
                && !err.contains("429")
                && !err.contains("rate limit")
                && !err.contains("billing")
        });
        if has_conn_error {
            ("Belum Terhubung", false)
        } else {
            ("Batas Kuota", false)
        }
    };

    Json(json!({
        "status": status_label,
        "ready": ready,
        "zero_id": zero_id,
        "chat_ai_enabled": chat_ai_enabled
    }))
}

fn extract_profile_token(headers: &HeaderMap) -> String {
    headers
        .get("x-profile-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("")
        .to_string()
}

#[derive(Deserialize)]
pub struct ChatRequestBody {
    pub message: String,
    #[serde(default)]
    pub profile_name: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub history: Vec<ChatTurn>,
}

pub async fn chat_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ChatRequestBody>,
) -> impl IntoResponse {
    let raw_msg = body.message.trim();
    if raw_msg.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Pesan tidak boleh kosong." })),
        );
    }

    let settings = match state.hall_db.get_ai_settings() {
        Ok(s) => s,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Konfigurasi asisten belum siap." })),
            );
        }
    };

    if !settings.chat_ai_enabled || settings.ai_engine_kind == "none" {
        return (
            StatusCode::OK,
            Json(json!({
                "status_label": "Nonaktif",
                "reply": "Asisten Chat AI sedang dinonaktifkan oleh Admin. Anda dapat mengaktifkannya kembali lewat Pengaturan Admin.",
                "app_card": Value::Null,
                "drafts": [],
                "red_flag": Value::Null,
                "citations": [],
                "disclaimer": Value::Null,
                "redactions_count": 0,
                "ai_called": false,
                "tokens_used": 0,
                "quota_exhausted": false,
                "confirmed_now": false
            })),
        );
    }

    // Anonymous rate limiting per session/IP hash
    let anon_key = anonymous_rate_key(&headers);
    if !state
        .rate_limiter
        .allow(&anon_key, settings.per_user_rpm_limit)
    {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "status_label": "Siap",
                "reply": RATE_LIMIT_MSG,
                "ai_called": false,
                "quota_exhausted": false,
                "rate_limited": true
            })),
        );
    }

    let master_active = state.hall_db.has_any_master_bridge_configured();
    let master_bugar = get_decrypted_master_token(&state.hall_db, "bugar").is_some();
    let master_dm = get_decrypted_master_token(&state.hall_db, "dompetmungil").is_some();
    let device_session = state
        .hall_db
        .verify_device_session(&extract_device_token(&headers));
    let device_session_id = device_session
        .as_ref()
        .map(|d| d.id.as_str())
        .unwrap_or("");

    // 0. Resolve active Bridge profile & enforce optional PIN lock ONLY when Master Bridge is not active
    let active_profile = if master_active {
        None
    } else if let Some(pid) = body
        .profile_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match state.hall_db.get_bridge_profile(pid) {
            Ok(Some(p)) => Some(p),
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({
                        "ok": false,
                        "error": "Profil Bridge tidak ditemukan. Pilih profil yang aktif."
                    })),
                );
            }
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "ok": false, "error": e })),
                );
            }
        }
    } else {
        state.hall_db.get_default_bridge_profile().ok().flatten()
    };

    if let Some(ref p) = active_profile {
        if !p.pin_hash.trim().is_empty() {
            let ptok = extract_profile_token(&headers);
            if !state.hall_db.verify_profile_session(&p.id, &ptok) {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({
                        "ok": false,
                        "needs_profile_unlock": true,
                        "profile_id": p.id,
                        "message": "Masukkan PIN profil untuk menggunakan Bridge akun ini."
                    })),
                );
            }
        }
    }

    let active_profile_id = active_profile
        .as_ref()
        .map(|p| p.id.as_str())
        .unwrap_or("");
    let bugar_label_owned = if master_bugar {
        if let Some(ref dev) = device_session {
            if !dev.bugar_display_name.trim().is_empty() {
                dev.bugar_display_name.trim().to_string()
            } else if !dev.bugar_username.trim().is_empty() {
                dev.bugar_username.trim().to_string()
            } else {
                "Belum login Bugar (belum tersimpan)".to_string()
            }
        } else {
            "Belum login Bugar (belum tersimpan)".to_string()
        }
    } else {
        active_profile
            .as_ref()
            .map(|p| {
                if !p.bugar_account_label.trim().is_empty() {
                    p.bugar_account_label.trim().to_string()
                } else {
                    p.display_name.trim().to_string()
                }
            })
            .unwrap_or_default()
    };
    let dm_label_owned = if master_dm {
        if let Some(ref dev) = device_session {
            if !dev.dm_display_name.trim().is_empty() {
                dev.dm_display_name.trim().to_string()
            } else if !dev.dm_username.trim().is_empty() {
                dev.dm_username.trim().to_string()
            } else {
                "Belum login DompetMungil (belum tersimpan)".to_string()
            }
        } else {
            "Belum login DompetMungil (belum tersimpan)".to_string()
        }
    } else {
        active_profile
            .as_ref()
            .map(|p| {
                if !p.dm_account_label.trim().is_empty() {
                    p.dm_account_label.trim().to_string()
                } else {
                    p.display_name.trim().to_string()
                }
            })
            .unwrap_or_default()
    };
    let bugar_label = bugar_label_owned.as_str();
    let dm_label = dm_label_owned.as_str();
    let dm_default_account_id = if master_dm {
        device_session
            .as_ref()
            .map(|d| d.dm_default_wallet_id.as_str())
            .unwrap_or("")
    } else {
        active_profile
            .as_ref()
            .map(|p| p.dm_default_account_id.as_str())
            .unwrap_or("")
    };
    let dm_default_account_name = if master_dm {
        device_session
            .as_ref()
            .map(|d| d.dm_default_wallet_name.as_str())
            .unwrap_or("")
    } else {
        active_profile
            .as_ref()
            .map(|p| p.dm_default_account_name.as_str())
            .unwrap_or("")
    };

    // 1. Instant App Launcher (0 AI Tokens!)
    let (tiles, tile_health) = {
        let cfg = state.config.read().await;
        let cache = state.cache.read().await;
        (cfg.tiles.clone(), cache.tile_health.clone())
    };
    let bridge_apps = state.hall_db.list_bridge_apps().unwrap_or_default();
    if let Some(app_card) = match_instant_app_launch(raw_msg, &tiles, &bridge_apps, &tile_health) {
        let reply_msg = if app_card.running {
            format!(
                "{} aktif dan siap dibuka langsung di dalam Bumiayu Hall.",
                app_card.name
            )
        } else {
            format!(
                "{} sedang mati. Klik tombol di bawah untuk menyalakan layanan dan membukanya di Bumiayu Hall.",
                app_card.name
            )
        };
        return (
            StatusCode::OK,
            Json(json!({
                "status_label": "Siap",
                "reply": reply_msg,
                "app_card": app_card,
                "drafts": [],
                "red_flag": Value::Null,
                "citations": [],
                "disclaimer": Value::Null,
                "redactions_count": 0,
                "ai_called": false,
                "tokens_used": 0,
                "quota_exhausted": false,
                "confirmed_now": false,
                "profile_id": active_profile_id
            })),
        );
    }

    // 1b. Hybrid Seamless Confirmation (only executes if PENDING drafts already exist for active device/profile!)
    if let Some(target_filter) = detect_chat_save_confirmation(raw_msg) {
        let pending_rows = if master_active {
            state
                .hall_db
                .list_pending_drafts_for_device(device_session_id, 1800)
                .unwrap_or_default()
        } else {
            state
                .hall_db
                .list_pending_drafts_for_profile(active_profile_id, 1800)
                .unwrap_or_default()
        };
        let matching: Vec<_> = pending_rows
            .into_iter()
            .filter(|d| match target_filter {
                Some(target) => d.target_app == target,
                None => true,
            })
            .collect();
        if !matching.is_empty() {
            let mut updated_views: Vec<PendingDraftView> = Vec::new();
            let mut ok_msgs: Vec<String> = Vec::new();
            let mut fail_msgs: Vec<String> = Vec::new();
            let mut needs_login_app: Option<String> = None;
            let mut pending_login_ids: Vec<String> = Vec::new();
            for row in matching {
                let (_, res) = confirm_draft_with_master(
                    &state.http_client,
                    &state.hall_db,
                    &row.id,
                    ConfirmDraftRequest::default(),
                    device_session.as_ref(),
                    active_profile.as_ref(),
                )
                .await;
                if res.ok {
                    ok_msgs.push(format!("{}: {}", row.title, res.message));
                } else {
                    if res.needs_app_login == Some(true) {
                        if needs_login_app.is_none() {
                            needs_login_app = res.login_app.clone();
                        }
                        pending_login_ids.push(row.id.clone());
                    }
                    fail_msgs.push(format!("{}: {}", row.title, res.message));
                }
                if let Ok(Some(fresh)) = state.hall_db.get_draft(&row.id) {
                    updated_views.push(PendingDraftView::from_row(&fresh));
                }
            }
            let reply_text = if !ok_msgs.is_empty() && fail_msgs.is_empty() {
                format!(
                    "Berhasil dikirim ke aplikasi tujuan:\n- {}",
                    ok_msgs.join("\n- ")
                )
            } else if needs_login_app.is_some() && ok_msgs.is_empty() {
                let app_label = if needs_login_app.as_deref() == Some("dompetmungil") {
                    "DompetMungil"
                } else {
                    "Bugar"
                };
                format!(
                    "Anda belum login ke akun {app_label}. Catatan belum tersimpan ke database. Silakan login pada dialog yang muncul agar draft langsung tersimpan otomatis."
                )
            } else if !ok_msgs.is_empty() {
                format!(
                    "Sebagian tersimpan:\n- {}\nGagal disimpan:\n- {}",
                    ok_msgs.join("\n- "),
                    fail_msgs.join("\n- ")
                )
            } else {
                format!(
                    "Belum berhasil menyimpan catatan:\n- {}",
                    fail_msgs.join("\n- ")
                )
            };
            let mut resp_obj = json!({
                "status_label": "Siap",
                "reply": reply_text,
                "app_card": Value::Null,
                "drafts": updated_views,
                "red_flag": Value::Null,
                "citations": [],
                "disclaimer": Value::Null,
                "redactions_count": 0,
                "ai_called": false,
                "tokens_used": 0,
                "quota_exhausted": false,
                "confirmed_now": !ok_msgs.is_empty(),
                "profile_id": active_profile_id
            });
            if let Some(app_name) = needs_login_app {
                resp_obj["needs_app_login"] = json!(true);
                resp_obj["login_app"] = json!(app_name);
                resp_obj["pending_draft_ids"] = json!(pending_login_ids);
            }
            return (StatusCode::OK, Json(resp_obj));
        }
    }

    // 2. Local Red-Flag Emergency Detection
    let red_flag = detect_red_flags(raw_msg);
    let health_mode = red_flag.is_some() || is_health_query(raw_msg);

    // 3. Zero-ID PII Masking before ANY outbound call (includes active profile or linked device account names!)
    let mut known_names: Vec<&str> = Vec::new();
    if let Some(n) = body.profile_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        known_names.push(n);
    }
    if let Some(ref p) = active_profile {
        if !p.display_name.trim().is_empty() {
            known_names.push(p.display_name.trim());
        }
        if !p.bugar_account_label.trim().is_empty() {
            known_names.push(p.bugar_account_label.trim());
        }
        if !p.dm_account_label.trim().is_empty() {
            known_names.push(p.dm_account_label.trim());
        }
    }
    if let Some(ref dev) = device_session {
        for s in [
            dev.bugar_display_name.trim(),
            dev.bugar_username.trim(),
            dev.dm_display_name.trim(),
            dev.dm_username.trim(),
        ] {
            if !s.is_empty() {
                known_names.push(s);
            }
        }
    }
    let mask_res = if settings.zero_id_enabled {
        mask_pii(raw_msg, &known_names)
    } else {
        crate::privacy::MaskResult {
            masked_text: raw_msg.to_string(),
            redactions_count: 0,
            redacted_types: Vec::new(),
        }
    };

    // 4. Health RAG (SQLite FTS5 + strict whitelisted live web search)
    let mut citations: Vec<MedicalCitation> = Vec::new();
    if health_mode {
        citations.extend(search_local_kb(&state.hall_db, &mask_res.masked_text, 3));
        if settings.medical_web_search_enabled {
            let web_hits = search_whitelisted_medical_web(
                &state.http_client,
                &state.hall_db,
                &mask_res.masked_text,
            )
            .await;
            citations.extend(web_hits);
        }
    }

    // 4b. On-demand Zero-ID read context from connected Bridge v1 apps
    let bridge_read_ctx = if master_active {
        fetch_bridge_read_context_for_device(
            &state.http_client,
            &state.hall_db,
            device_session.as_ref(),
            raw_msg,
        )
        .await
    } else {
        fetch_bridge_read_context(
            &state.http_client,
            &state.hall_db,
            active_profile.as_ref(),
            raw_msg,
        )
        .await
    };

    // 5. Build grounded system prompt (never mention internal router/model names)
    let mut sys_prompt = String::from(
        "Kamu adalah Asisten Bumiayu Hall yang ramah, ringkas, dan berbicara dalam Bahasa Indonesia. \
         Jangan pernah menyebut nama penyedia, model, atau router AI apa pun. \
         Jangan meminta atau mengulangi data pribadi sensitif. \
         ATURAN WAJIB ANTI-HALUSINASI: DILARANG mengklaim 'sudah tersimpan', 'sudah saya masukkan', 'sudah tercatat', atau 'berhasil disimpan' \
         karena penyimpanan ke Bugar atau DompetMungil HANYA dilakukan backend setelah pengguna menekan tombol Konfirmasi & Simpan atau membalas persetujuan atas Kartu Verifikasi. \
         Jika pengguna menceritakan makanan, minuman, olahraga, kardio, berat badan, tidur, atau pengeluaran/pemasukan (termasuk jika pengguna berkata 'masukkan ke bugar/dompetmungil' merujuk riwayat chat namun belum ada Kartu Verifikasi), \
         sertakan blok JSON di akhir jawaban tepat dalam tag <bh_drafts>[...]</bh_drafts> tanpa teks tambahan setelah tag penutup. \
         Skema objek di dalam array: \
         - Bugar food: {\"target_app\":\"bugar\",\"draft_type\":\"food\",\"food_name\":\"...\",\"meal_type\":\"breakfast|lunch|dinner|snack\",\"serving_count\":1,\"serving_unit\":\"porsi\",\"calories\":450,\"protein_g\":15,\"carbs_g\":55,\"fat_g\":18,\"estimated_by_ai\":true} (perkirakan kalori dan makro wajar porsi Indonesia bila tidak disebut). \
         - Bugar workout: {\"target_app\":\"bugar\",\"draft_type\":\"workout\",\"routine_name\":\"...\",\"duration_minutes\":45,\"notes\":\"...\"}. \
         - Bugar cardio: {\"target_app\":\"bugar\",\"draft_type\":\"cardio\",\"activity\":\"Lari\",\"distance_km\":5,\"duration_minutes\":30,\"notes\":\"...\"}. \
         - Bugar body_metric: {\"target_app\":\"bugar\",\"draft_type\":\"body_metric\",\"weight_kg\":68.5}. \
         - Bugar habit: {\"target_app\":\"bugar\",\"draft_type\":\"habit\",\"water_ml\":250,\"sleep_hours\":7.5} (bila disebut 'air putih' tanpa volume, isi water_ml: 250). \
         - DompetMungil: {\"target_app\":\"dompetmungil\",\"draft_type\":\"expense|income|transfer\",\"amount\":18000,\"note\":\"...\",\"account_id\":\"...\",\"category_id\":\"...\"} (cocokkan account_id/category_id dari konteks bila tersedia). \
         Di teks biasa di luar tag <bh_drafts>, beri tahu secara singkat bahwa Kartu Verifikasi sudah disiapkan untuk dicek dan dikonfirmasi pengguna.",
    );
    if health_mode {
        sys_prompt.push_str(
            "\nBerikan edukasi kesehatan umum yang aman, bukan diagnosis atau resep obat. \
              Sarankan pemeriksaan tenaga kesehatan profesional bila keluhan berlanjut.",
        );
        if !citations.is_empty() {
            sys_prompt.push_str("\nReferensi terverifikasi:\n");
            for c in citations.iter().take(4) {
                sys_prompt.push_str(&format!("- [{}] {}: {}\n", c.domain, c.title, c.snippet));
            }
        }
    }
    if let Some(ref bctx) = bridge_read_ctx {
        sys_prompt.push_str("\nKonteks akun aktif (Zero-ID, baca saja):\n");
        sys_prompt.push_str(bctx);
    }

    // Mask history turns too when zero-id enabled
    let safe_history: Vec<ChatTurn> = body
        .history
        .iter()
        .map(|t| {
            if settings.zero_id_enabled {
                ChatTurn {
                    role: t.role.clone(),
                    content: mask_pii(&t.content, &known_names).masked_text,
                }
            } else {
                t.clone()
            }
        })
        .collect();

    // 6. Dispatch via Guarded Hybrid Free-Only Engine
    let transport = ReqwestAiTransport {
        client: state.http_client.clone(),
    };
    let ai_out = call_free_ai_with_guardrail(
        &state.hall_db,
        &transport,
        &sys_prompt,
        &safe_history,
        &mask_res.masked_text,
    )
    .await;

    let (reply_text, drafts, quota_exhausted) = match ai_out {
        AiCallOutcome::Success { reply, .. } => {
            let (clean_reply, ai_items) = extract_ai_drafts_block(&reply);
            let mut created = store_ai_extracted_drafts(
                &state.hall_db,
                &ai_items,
                active_profile_id,
                device_session_id,
                bugar_label,
                dm_label,
                dm_default_account_id,
                dm_default_account_name,
            );
            let local_drafts = parse_and_store_local_drafts_for_profile(
                &state.hall_db,
                raw_msg,
                active_profile_id,
                device_session_id,
                bugar_label,
                dm_label,
                dm_default_account_id,
                dm_default_account_name,
            );
            for ld in local_drafts {
                let dup = created
                    .iter()
                    .any(|d| d.target_app == ld.target_app && d.draft_type == ld.draft_type);
                if dup {
                    let _ = state.hall_db.delete_draft(&ld.id);
                } else {
                    created.push(ld);
                }
            }
            let guarded_reply = enforce_anti_hallucination_reply(&clean_reply, created.len(), false);
            (guarded_reply, created, false)
        }
        AiCallOutcome::Exhausted {
            friendly_message, ..
        } => {
            let local_drafts = parse_and_store_local_drafts_for_profile(
                &state.hall_db,
                raw_msg,
                active_profile_id,
                device_session_id,
                bugar_label,
                dm_label,
                dm_default_account_id,
                dm_default_account_name,
            );
            let msg = if let Some(ref rf) = red_flag {
                format!("{} {}", rf.title, rf.guidance)
            } else if !local_drafts.is_empty() {
                "Saya sudah menyiapkan Kartu Verifikasi terpisah dari pesan Anda. Periksa detailnya lalu tekan Konfirmasi & Simpan atau balas \"ya simpan\" untuk mengirim ke aplikasi lokal.".to_string()
            } else if !citations.is_empty() {
                let first = &citations[0];
                format!(
                    "Berdasarkan referensi lokal terverifikasi ({}): {}",
                    first.domain, first.snippet
                )
            } else {
                friendly_message
            };
            let guarded = enforce_anti_hallucination_reply(&msg, local_drafts.len(), false);
            (guarded, local_drafts, true)
        }
    };

    // White-label strictly: NEVER include model_id, provider_name, or router URL!
    (
        StatusCode::OK,
        Json(json!({
            "status_label": if quota_exhausted { "Belum Terhubung" } else { "Siap" },
            "reply": reply_text,
            "app_card": Value::Null,
            "drafts": drafts,
            "red_flag": red_flag,
            "citations": citations,
            "disclaimer": if health_mode { Value::String(MEDICAL_DISCLAIMER.to_string()) } else { Value::Null },
            "redactions_count": mask_res.redactions_count,
            "ai_called": true,
            "quota_exhausted": quota_exhausted,
            "confirmed_now": false,
            "profile_id": active_profile_id
        })),
    )
}

pub async fn ensure_app_running_handler(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    let clean_slug = slug.trim().to_ascii_lowercase();
    if !clean_slug
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": "Slug aplikasi tidak valid." })),
        );
    }

    let unit_candidates = [
        format!("bumiayu-{clean_slug}.service"),
        format!("{clean_slug}.service"),
    ];

    if state.manager_env.can_mutate() {
        for unit in unit_candidates {
            let active = Command::new("systemctl")
                .args(["is-active", "--quiet", &unit])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if active {
                return (
                    StatusCode::OK,
                    Json(json!({
                        "ok": true,
                        "slug": clean_slug,
                        "running": true,
                        "started": false,
                        "message": "Aplikasi sudah aktif."
                    })),
                );
            }
            let unit_exists = std::path::Path::new(&format!("/etc/systemd/system/{unit}")).exists();
            if unit_exists {
                let start_ok = Command::new("systemctl")
                    .args(["start", &unit])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if start_ok {
                    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                    return (
                        StatusCode::OK,
                        Json(json!({
                            "ok": true,
                            "slug": clean_slug,
                            "running": true,
                            "started": true,
                            "message": format!("Layanan {unit} berhasil dinyalakan.")
                        })),
                    );
                }
            }
        }
    }

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "slug": clean_slug,
            "running": false,
            "started": false,
            "message": "Membuka aplikasi di Ruang Kerja Bumiayu Hall (mode baca-saja atau layanan eksternal)."
        })),
    )
}

pub async fn confirm_draft_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<ConfirmDraftRequest>,
) -> impl IntoResponse {
    let draft = match state.hall_db.get_draft(&id) {
        Ok(Some(d)) => d,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "ok": false,
                    "status": "NOT_FOUND",
                    "message": "Draft verifikasi tidak ditemukan."
                })),
            );
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "ok": false,
                    "status": "ERROR",
                    "message": e
                })),
            );
        }
    };

    let master_for_app = get_decrypted_master_token(&state.hall_db, &draft.target_app).is_some();
    if master_for_app {
        let device_session = state
            .hall_db
            .verify_device_session(&extract_device_token(&headers));
        if !draft.device_session_id.trim().is_empty() {
            match device_session.as_ref() {
                Some(dev) if dev.id == draft.device_session_id.trim() => {}
                Some(_) => {
                    return (
                        StatusCode::CONFLICT,
                        Json(json!({
                            "ok": false,
                            "status": "DEVICE_MISMATCH",
                            "message": "Draft ini dibuat pada sesi perangkat berbeda."
                        })),
                    );
                }
                None => {}
            }
        }
        let (status_code, resp) = confirm_draft_with_master(
            &state.http_client,
            &state.hall_db,
            &id,
            req,
            device_session.as_ref(),
            None,
        )
        .await;
        let code = StatusCode::from_u16(status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        return (code, Json(json!(resp)));
    }

    if !draft.profile_id.trim().is_empty() {
        if let Some(req_pid) = req
            .profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !req_pid.eq_ignore_ascii_case(draft.profile_id.trim()) {
                return (
                    StatusCode::CONFLICT,
                    Json(json!({
                        "ok": false,
                        "status": "PROFILE_MISMATCH",
                        "message": "Draft ini milik profil akun berbeda. Beralih ke profil yang sesuai sebelum menyimpan."
                    })),
                );
            }
        }
    }

    let profile = if !draft.profile_id.trim().is_empty() {
        state
            .hall_db
            .get_bridge_profile(draft.profile_id.trim())
            .ok()
            .flatten()
    } else if let Some(req_pid) = req
        .profile_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        state.hall_db.get_bridge_profile(req_pid).ok().flatten()
    } else {
        state.hall_db.get_default_bridge_profile().ok().flatten()
    };

    if let Some(ref p) = profile {
        if !p.pin_hash.trim().is_empty() {
            let ptok = extract_profile_token(&headers);
            if !state.hall_db.verify_profile_session(&p.id, &ptok) {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({
                        "ok": false,
                        "status": "LOCKED",
                        "needs_profile_unlock": true,
                        "profile_id": p.id,
                        "message": "Masukkan PIN profil untuk mengonfirmasi draft ini."
                    })),
                );
            }
        }
    }

    let (status_code, resp) = confirm_draft_with_master(
        &state.http_client,
        &state.hall_db,
        &id,
        req,
        None,
        profile.as_ref(),
    )
    .await;
    let code = StatusCode::from_u16(status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (code, Json(json!(resp)))
}

pub async fn cancel_draft_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match state.hall_db.get_draft(&id) {
        Ok(Some(_)) => {
            if let Err(e) = state
                .hall_db
                .update_draft_status(&id, "CANCELLED", "", None)
            {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "ok": false, "message": e })),
                );
            }
            (
                StatusCode::OK,
                Json(json!({ "ok": true, "status": "CANCELLED", "message": "Draft dibatalkan." })),
            )
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "message": "Draft tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": e })),
        ),
    }
}

pub async fn bridge_profiles_public_handler(State(state): State<AppState>) -> impl IntoResponse {
    let profiles: Vec<BridgeProfilePublicView> = state
        .hall_db
        .list_bridge_profiles()
        .unwrap_or_default()
        .iter()
        .map(BridgeProfilePublicView::from)
        .collect();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "profiles": profiles
        })),
    )
}

#[derive(Deserialize)]
pub struct UnlockProfileBody {
    pub pin: String,
}

pub async fn bridge_profile_unlock_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UnlockProfileBody>,
) -> impl IntoResponse {
    let profile = match state.hall_db.get_bridge_profile(&id) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Profil Bridge tidak ditemukan." })),
            );
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": e })),
            );
        }
    };

    if profile.pin_hash.trim().is_empty() {
        return (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "profile_token": "",
                "profile": BridgeProfilePublicView::from(&profile),
                "message": "Profil ini tidak menggunakan PIN."
            })),
        );
    }

    if !crate::auth::verify_password(body.pin.trim(), &profile.pin_hash) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "message": "PIN profil salah." })),
        );
    }

    match state.hall_db.create_profile_session(&profile.id) {
        Ok(tok) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "profile_token": tok,
                "profile": BridgeProfilePublicView::from(&profile)
            })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": e })),
        ),
    }
}

pub async fn bridge_profile_meta_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let profile = match state.hall_db.get_bridge_profile(&id) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "message": "Profil Bridge tidak ditemukan." })),
            );
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": e })),
            );
        }
    };

    if !profile.pin_hash.trim().is_empty() {
        let ptok = extract_profile_token(&headers);
        if !state.hall_db.verify_profile_session(&profile.id, &ptok) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({
                    "ok": false,
                    "needs_profile_unlock": true,
                    "profile_id": profile.id,
                    "message": "Masukkan PIN profil untuk memuat daftar dompet dan kategori."
                })),
            );
        }
    }

    let (accounts, categories) =
        fetch_bridge_meta_for_profile(&state.http_client, &state.hall_db, &profile).await;
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "profile_id": profile.id,
            "default_account_id": profile.dm_default_account_id,
            "default_account_name": profile.dm_default_account_name,
            "accounts": accounts,
            "categories": categories
        })),
    )
}

// ============================================================
// ADMIN-ONLY ENDPOINTS (ALL locked behind X-Admin-Token!)
// ============================================================

fn unauthorized_json() -> (StatusCode, Json<Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "Akses ditolak: token Admin diperlukan." })),
    )
}

pub async fn admin_ai_overview_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let settings = match state.hall_db.get_ai_settings() {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e })),
            )
        }
    };
    let models = state.hall_db.list_models_with_usage().unwrap_or_default();
    let usage = state.hall_db.get_token_usage_summary().ok();
    let bridge_apps = state.hall_db.list_bridge_apps().unwrap_or_default();
    let bridge_profiles: Vec<BridgeProfileAdminView> = state
        .hall_db
        .list_bridge_profiles()
        .unwrap_or_default()
        .iter()
        .map(BridgeProfileAdminView::from)
        .collect();
    let bridge_master: Vec<BridgeMasterStatusView> = state
        .hall_db
        .list_bridge_master_configs()
        .unwrap_or_default()
        .iter()
        .map(BridgeMasterStatusView::from)
        .collect();
    let bridge_devices: Vec<BridgeDeviceSessionView> = state
        .hall_db
        .list_active_device_sessions()
        .unwrap_or_default();
    let key_opt = state
        .hall_db
        .decrypt_secret(&settings.router_api_key_enc)
        .ok()
        .filter(|k| !k.trim().is_empty());
    let probe =
        probe_router_models(&state.http_client, &settings.router_base_url, key_opt.as_deref(), 2000)
            .await;
    let router_active =
        is_router_unit_active_for_engine(&settings.ai_engine_kind, &state.manager_env);

    (
        StatusCode::OK,
        Json(json!({
            "settings": AiSettingsView::from(&settings),
            "models": models,
            "usage_summary": usage,
            "bridge_apps": bridge_apps,
            "bridge_profiles": bridge_profiles,
            "bridge_master": bridge_master,
            "bridge_devices": bridge_devices,
            "router_health": {
                "endpoint": probe.endpoint,
                "service_active": router_active,
                "reachable": probe.reachable,
                "auth_ok": probe.auth_ok,
                "status_code": probe.status_code,
                "models_count": probe.models.len(),
                "models_found": probe.models,
                "combo_models": probe.combo_models,
                "message": probe.message
            }
        })),
    )
}

#[derive(Deserialize)]
pub struct UpdateAiSettingsBody {
    pub router_base_url: String,
    #[serde(default)]
    pub router_api_key: Option<String>,
    #[serde(default)]
    pub clear_router_key: Option<bool>,
    pub hybrid_direct_fallback: bool,
    pub auto_switch_threshold_pct: i64,
    pub per_user_rpm_limit: i64,
    pub zero_id_enabled: bool,
    pub medical_web_search_enabled: bool,
    pub server_access_mode: String,
    #[serde(default)]
    pub publish_domain: String,
    #[serde(default)]
    pub chat_ai_enabled: Option<bool>,
    #[serde(default)]
    pub ai_engine_kind: Option<String>,
    #[serde(default)]
    pub ai_bind_mode: Option<String>,
    #[serde(default)]
    pub ai_bind_host: Option<String>,
}

pub async fn admin_update_ai_settings_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpdateAiSettingsBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let mut updated = match state.hall_db.save_ai_settings(
        &body.router_base_url,
        body.router_api_key.as_deref(),
        body.clear_router_key.unwrap_or(false),
        body.hybrid_direct_fallback,
        body.auto_switch_threshold_pct,
        body.per_user_rpm_limit,
        body.zero_id_enabled,
        body.medical_web_search_enabled,
        &body.server_access_mode,
        &body.publish_domain,
    ) {
        Ok(s) => s,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    };

    if body.chat_ai_enabled.is_some()
        || body.ai_engine_kind.is_some()
        || body.ai_bind_mode.is_some()
        || body.ai_bind_host.is_some()
    {
        let next_enabled = body.chat_ai_enabled.unwrap_or(updated.chat_ai_enabled);
        let next_engine = body
            .ai_engine_kind
            .as_deref()
            .unwrap_or(&updated.ai_engine_kind);
        let next_bind_mode = body
            .ai_bind_mode
            .as_deref()
            .unwrap_or(&updated.ai_bind_mode);
        let next_bind_host = body
            .ai_bind_host
            .as_deref()
            .unwrap_or(&updated.ai_bind_host);
        if let Ok(opt_upd) = state.hall_db.save_ai_options(
            next_enabled,
            next_engine,
            next_bind_mode,
            next_bind_host,
        ) {
            updated = opt_upd;
        }
    }

    // Sync server_access_mode with config.yaml reverse_proxy safely
    {
        let mut cfg = state.config.write().await;
        if (updated.server_access_mode == "publish" || updated.ai_bind_mode == "publish")
            && !updated.publish_domain.trim().is_empty()
        {
            cfg.reverse_proxy.enabled = true;
            cfg.reverse_proxy.base_domain = updated.publish_domain.trim().to_string();
        } else if updated.server_access_mode == "private" && updated.ai_bind_mode != "publish" {
            cfg.reverse_proxy.enabled = false;
            if !updated.publish_domain.trim().is_empty() {
                cfg.reverse_proxy.base_domain = updated.publish_domain.trim().to_string();
            }
        }
        let _ = save_config(&state.config_path, &cfg);
    }

    let _ = state.hall_db.clear_all_model_cooldowns();

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "settings": AiSettingsView::from(&updated)
        })),
    )
}

#[derive(Deserialize)]
pub struct TestConnectionBody {
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
}

pub async fn admin_test_connection_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TestConnectionBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let settings = match state.hall_db.get_ai_settings() {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "message": e })),
            )
        }
    };
    let base = body
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&settings.router_base_url);
    let key_from_body = body
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let key_opt = if key_from_body.is_some() {
        key_from_body
    } else {
        state
            .hall_db
            .decrypt_secret(&settings.router_api_key_enc)
            .ok()
            .filter(|k| !k.trim().is_empty())
    };

    let probe =
        probe_router_models(&state.http_client, base, key_opt.as_deref(), 4000).await;
    let ok = probe.auth_ok && !probe.models.is_empty();

    (
        StatusCode::OK,
        Json(json!({
            "ok": ok,
            "reachable": probe.reachable,
            "auth_ok": probe.auth_ok,
            "status_code": probe.status_code,
            "endpoint": probe.endpoint,
            "models_count": probe.models.len(),
            "models_found": probe.models,
            "combo_models": probe.combo_models,
            "message": probe.message
        })),
    )
}

#[derive(Deserialize)]
pub struct ApplyBindBody {
    pub ai_bind_mode: String,
    #[serde(default)]
    pub ai_bind_host: String,
    #[serde(default)]
    pub ai_engine_kind: Option<String>,
}

pub async fn admin_apply_bind_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ApplyBindBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let current = match state.hall_db.get_ai_settings() {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": e })),
            )
        }
    };
    let engine = body
        .ai_engine_kind
        .as_deref()
        .unwrap_or(&current.ai_engine_kind);
    let updated = match state.hall_db.save_ai_options(
        current.chat_ai_enabled,
        engine,
        &body.ai_bind_mode,
        &body.ai_bind_host,
    ) {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": e })),
            )
        }
    };

    let apply_msg = match crate::deps::apply_router_bind_mode(
        &updated.ai_bind_mode,
        &updated.ai_bind_host,
        &updated.ai_engine_kind,
        &state.manager_env,
    ) {
        Ok(m) => m,
        Err(e) => e,
    };

    let port = if updated.ai_engine_kind == "9routerx" {
        20128
    } else {
        20130
    };
    let dashboard_url = match updated.ai_bind_mode.as_str() {
        "publish" if !updated.publish_domain.trim().is_empty() => {
            format!("https://9router.{}", updated.publish_domain.trim())
        }
        "tailscale" => {
            let ts_ip = {
                let cache = state.cache.read().await;
                cache
                    .info
                    .as_ref()
                    .and_then(|i| i.tailscale_ip.clone().or_else(|| i.lan_ip.clone()))
            }
            .unwrap_or_else(|| "IP-TAILSCALE".to_string());
            format!("http://{ts_ip}:{port}")
        }
        _ => format!("http://127.0.0.1:{port}"),
    };

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "message": apply_msg,
            "effective_host": updated.ai_bind_host,
            "dashboard_url": dashboard_url,
            "settings": AiSettingsView::from(&updated)
        })),
    )
}

pub async fn admin_upsert_model_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpsertModelInput>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.upsert_model(&body) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "models": state.hall_db.list_models_with_usage().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_delete_model_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.delete_model(&id) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "models": state.hall_db.list_models_with_usage().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_reset_cooldowns_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.clear_all_model_cooldowns() {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "message": "Cooldown dan catatan error sementara seluruh model berhasil direset.",
                "models": state.hall_db.list_models_with_usage().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))),
    }
}

#[derive(Deserialize)]
pub struct ReorderModelsBody {
    pub ordered_ids: Vec<String>,
}

pub async fn admin_reorder_models_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ReorderModelsBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.reorder_models(&body.ordered_ids) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "models": state.hall_db.list_models_with_usage().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

#[derive(Deserialize)]
pub struct UpdateBridgeAppBody {
    pub display_name: String,
    pub app_type: String,
    pub local_url: String,
    pub enabled: bool,
    pub aliases: String,
}

pub async fn admin_update_bridge_app_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(body): Json<UpdateBridgeAppBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let row = BridgeAppRow {
        slug,
        display_name: body.display_name,
        app_type: body.app_type,
        local_url: body.local_url,
        enabled: body.enabled,
        aliases: body.aliases,
    };
    match state.hall_db.upsert_bridge_app(&row) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "bridge_apps": state.hall_db.list_bridge_apps().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

fn list_bridge_profile_admin_views(state: &AppState) -> Vec<BridgeProfileAdminView> {
    state
        .hall_db
        .list_bridge_profiles()
        .unwrap_or_default()
        .iter()
        .map(BridgeProfileAdminView::from)
        .collect()
}

pub async fn admin_upsert_bridge_profile_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpsertBridgeProfileInput>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.upsert_bridge_profile(&body) {
        Ok(row) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "profile": BridgeProfileAdminView::from(&row),
                "profiles": list_bridge_profile_admin_views(&state)
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_update_bridge_profile_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut body): Json<UpsertBridgeProfileInput>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    body.id = id;
    match state.hall_db.upsert_bridge_profile(&body) {
        Ok(row) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "profile": BridgeProfileAdminView::from(&row),
                "profiles": list_bridge_profile_admin_views(&state)
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_delete_bridge_profile_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.delete_bridge_profile(&id) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "profiles": list_bridge_profile_admin_views(&state)
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_test_bridge_profile_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let profile = match state.hall_db.get_bridge_profile(&id) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "error": "Profil Bridge tidak ditemukan." })),
            );
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": e })),
            );
        }
    };

    let bugar_tok = state
        .hall_db
        .decrypt_secret(&profile.bugar_token_enc)
        .ok()
        .unwrap_or_default();
    let bugar_res: BridgeProbeResult = if bugar_tok.trim().is_empty() {
        BridgeProbeResult {
            ok: false,
            app: "bugar".to_string(),
            status_code: 0,
            api_version: String::new(),
            scopes: Vec::new(),
            account_label: profile.bugar_account_label.clone(),
            accounts: Vec::new(),
            categories: Vec::new(),
            message: "Token Bridge Bugar belum diatur.".to_string(),
        }
    } else {
        let base = resolve_bridge_url(&state.hall_db, "bugar", "http://127.0.0.1:8080");
        let res = probe_bridge_app(&state.http_client, &base, "bugar", &bugar_tok).await;
        if res.ok {
            let label = if !res.account_label.trim().is_empty() {
                res.account_label.as_str()
            } else {
                profile.bugar_account_label.as_str()
            };
            let _ = state.hall_db.update_bridge_profile_probe(
                &profile.id,
                "bugar",
                label,
                &res.scopes,
                None,
                None,
            );
        }
        res
    };

    let dm_tok = state
        .hall_db
        .decrypt_secret(&profile.dm_token_enc)
        .ok()
        .unwrap_or_default();
    let dm_res: BridgeProbeResult = if dm_tok.trim().is_empty() {
        BridgeProbeResult {
            ok: false,
            app: "dompetmungil".to_string(),
            status_code: 0,
            api_version: String::new(),
            scopes: Vec::new(),
            account_label: profile.dm_account_label.clone(),
            accounts: Vec::new(),
            categories: Vec::new(),
            message: "Token Bridge DompetMungil belum diatur.".to_string(),
        }
    } else {
        let base = resolve_bridge_url(&state.hall_db, "dompetmungil", "http://127.0.0.1:1100");
        let res = probe_bridge_app(&state.http_client, &base, "dompetmungil", &dm_tok).await;
        if res.ok {
            let label = if !res.account_label.trim().is_empty() {
                res.account_label.as_str()
            } else {
                profile.dm_account_label.as_str()
            };
            let (def_id, def_name) = if profile.dm_default_account_id.trim().is_empty() {
                if let Some(first) = res.accounts.first() {
                    (Some(first.id.as_str()), Some(first.name.as_str()))
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };
            let _ = state.hall_db.update_bridge_profile_probe(
                &profile.id,
                "dompetmungil",
                label,
                &res.scopes,
                def_id,
                def_name,
            );
        }
        res
    };

    let updated = state
        .hall_db
        .get_bridge_profile(&profile.id)
        .ok()
        .flatten()
        .unwrap_or(profile);

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "bugar": bugar_res,
            "dompetmungil": dm_res,
            "profile": BridgeProfileAdminView::from(&updated),
            "profiles": list_bridge_profile_admin_views(&state)
        })),
    )
}

#[derive(Deserialize)]
pub struct TestMaskBody {
    pub text: String,
    #[serde(default)]
    pub profile_name: Option<String>,
}

pub async fn admin_test_mask_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TestMaskBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let names: Vec<&str> = body
        .profile_name
        .as_deref()
        .map(|n| vec![n])
        .unwrap_or_default();
    let res = mask_pii(&body.text, &names);
    (StatusCode::OK, Json(json!(res)))
}

pub async fn admin_list_kb_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    (
        StatusCode::OK,
        Json(json!({
            "items": state.hall_db.list_medical_kb().unwrap_or_default()
        })),
    )
}

#[derive(Deserialize)]
pub struct AddKbBody {
    pub title: String,
    #[serde(default)]
    pub keywords: String,
    pub content: String,
    #[serde(default)]
    pub source_domain: String,
    #[serde(default)]
    pub is_red_flag: bool,
}

pub async fn admin_add_kb_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AddKbBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.add_medical_kb(
        &body.title,
        &body.keywords,
        &body.content,
        &body.source_domain,
        body.is_red_flag,
    ) {
        Ok(item) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "item": item,
                "items": state.hall_db.list_medical_kb().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_delete_kb_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.delete_medical_kb(id) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "items": state.hall_db.list_medical_kb().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_list_whitelist_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    (
        StatusCode::OK,
        Json(json!({
            "items": state.hall_db.list_whitelist().unwrap_or_default()
        })),
    )
}

#[derive(Deserialize)]
pub struct UpsertWhitelistBody {
    pub domain: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_true_flag")]
    pub enabled: bool,
}

fn default_true_flag() -> bool {
    true
}

pub async fn admin_upsert_whitelist_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpsertWhitelistBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state
        .hall_db
        .upsert_whitelist(&body.domain, &body.label, body.enabled)
    {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "items": state.hall_db.list_whitelist().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_delete_whitelist_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(domain): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.delete_whitelist(&domain) {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "items": state.hall_db.list_whitelist().unwrap_or_default()
            })),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))),
    }
}

pub async fn admin_access_status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let settings = state.hall_db.get_ai_settings().ok();
    let cfg = state.config.read().await;
    let info = {
        let cache = state.cache.read().await;
        cache.info.clone()
    };
    let bin_present = |name: &str| {
        Command::new("which")
            .arg(name)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    };
    (
        StatusCode::OK,
        Json(json!({
            "server_access_mode": settings.as_ref().map(|s| s.server_access_mode.as_str()).unwrap_or("private"),
            "publish_domain": settings.as_ref().map(|s| s.publish_domain.as_str()).unwrap_or(""),
            "reverse_proxy": cfg.reverse_proxy,
            "tailscale_ip": info.as_ref().and_then(|i| i.tailscale_ip.clone()),
            "tailscale_dns": info.as_ref().and_then(|i| i.tailscale_dns.clone()),
            "detected_tools": {
                "tailscale": bin_present("tailscale"),
                "cloudflared": bin_present("cloudflared"),
                "caddy": bin_present("caddy"),
                "nginx": bin_present("nginx")
            }
        })),
    )
}

pub async fn admin_deps_scan_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let report = scan_system_dependencies(&state.manager_env);
    (StatusCode::OK, Json(json!(report)))
}

#[derive(Deserialize)]
pub struct InstallDepsBatchBody {
    pub packages: Vec<String>,
    #[serde(default)]
    pub dry_run: bool,
}

pub async fn admin_deps_install_batch_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<InstallDepsBatchBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    if body.packages.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Pilih minimal satu paket untuk dipasang." })),
        );
    }
    let st = state.clone();
    let pkgs = body.packages.clone();
    let dry = body.dry_run;
    tokio::spawn(async move {
        install_batch_dependencies(st, pkgs, dry).await;
    });
    (
        StatusCode::ACCEPTED,
        Json(json!({
            "ok": true,
            "queued": body.packages.len(),
            "dry_run": body.dry_run || !state.manager_env.can_mutate()
        })),
    )
}

#[derive(Deserialize)]
pub struct RouterControlBody {
    pub action: String,
}

pub async fn admin_9router_control_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RouterControlBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let engine_kind = state
        .hall_db
        .get_ai_settings()
        .map(|s| s.ai_engine_kind)
        .unwrap_or_else(|_| "9router_go".to_string());
    match control_router_service_for_engine(&body.action, &engine_kind, &state.manager_env) {
        Ok(msg) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "message": msg })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

// ============================================================
// v2.2.04 Master Bridge Token & Device Session Handlers
// ============================================================

fn list_bridge_master_views(state: &AppState) -> Vec<BridgeMasterStatusView> {
    state
        .hall_db
        .list_bridge_master_configs()
        .unwrap_or_default()
        .iter()
        .map(BridgeMasterStatusView::from)
        .collect()
}

#[derive(Deserialize)]
pub struct UpsertBridgeMasterBody {
    pub app_slug: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub clear_token: Option<bool>,
}

pub async fn admin_upsert_bridge_master_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpsertBridgeMasterBody>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let clear = body.clear_token.unwrap_or(false);
    match state
        .hall_db
        .upsert_bridge_master_config(&body.app_slug, body.token.as_deref(), clear)
    {
        Ok(row) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "master": BridgeMasterStatusView::from(&row),
                "bridge_master": list_bridge_master_views(&state)
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

pub async fn admin_test_bridge_master_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(app): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let slug = app.trim().to_ascii_lowercase();
    if slug != "bugar" && slug != "dompetmungil" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Aplikasi hanya mendukung 'bugar' atau 'dompetmungil'." })),
        );
    }
    let fallback = if slug == "dompetmungil" {
        "http://127.0.0.1:1100"
    } else {
        "http://127.0.0.1:8080"
    };
    let Some(master_tok) = get_decrypted_master_token(&state.hall_db, &slug) else {
        let msg = format!("Token Master Bridge untuk {slug} belum diisi.");
        let _ = state.hall_db.update_bridge_master_probe(&slug, false, &msg, 0);
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "ok": false,
                "probe": {
                    "ok": false,
                    "app": slug,
                    "status_code": 0,
                    "api_version": "",
                    "is_master": false,
                    "scopes": [],
                    "users_count": 0,
                    "message": msg
                },
                "bridge_master": list_bridge_master_views(&state)
            })),
        );
    };
    let base = resolve_bridge_url(&state.hall_db, &slug, fallback);
    let probe = probe_bridge_master_app(&state.http_client, &base, &slug, &master_tok).await;
    let _ = state.hall_db.update_bridge_master_probe(
        &slug,
        probe.ok,
        if probe.ok { "" } else { &probe.message },
        probe.users_count,
    );
    (
        StatusCode::OK,
        Json(json!({
            "ok": probe.ok,
            "probe": probe,
            "bridge_master": list_bridge_master_views(&state)
        })),
    )
}

pub async fn admin_list_bridge_devices_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    let devices = state
        .hall_db
        .list_active_device_sessions()
        .unwrap_or_default();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "devices": devices
        })),
    )
}

pub async fn admin_revoke_bridge_device_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return unauthorized_json();
    }
    match state.hall_db.revoke_device_session(&id) {
        Ok(revoked) => {
            let devices = state
                .hall_db
                .list_active_device_sessions()
                .unwrap_or_default();
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "revoked": revoked,
                    "devices": devices
                })),
            )
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

pub async fn bridge_device_status_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let bugar_master = get_decrypted_master_token(&state.hall_db, "bugar").is_some();
    let dm_master = get_decrypted_master_token(&state.hall_db, "dompetmungil").is_some();
    let master_active = bugar_master || dm_master;
    let raw_tok = extract_device_token(&headers);
    let session = state.hall_db.verify_device_session(&raw_tok);
    let (session_view, peer_devices, peer_count, dm_accounts, dm_categories) =
        if let Some(ref dev) = session {
            let peers = state
                .hall_db
                .list_peer_device_sessions(dev)
                .unwrap_or_default();
            let count = peers.len();
            let (accs, cats) = if dm_master && !dev.dm_account_id.trim().is_empty() {
                fetch_bridge_meta_with_master(&state.http_client, &state.hall_db, &dev.dm_account_id)
                    .await
            } else {
                (Vec::new(), Vec::new())
            };
            (
                Some(BridgeDeviceSessionView::from(dev)),
                peers,
                count,
                accs,
                cats,
            )
        } else {
            (None, Vec::new(), 0, Vec::new(), Vec::new())
        };

    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "master_active": master_active,
            "master_configured": {
                "bugar": bugar_master,
                "dompetmungil": dm_master
            },
            "session": session_view,
            "peer_devices": peer_devices,
            "peer_count": peer_count,
            "dm_accounts": dm_accounts,
            "dm_categories": dm_categories
        })),
    )
}

pub async fn bridge_device_directory_handler(
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let app = query
        .get("app")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if app != "bugar" && app != "dompetmungil" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Parameter 'app' harus 'bugar' atau 'dompetmungil'." })),
        );
    }
    match fetch_bridge_directory_users(&state.http_client, &state.hall_db, &app).await {
        Ok(users) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "app": app,
                "users": users
            })),
        ),
        Err((code, msg)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY);
            (status, Json(json!({ "ok": false, "error": msg })))
        }
    }
}

#[derive(Deserialize)]
pub struct BridgeDeviceLinkBody {
    pub app: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub device_label: Option<String>,
}

pub async fn bridge_device_link_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BridgeDeviceLinkBody>,
) -> impl IntoResponse {
    let app = body.app.trim().to_ascii_lowercase();
    if app != "bugar" && app != "dompetmungil" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Aplikasi hanya mendukung 'bugar' atau 'dompetmungil'." })),
        );
    }
    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Username dan password wajib diisi." })),
        );
    }
    let verified = match verify_bridge_user_credentials(
        &state.http_client,
        &state.hall_db,
        &app,
        username,
        &body.password,
    )
    .await
    {
        Ok(u) => u,
        Err((code, msg)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED);
            return (status, Json(json!({ "ok": false, "error": msg })));
        }
    };

    let existing_session = state
        .hall_db
        .verify_device_session(&extract_device_token(&headers));
    let device_label = body
        .device_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Perangkat Browser");

    let (dm_accounts, dm_categories, default_wallet_id, default_wallet_name) =
        if app == "dompetmungil" {
            let (accs, cats) =
                fetch_bridge_meta_with_master(&state.http_client, &state.hall_db, &verified.id)
                    .await;
            let (wid, wname) = if let Some(ref cur) = existing_session {
                if cur.dm_account_id == verified.id && !cur.dm_default_wallet_id.trim().is_empty() {
                    (
                        cur.dm_default_wallet_id.clone(),
                        cur.dm_default_wallet_name.clone(),
                    )
                } else if let Some(first) = accs.first() {
                    (first.id.clone(), first.name.clone())
                } else {
                    (String::new(), String::new())
                }
            } else if let Some(first) = accs.first() {
                (first.id.clone(), first.name.clone())
            } else {
                (String::new(), String::new())
            };
            (accs, cats, wid, wname)
        } else if let Some(ref cur) = existing_session {
            let (accs, cats) = if !cur.dm_account_id.trim().is_empty() {
                fetch_bridge_meta_with_master(&state.http_client, &state.hall_db, &cur.dm_account_id)
                    .await
            } else {
                (Vec::new(), Vec::new())
            };
            (accs, cats, String::new(), String::new())
        } else {
            (Vec::new(), Vec::new(), String::new(), String::new())
        };

    match state.hall_db.create_or_update_device_session(
        existing_session.as_ref().map(|s| s.id.as_str()),
        device_label,
        &app,
        &verified.id,
        &verified.username,
        &verified.display_name,
        &verified.role,
        &default_wallet_id,
        &default_wallet_name,
    ) {
        Ok((new_raw_tok, session_row)) => {
            let peers = state
                .hall_db
                .list_peer_device_sessions(&session_row)
                .unwrap_or_default();
            let peer_count = peers.len();
            let mut resp = json!({
                "ok": true,
                "session": BridgeDeviceSessionView::from(&session_row),
                "peer_devices": peers,
                "peer_count": peer_count,
                "dm_accounts": dm_accounts,
                "dm_categories": dm_categories
            });
            if let Some(tok) = new_raw_tok {
                resp["device_token"] = json!(tok);
            }
            (StatusCode::OK, Json(resp))
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

#[derive(Deserialize)]
pub struct BridgeDeviceWalletBody {
    pub wallet_id: String,
    #[serde(default)]
    pub wallet_name: Option<String>,
}

pub async fn bridge_device_wallet_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BridgeDeviceWalletBody>,
) -> impl IntoResponse {
    let Some(session) = state
        .hall_db
        .verify_device_session(&extract_device_token(&headers))
    else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": "Sesi perangkat tidak valid atau sudah dicabut." })),
        );
    };
    let wname = body.wallet_name.as_deref().unwrap_or("").trim();
    match state
        .hall_db
        .update_device_wallet(&session.id, body.wallet_id.trim(), wname)
    {
        Ok(Some(updated)) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "session": BridgeDeviceSessionView::from(&updated)
            })),
        ),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Sesi perangkat tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

#[derive(Deserialize)]
pub struct BridgeDeviceUnlinkBody {
    #[serde(default)]
    pub app: String,
}

pub async fn bridge_device_unlink_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BridgeDeviceUnlinkBody>,
) -> impl IntoResponse {
    let Some(session) = state
        .hall_db
        .verify_device_session(&extract_device_token(&headers))
    else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": "Sesi perangkat tidak valid atau sudah dicabut." })),
        );
    };
    let app = body.app.trim().to_ascii_lowercase();
    match state.hall_db.unlink_device_app(&session.id, &app) {
        Ok(updated_opt) => {
            let revoked = app == "all" || app.is_empty();
            let view = updated_opt
                .as_ref()
                .filter(|r| r.revoked_at == 0)
                .map(BridgeDeviceSessionView::from);
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "revoked": revoked,
                    "session": view
                })),
            )
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

pub async fn bridge_device_revoke_peer_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let Some(caller) = state
        .hall_db
        .verify_device_session(&extract_device_token(&headers))
    else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": "Sesi perangkat tidak valid atau sudah dicabut." })),
        );
    };
    let target = match state.hall_db.get_device_session_by_id(&id) {
        Ok(Some(t)) if t.revoked_at == 0 => t,
        Ok(_) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "ok": false, "error": "Sesi perangkat tidak ditemukan." })),
            );
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": e })),
            );
        }
    };
    let same_self = target.id == caller.id;
    let same_bugar = !caller.bugar_account_id.is_empty()
        && target.bugar_account_id == caller.bugar_account_id;
    let same_dm =
        !caller.dm_account_id.is_empty() && target.dm_account_id == caller.dm_account_id;
    if !same_self && !same_bugar && !same_dm {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "Perangkat tersebut bukan milik akun Anda." })),
        );
    }
    match state.hall_db.revoke_device_session(&target.id) {
        Ok(revoked) => {
            let peers = if same_self {
                Vec::new()
            } else {
                state
                    .hall_db
                    .list_peer_device_sessions(&caller)
                    .unwrap_or_default()
            };
            let peer_count = peers.len();
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "revoked": revoked,
                    "self_revoked": same_self,
                    "peer_devices": peers,
                    "peer_count": peer_count
                })),
            )
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}
