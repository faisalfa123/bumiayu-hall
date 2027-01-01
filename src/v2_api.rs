use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::process::Command;

use crate::ai_engine::{
    call_free_ai_with_guardrail, probe_router_models, AiCallOutcome, ChatTurn, ReqwestAiTransport,
    RATE_LIMIT_MSG,
};
use crate::bridge::{
    confirm_draft_to_app, match_instant_app_launch, parse_and_store_local_drafts,
    ConfirmDraftRequest,
};
use crate::config::save_config;
use crate::db::{AiSettingsView, BridgeAppRow, UpsertModelInput};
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

#[derive(Deserialize)]
pub struct ChatRequestBody {
    pub message: String,
    #[serde(default)]
    pub profile_name: Option<String>,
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
                "quota_exhausted": false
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
                "quota_exhausted": false
            })),
        );
    }

    // 2. Local Red-Flag Emergency Detection & Cross-App Draft Extraction
    let red_flag = detect_red_flags(raw_msg);
    let drafts = parse_and_store_local_drafts(&state.hall_db, raw_msg);
    let health_mode = red_flag.is_some() || is_health_query(raw_msg);

    // 3. Zero-ID PII Masking before ANY outbound call
    let known_names: Vec<&str> = body
        .profile_name
        .as_deref()
        .map(|n| vec![n])
        .unwrap_or_default();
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

    // 5. Build grounded system prompt (never mention internal router/model names)
    let mut sys_prompt = String::from(
        "Kamu adalah Asisten Bumiayu Hall yang ramah, ringkas, dan berbicara dalam Bahasa Indonesia. \
         Jangan pernah menyebut nama penyedia, model, atau router AI apa pun. \
         Jangan meminta atau mengulangi data pribadi sensitif.",
    );
    if health_mode {
        sys_prompt.push_str(
            " Berikan edukasi kesehatan umum yang aman, bukan diagnosis atau resep obat. \
              Sarankan pemeriksaan tenaga kesehatan profesional bila keluhan berlanjut.",
        );
        if !citations.is_empty() {
            sys_prompt.push_str("\nReferensi terverifikasi:\n");
            for c in citations.iter().take(4) {
                sys_prompt.push_str(&format!("- [{}] {}: {}\n", c.domain, c.title, c.snippet));
            }
        }
    }
    if !drafts.is_empty() {
        sys_prompt.push_str(
            " Catatan aktivitas/transaksi pengguna sudah disiapkan sebagai Kartu Verifikasi terpisah di layar. \
              Cukup konfirmasi dengan singkat bahwa pengguna perlu menekan Konfirmasi & Simpan untuk menyimpannya.",
        );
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

    let (reply_text, quota_exhausted) = match ai_out {
        AiCallOutcome::Success { reply, .. } => (reply, false),
        AiCallOutcome::Exhausted {
            friendly_message, ..
        } => {
            if let Some(ref rf) = red_flag {
                (
                    format!("{} {}", rf.title, rf.guidance),
                    true,
                )
            } else if !drafts.is_empty() {
                (
                    "Saya sudah menyiapkan Kartu Verifikasi terpisah dari pesan Anda. Periksa detailnya lalu tekan Konfirmasi & Simpan untuk mengirim ke aplikasi lokal.".to_string(),
                    true,
                )
            } else if !citations.is_empty() {
                let first = &citations[0];
                (
                    format!(
                        "Berdasarkan referensi lokal terverifikasi ({}): {}",
                        first.domain, first.snippet
                    ),
                    true,
                )
            } else {
                (friendly_message, true)
            }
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
            "quota_exhausted": quota_exhausted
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
    Path(id): Path<String>,
    Json(req): Json<ConfirmDraftRequest>,
) -> impl IntoResponse {
    let (status_code, resp) =
        confirm_draft_to_app(&state.http_client, &state.hall_db, &id, req).await;
    let code = StatusCode::from_u16(status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (code, Json(resp))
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
