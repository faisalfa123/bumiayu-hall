use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;

use crate::config::TileItem;
use crate::db::{now_unix_i64, today_date_str, BridgeAppRow, HallDb, PendingDraftRow};

#[derive(Debug, Clone, Serialize)]
pub struct AppLaunchCard {
    pub slug: String,
    pub name: String,
    pub category: String,
    pub color: String,
    pub icon_url: String,
    pub target_url: String,
    pub status: String,
    pub running: bool,
    pub needs_start: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingDraftView {
    pub id: String,
    pub target_app: String,
    pub target_label: String,
    pub draft_type: String,
    pub title: String,
    pub summary: String,
    pub payload: Value,
    pub status: String,
    pub error_message: String,
}

impl PendingDraftView {
    pub fn from_row(r: &PendingDraftRow) -> Self {
        let payload = serde_json::from_str::<Value>(&r.payload_json).unwrap_or_else(|_| json!({}));
        let target_label = if r.target_app == "dompetmungil" {
            "DompetMungil".to_string()
        } else {
            "Bugar".to_string()
        };
        Self {
            id: r.id.clone(),
            target_app: r.target_app.clone(),
            target_label,
            draft_type: r.draft_type.clone(),
            title: r.title.clone(),
            summary: r.summary.clone(),
            payload,
            status: r.status.clone(),
            error_message: r.error_message.clone(),
        }
    }
}

pub fn match_instant_app_launch(
    message: &str,
    tiles: &[TileItem],
    bridge_apps: &[BridgeAppRow],
    tile_health: &std::collections::HashMap<String, bool>,
) -> Option<AppLaunchCard> {
    let cleaned_raw = message.trim().to_ascii_lowercase();
    if cleaned_raw.is_empty() || cleaned_raw.split_whitespace().count() > 5 {
        return None;
    }
    let logging_words = [
        "catat", "beli", "bayar", "lari", "makan", "minum", "tidur", "rp", "rb", "ribu", "juta",
        "km", "menit", "kg", "kalori",
    ];
    if logging_words.iter().any(|w| cleaned_raw.contains(w)) {
        return None;
    }

    let prefixes = ["buka ", "jalankan ", "open ", "start ", "putar ", "cek ", "masuk ", "lihat "];
    let mut target = cleaned_raw.as_str();
    for p in prefixes {
        if let Some(rest) = target.strip_prefix(p) {
            target = rest.trim();
            break;
        }
    }
    let target = target.trim_matches(|c: char| !c.is_alphanumeric() && c != ' ' && c != '-');
    if target.is_empty() {
        return None;
    }

    // Check tiles first
    for t in tiles {
        let slug_l = t.slug.to_ascii_lowercase();
        let name_l = t.name.to_ascii_lowercase();
        let alias_match = bridge_apps
            .iter()
            .find(|b| b.slug.eq_ignore_ascii_case(&t.slug))
            .map(|b| {
                b.aliases
                    .split(',')
                    .map(|a| a.trim().to_ascii_lowercase())
                    .any(|a| !a.is_empty() && a == target)
            })
            .unwrap_or(false);

        if target == slug_l || target == name_l || alias_match {
            let running = tile_health.get(&t.slug).copied().unwrap_or(false);
            return Some(AppLaunchCard {
                slug: t.slug.clone(),
                name: t.name.clone(),
                category: t.category.clone(),
                color: t.color.clone(),
                icon_url: t
                    .icon_url
                    .clone()
                    .unwrap_or_else(|| format!("/api/apps/{}/icon", t.slug)),
                target_url: t.target_url.clone(),
                status: if running {
                    "Aktif".to_string()
                } else {
                    "Mati, siap dinyalakan".to_string()
                },
                running,
                needs_start: !running,
            });
        }
    }

    // Fallback to seeded bridge apps even if not yet added as tile
    for b in bridge_apps.iter().filter(|b| b.enabled) {
        let slug_l = b.slug.to_ascii_lowercase();
        let name_l = b.display_name.to_ascii_lowercase();
        let alias_match = b
            .aliases
            .split(',')
            .map(|a| a.trim().to_ascii_lowercase())
            .any(|a| !a.is_empty() && a == target);
        if target == slug_l || target == name_l || alias_match {
            let running = tile_health.get(&b.slug).copied().unwrap_or(false);
            let (category, color) = match b.slug.as_str() {
                "senandung" => ("Hiburan", "#076453"),
                "bugar" => ("Kesehatan", "#056687"),
                "dompetmungil" => ("Keuangan", "#874800"),
                _ => ("Aplikasi", "#076453"),
            };
            return Some(AppLaunchCard {
                slug: b.slug.clone(),
                name: b.display_name.clone(),
                category: category.to_string(),
                color: color.to_string(),
                icon_url: format!("/api/apps/{}/icon", b.slug),
                target_url: b.local_url.clone(),
                status: if running {
                    "Aktif".to_string()
                } else {
                    "Mati, siap dinyalakan".to_string()
                },
                running,
                needs_start: !running,
            });
        }
    }

    None
}

fn amount_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(?:rp\.?\s*)?(\d+(?:[.,]\d{1,3})?)\s*(rb|ribu|k|jt|juta)?\b")
            .expect("amount regex")
    })
}

fn km_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*km\b").expect("km regex"))
}

fn min_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*(?:menit|mnt|min)\b").expect("min regex"))
}

fn weight_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)berat(?:\s+badan)?\s*(\d+(?:[.,]\d+)?)\s*kg\b").expect("weight regex"))
}

fn water_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*(ml|liter|l)\b").expect("water regex"))
}

fn parse_idr_number(num_str: &str, unit: &str) -> Option<f64> {
    let unit_l = unit.trim().to_ascii_lowercase();
    if unit_l == "rb" || unit_l == "ribu" || unit_l == "k" {
        let norm = num_str.replace(',', ".");
        return norm.parse::<f64>().ok().map(|v| (v * 1000.0).round());
    }
    if unit_l == "jt" || unit_l == "juta" {
        let norm = num_str.replace(',', ".");
        return norm.parse::<f64>().ok().map(|v| (v * 1_000_000.0).round());
    }
    // Thousand-separator format like 18.000 or 25,000
    if num_str.contains('.') || num_str.contains(',') {
        let stripped = num_str.replace('.', "").replace(',', "");
        if let Ok(v) = stripped.parse::<f64>() {
            if v >= 500.0 {
                return Some(v);
            }
        }
    }
    if let Ok(v) = num_str.parse::<f64>() {
        if v >= 500.0 {
            return Some(v);
        }
    }
    None
}

fn parse_f64_indo(s: &str) -> Option<f64> {
    s.replace(',', ".").parse::<f64>().ok()
}

fn format_rupiah(amount: f64) -> String {
    let n = amount.round() as i64;
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(*b as char);
    }
    format!("Rp {out}")
}

fn new_draft_id(prefix: &str) -> String {
    format!(
        "{prefix}_{}_{}",
        now_unix_i64(),
        rand::random::<u32>() % 100_000
    )
}

pub fn parse_and_store_local_drafts(db: &HallDb, message: &str) -> Vec<PendingDraftView> {
    let lower = message.to_ascii_lowercase();
    let date = today_date_str();
    let now = now_unix_i64();
    let mut saved = Vec::new();

    // 1. Cardio / workout extraction -> Bugar
    let cardio_kind = if lower.contains("lari") || lower.contains("jogging") || lower.contains("run") {
        Some("running")
    } else if lower.contains("sepeda") || lower.contains("gowes") || lower.contains("cycling") {
        Some("cycling")
    } else if lower.contains("jalan kaki") || lower.contains("jalan pagi") || lower.contains("jalan sore") {
        Some("walking")
    } else if lower.contains("renang") || lower.contains("swimming") {
        Some("swimming")
    } else {
        None
    };

    if let Some(activity) = cardio_kind {
        let distance_km = km_re()
            .captures(message)
            .and_then(|c| c.get(1))
            .and_then(|m| parse_f64_indo(m.as_str()))
            .unwrap_or(0.0);
        let duration_minutes = min_re()
            .captures(message)
            .and_then(|c| c.get(1))
            .and_then(|m| parse_f64_indo(m.as_str()))
            .unwrap_or(if distance_km > 0.0 {
                (distance_km * 7.0).round()
            } else {
                20.0
            });
        let pace = if distance_km > 0.0 && duration_minutes > 0.0 {
            ((duration_minutes / distance_km) * 100.0).round() / 100.0
        } else {
            0.0
        };
        let speed = if distance_km > 0.0 && duration_minutes > 0.0 {
            ((distance_km / (duration_minutes / 60.0)) * 100.0).round() / 100.0
        } else {
            0.0
        };
        let cal_factor = match activity {
            "running" => 10.0,
            "cycling" => 8.0,
            "swimming" => 9.0,
            _ => 4.5,
        };
        let calories = (duration_minutes * cal_factor).round();
        let activity_id_label = match activity {
            "running" => "Lari",
            "cycling" => "Bersepeda",
            "swimming" => "Renang",
            _ => "Jalan Kaki",
        };
        let summary = if distance_km > 0.0 {
            format!(
                "{activity_id_label} {:.1} km selama {:.0} menit (estimasi {:.0} kkal) pada {date}.",
                distance_km, duration_minutes, calories
            )
        } else {
            format!(
                "{activity_id_label} selama {:.0} menit (estimasi {:.0} kkal) pada {date}.",
                duration_minutes, calories
            )
        };
        let payload = json!({
            "date": date,
            "activity_type": activity,
            "distance_km": distance_km,
            "duration_minutes": duration_minutes,
            "pace_min_km": pace,
            "avg_speed_kmh": speed,
            "calories_burned": calories
        });
        let row = PendingDraftRow {
            id: new_draft_id("bugar_cardio"),
            target_app: "bugar".to_string(),
            draft_type: "cardio".to_string(),
            title: format!("Catatan Kardio: {activity_id_label}"),
            summary,
            payload_json: payload.to_string(),
            status: "PENDING".to_string(),
            error_message: String::new(),
            created_at: now,
            updated_at: now,
        };
        if db.create_draft(&row).is_ok() {
            saved.push(PendingDraftView::from_row(&row));
        }
    } else if let Some(cap) = weight_re().captures(message) {
        if let Some(weight_kg) = cap.get(1).and_then(|m| parse_f64_indo(m.as_str())) {
            let payload = json!({
                "date": date,
                "weight_kg": weight_kg,
                "bmi": 0.0
            });
            let row = PendingDraftRow {
                id: new_draft_id("bugar_weight"),
                target_app: "bugar".to_string(),
                draft_type: "body_metric".to_string(),
                title: "Catatan Berat Badan".to_string(),
                summary: format!("Berat badan {:.1} kg pada {date}.", weight_kg),
                payload_json: payload.to_string(),
                status: "PENDING".to_string(),
                error_message: String::new(),
                created_at: now,
                updated_at: now,
            };
            if db.create_draft(&row).is_ok() {
                saved.push(PendingDraftView::from_row(&row));
            }
        }
    } else if lower.contains("minum air") || lower.contains("air putih") {
        if let Some(cap) = water_re().captures(message) {
            let raw_val = cap.get(1).and_then(|m| parse_f64_indo(m.as_str())).unwrap_or(0.0);
            let unit = cap.get(2).map(|m| m.as_str().to_ascii_lowercase()).unwrap_or_default();
            let water_ml = if unit == "liter" || unit == "l" {
                raw_val * 1000.0
            } else {
                raw_val
            };
            if water_ml > 0.0 {
                let payload = json!({
                    "date": date,
                    "water_ml": water_ml,
                    "sleep_minutes": 0,
                    "sleep_quality": 3,
                    "steps": 0
                });
                let row = PendingDraftRow {
                    id: new_draft_id("bugar_water"),
                    target_app: "bugar".to_string(),
                    draft_type: "habit".to_string(),
                    title: "Catatan Air Minum".to_string(),
                    summary: format!("Konsumsi air minum {:.0} ml pada {date}.", water_ml),
                    payload_json: payload.to_string(),
                    status: "PENDING".to_string(),
                    error_message: String::new(),
                    created_at: now,
                    updated_at: now,
                };
                if db.create_draft(&row).is_ok() {
                    saved.push(PendingDraftView::from_row(&row));
                }
            }
        }
    }

    // 2. Expense / Income extraction -> DompetMungil
    let tx_type = if lower.contains("gaji")
        || lower.contains("terima uang")
        || lower.contains("pemasukan")
        || lower.contains("dapat bonus")
    {
        Some("income")
    } else if lower.contains("beli")
        || lower.contains("bayar")
        || lower.contains("belanja")
        || lower.contains("jajan")
        || lower.contains("ongkos")
        || lower.contains("pengeluaran")
        || lower.contains("habis")
        || lower.contains("keluar")
    {
        Some("expense")
    } else {
        None
    };

    if let Some(kind) = tx_type {
        // Pick the last currency-like amount matching expense/income clause
        let mut chosen_amount: Option<f64> = None;
        for cap in amount_re().captures_iter(message) {
            let num = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            let unit = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            let full = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_ascii_lowercase();
            // Skip distance/duration numbers
            if full.contains("km") || full.contains("menit") || full.contains("kg") {
                continue;
            }
            if let Some(val) = parse_idr_number(num, unit) {
                chosen_amount = Some(val);
            }
        }

        if let Some(amount) = chosen_amount {
            let note = extract_tx_note(message, kind);
            let title = if kind == "income" {
                "Catatan Pemasukan".to_string()
            } else {
                "Catatan Pengeluaran".to_string()
            };
            let summary = format!(
                "{} sebesar {} ({}) pada {date}.",
                if kind == "income" {
                    "Pemasukan"
                } else {
                    "Pengeluaran"
                },
                format_rupiah(amount),
                note
            );
            let payload = json!({
                "type": kind,
                "amount": amount,
                "date": date,
                "note": note,
                "account_id": "",
                "category_id": ""
            });
            let row = PendingDraftRow {
                id: new_draft_id("dm_tx"),
                target_app: "dompetmungil".to_string(),
                draft_type: kind.to_string(),
                title,
                summary,
                payload_json: payload.to_string(),
                status: "PENDING".to_string(),
                error_message: String::new(),
                created_at: now,
                updated_at: now,
            };
            if db.create_draft(&row).is_ok() {
                saved.push(PendingDraftView::from_row(&row));
            }
        }
    }

    saved
}

fn extract_tx_note(message: &str, kind: &str) -> String {
    let lower = message.to_ascii_lowercase();
    let markers = if kind == "income" {
        vec!["terima ", "pemasukan ", "gaji ", "bonus "]
    } else {
        vec!["beli ", "bayar ", "belanja ", "jajan ", "pengeluaran "]
    };
    for m in markers {
        if let Some(idx) = lower.find(m) {
            let tail = message[idx..].trim();
            let cleaned = tail
                .trim_end_matches(|c: char| c == '.' || c == ',' || c == '!')
                .chars()
                .take(80)
                .collect::<String>();
            if !cleaned.is_empty() {
                return cleaned;
            }
        }
    }
    if kind == "income" {
        "Pemasukan dari Asisten".to_string()
    } else {
        "Pengeluaran dari Asisten".to_string()
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct ConfirmDraftRequest {
    pub edits: Option<Value>,
    pub bugar_pin: Option<String>,
    pub dm_username: Option<String>,
    pub dm_password: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConfirmDraftResponse {
    pub ok: bool,
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs_auth: Option<String>,
}

fn resolve_bridge_url(db: &HallDb, slug: &str, fallback: &str) -> String {
    db.list_bridge_apps()
        .unwrap_or_default()
        .into_iter()
        .find(|b| b.slug == slug)
        .map(|b| b.local_url.trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

pub async fn confirm_draft_to_app(
    client: &Client,
    db: &HallDb,
    draft_id: &str,
    req: ConfirmDraftRequest,
) -> (u16, ConfirmDraftResponse) {
    let draft = match db.get_draft(draft_id) {
        Ok(Some(d)) => d,
        Ok(None) => {
            return (
                404,
                ConfirmDraftResponse {
                    ok: false,
                    status: "NOT_FOUND".to_string(),
                    message: "Draft verifikasi tidak ditemukan.".to_string(),
                    needs_auth: None,
                },
            );
        }
        Err(e) => {
            return (
                500,
                ConfirmDraftResponse {
                    ok: false,
                    status: "ERROR".to_string(),
                    message: e,
                    needs_auth: None,
                },
            );
        }
    };

    if draft.status != "PENDING" {
        return (
            400,
            ConfirmDraftResponse {
                ok: false,
                status: draft.status,
                message: "Draft ini sudah diproses sebelumnya.".to_string(),
                needs_auth: None,
            },
        );
    }

    let mut payload: Value = serde_json::from_str(&draft.payload_json).unwrap_or_else(|_| json!({}));
    if let (Some(edits), Some(dst_obj)) = (req.edits.as_ref().and_then(|e| e.as_object()), payload.as_object_mut()) {
        for (k, v) in edits {
            dst_obj.insert(k.clone(), v.clone());
        }
    }

    match draft.target_app.as_str() {
        "bugar" => confirm_bugar(client, db, &draft, &payload, req.bugar_pin.as_deref()).await,
        "dompetmungil" => {
            confirm_dompetmungil(
                client,
                db,
                &draft,
                &payload,
                req.dm_username.as_deref(),
                req.dm_password.as_deref(),
                req.account_id.as_deref(),
                req.category_id.as_deref(),
            )
            .await
        }
        _ => (
            400,
            ConfirmDraftResponse {
                ok: false,
                status: "PENDING".to_string(),
                message: "Target aplikasi Bridge tidak didukung.".to_string(),
                needs_auth: None,
            },
        ),
    }
}

async fn confirm_bugar(
    client: &Client,
    db: &HallDb,
    draft: &PendingDraftRow,
    payload: &Value,
    bugar_pin: Option<&str>,
) -> (u16, ConfirmDraftResponse) {
    let base_url = resolve_bridge_url(db, "bugar", "http://127.0.0.1:8080");
    let health_res = client
        .get(format!("{base_url}/api/health"))
        .timeout(Duration::from_secs(3))
        .send()
        .await;

    let pin_protected = match health_res {
        Ok(r) if r.status().is_success() => r
            .json::<Value>()
            .await
            .ok()
            .and_then(|v| v.get("pin_protected").and_then(|b| b.as_bool()))
            .unwrap_or(false),
        _ => {
            let msg = format!(
                "Layanan Bugar di {base_url} tidak merespons. Nyalakan aplikasi Bugar terlebih dahulu lalu coba konfirmasi ulang."
            );
            let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
            return (
                502,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: msg,
                    needs_auth: None,
                },
            );
        }
    };

    let mut bearer_token: Option<String> = None;
    if pin_protected {
        let pin = bugar_pin.unwrap_or("").trim();
        if pin.is_empty() {
            return (
                401,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: "Bugar memerlukan PIN akses untuk menyimpan catatan.".to_string(),
                    needs_auth: Some("bugar_pin".to_string()),
                },
            );
        }
        let verify_res = client
            .post(format!("{base_url}/api/auth/verify"))
            .timeout(Duration::from_secs(5))
            .json(&json!({ "pin": pin }))
            .send()
            .await;
        match verify_res {
            Ok(r) if r.status().is_success() => {
                let body = r.json::<Value>().await.unwrap_or_default();
                if let Some(tok) = body.get("token").and_then(|v| v.as_str()) {
                    bearer_token = Some(tok.to_string());
                }
            }
            _ => {
                return (
                    401,
                    ConfirmDraftResponse {
                        ok: false,
                        status: "PENDING".to_string(),
                        message: "PIN Bugar tidak valid. Silakan coba lagi.".to_string(),
                        needs_auth: Some("bugar_pin".to_string()),
                    },
                );
            }
        }
    }

    let ts_ms = now_unix_i64() * 1000;
    let date = payload
        .get("date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(today_date_str);

    let mut cardio_logs = Vec::new();
    let mut body_metric_logs = Vec::new();
    let mut daily_habit_logs = Vec::new();

    match draft.draft_type.as_str() {
        "cardio" => {
            cardio_logs.push(json!({
                "id": draft.id,
                "user_id": "local",
                "date": date,
                "activity_type": payload.get("activity_type").and_then(|v| v.as_str()).unwrap_or("running"),
                "distance_km": payload.get("distance_km").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "duration_minutes": payload.get("duration_minutes").and_then(|v| v.as_f64()).unwrap_or(20.0),
                "pace_min_km": payload.get("pace_min_km").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "avg_speed_kmh": payload.get("avg_speed_kmh").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "calories_burned": payload.get("calories_burned").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "updated_at": ts_ms
            }));
        }
        "body_metric" => {
            let weight = payload.get("weight_kg").and_then(|v| v.as_f64()).unwrap_or(0.0);
            body_metric_logs.push(json!({
                "id": draft.id,
                "user_id": "local",
                "date": date,
                "weight_kg": weight,
                "neck_cm": Value::Null,
                "waist_cm": Value::Null,
                "hip_cm": Value::Null,
                "bmi": payload.get("bmi").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "body_fat_pct": Value::Null,
                "updated_at": ts_ms
            }));
        }
        "habit" => {
            daily_habit_logs.push(json!({
                "id": draft.id,
                "user_id": "local",
                "date": date,
                "water_ml": payload.get("water_ml").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "sleep_minutes": payload.get("sleep_minutes").and_then(|v| v.as_u64()).unwrap_or(0),
                "sleep_quality": payload.get("sleep_quality").and_then(|v| v.as_u64()).unwrap_or(3),
                "steps": payload.get("steps").and_then(|v| v.as_u64()).unwrap_or(0),
                "is_rest_day": false,
                "updated_at": ts_ms
            }));
        }
        _ => {}
    }

    let sync_body = json!({
        "profile": Value::Null,
        "food_logs": [],
        "workout_logs": [],
        "cardio_logs": cardio_logs,
        "fat_burner_logs": [],
        "body_metric_logs": body_metric_logs,
        "daily_habit_logs": daily_habit_logs,
        "client_timestamp": ts_ms
    });

    let mut req_builder = client
        .post(format!("{base_url}/api/sync"))
        .timeout(Duration::from_secs(6))
        .json(&sync_body);
    if let Some(tok) = bearer_token {
        req_builder = req_builder.bearer_auth(tok);
    }

    match req_builder.send().await {
        Ok(r) if r.status().is_success() => {
            let _ = db.update_draft_status(
                &draft.id,
                "CONFIRMED",
                "",
                Some(&payload.to_string()),
            );
            (
                200,
                ConfirmDraftResponse {
                    ok: true,
                    status: "CONFIRMED".to_string(),
                    message: "Berhasil disimpan ke Bugar.".to_string(),
                    needs_auth: None,
                },
            )
        }
        Ok(r) => {
            let code = r.status().as_u16();
            let msg = format!("Bugar menolak penyimpanan (HTTP {code}).");
            let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
            (
                code,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: msg,
                    needs_auth: if code == 401 {
                        Some("bugar_pin".to_string())
                    } else {
                        None
                    },
                },
            )
        }
        Err(_) => {
            let msg = format!("Gagal mengirim data ke Bugar ({base_url}).");
            let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
            (
                502,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: msg,
                    needs_auth: None,
                },
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn confirm_dompetmungil(
    client: &Client,
    db: &HallDb,
    draft: &PendingDraftRow,
    payload: &Value,
    username: Option<&str>,
    password: Option<&str>,
    account_id_override: Option<&str>,
    category_id_override: Option<&str>,
) -> (u16, ConfirmDraftResponse) {
    let base_url = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");
    let user = username.unwrap_or("").trim();
    let pass = password.unwrap_or("");
    if user.is_empty() || pass.is_empty() {
        return (
            401,
            ConfirmDraftResponse {
                ok: false,
                status: "PENDING".to_string(),
                message: "Masukkan username dan password DompetMungil untuk mengonfirmasi transaksi."
                    .to_string(),
                needs_auth: Some("dompetmungil_login".to_string()),
            },
        );
    }

    let login_res = match client
        .post(format!("{base_url}/api/v1/auth/login"))
        .timeout(Duration::from_secs(5))
        .json(&json!({ "username": user, "password": pass }))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) if r.status().as_u16() == 401 => {
            return (
                401,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: "Username atau password DompetMungil salah.".to_string(),
                    needs_auth: Some("dompetmungil_login".to_string()),
                },
            );
        }
        _ => {
            let msg = format!(
                "Layanan DompetMungil di {base_url} tidak merespons. Nyalakan aplikasi DompetMungil terlebih dahulu."
            );
            let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
            return (
                502,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: msg,
                    needs_auth: None,
                },
            );
        }
    };

    let login_json = login_res.json::<Value>().await.unwrap_or_default();
    let token = match login_json.get("token").and_then(|v| v.as_str()) {
        Some(t) if !t.is_empty() => t.to_string(),
        _ => {
            return (
                401,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: "Gagal memperoleh sesi sementara dari DompetMungil.".to_string(),
                    needs_auth: Some("dompetmungil_login".to_string()),
                },
            );
        }
    };

    // Fetch first available account & category if not overridden
    let mut account_id = account_id_override
        .unwrap_or("")
        .trim()
        .to_string();
    if account_id.is_empty() {
        account_id = payload
            .get("account_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
    }
    if account_id.is_empty() {
        if let Ok(resp) = client
            .get(format!("{base_url}/api/v1/accounts"))
            .header("X-Auth-Token", &token)
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            if let Ok(val) = resp.json::<Value>().await {
                account_id = extract_first_id(&val, "accounts").unwrap_or_default();
            }
        }
    }

    let mut category_id = category_id_override
        .unwrap_or("")
        .trim()
        .to_string();
    if category_id.is_empty() {
        category_id = payload
            .get("category_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
    }
    if category_id.is_empty() {
        if let Ok(resp) = client
            .get(format!("{base_url}/api/v1/categories"))
            .header("X-Auth-Token", &token)
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            if let Ok(val) = resp.json::<Value>().await {
                category_id = extract_first_id(&val, "categories").unwrap_or_default();
            }
        }
    }

    let tx_body = json!({
        "client_tx_id": draft.id,
        "account_id": account_id,
        "to_account_id": "",
        "category_id": category_id,
        "type": payload.get("type").and_then(|v| v.as_str()).unwrap_or("expense"),
        "amount": payload.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        "date": payload.get("date").and_then(|v| v.as_str()).unwrap_or(&today_date_str()),
        "note": payload.get("note").and_then(|v| v.as_str()).unwrap_or("")
    });

    match client
        .post(format!("{base_url}/api/v1/transactions"))
        .header("X-Auth-Token", &token)
        .timeout(Duration::from_secs(6))
        .json(&tx_body)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            // Best-effort logout so ephemeral session is discarded immediately
            let _ = client
                .post(format!("{base_url}/api/v1/auth/logout"))
                .header("X-Auth-Token", &token)
                .timeout(Duration::from_secs(2))
                .send()
                .await;
            let _ = db.update_draft_status(
                &draft.id,
                "CONFIRMED",
                "",
                Some(&payload.to_string()),
            );
            (
                200,
                ConfirmDraftResponse {
                    ok: true,
                    status: "CONFIRMED".to_string(),
                    message: "Transaksi berhasil disimpan ke DompetMungil.".to_string(),
                    needs_auth: None,
                },
            )
        }
        Ok(r) => {
            let code = r.status().as_u16();
            let msg = format!("DompetMungil menolak transaksi (HTTP {code}).");
            let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
            (
                code,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: msg,
                    needs_auth: None,
                },
            )
        }
        Err(_) => {
            let msg = format!("Gagal mengirim transaksi ke DompetMungil ({base_url}).");
            let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
            (
                502,
                ConfirmDraftResponse {
                    ok: false,
                    status: "PENDING".to_string(),
                    message: msg,
                    needs_auth: None,
                },
            )
        }
    }
}

fn extract_first_id(val: &Value, key: &str) -> Option<String> {
    let arr = val
        .as_array()
        .or_else(|| val.get(key).and_then(|v| v.as_array()))
        .or_else(|| val.get("data").and_then(|v| v.as_array()))?;
    arr.first()
        .and_then(|item| item.get("id"))
        .and_then(|id| id.as_str())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;

    #[test]
    fn test_instant_app_launcher_zero_token() {
        let dir = std::env::temp_dir().join(format!("bh_br_launch_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = HallDb::open(dir.join("hall.db")).unwrap();
        let apps = db.list_bridge_apps().unwrap();
        let mut health = HashMap::new();
        health.insert("senandung".to_string(), true);

        let card = match_instant_app_launch("senandung", &[], &apps, &health);
        assert!(card.is_some());
        let c = card.unwrap();
        assert_eq!(c.slug, "senandung");
        assert!(c.running);
        assert!(!c.needs_start);

        let card2 = match_instant_app_launch("buka dompetmungil", &[], &apps, &health);
        assert!(card2.is_some());
        assert_eq!(card2.unwrap().slug, "dompetmungil");

        // Logging sentence must NOT be hijacked as instant launch
        let none_card = match_instant_app_launch(
            "catat pengeluaran 50rb di dompetmungil",
            &[],
            &apps,
            &health,
        );
        assert!(none_card.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_cross_app_draft_extraction_bugar_and_dompetmungil() {
        let dir = std::env::temp_dir().join(format!("bh_br_draft_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = HallDb::open(dir.join("hall.db")).unwrap();

        let drafts = parse_and_store_local_drafts(
            &db,
            "Tadi lari pagi 5 km 30 menit lalu beli sarapan bubur 18rb",
        );
        assert_eq!(drafts.len(), 2);
        let bugar = drafts.iter().find(|d| d.target_app == "bugar").unwrap();
        assert_eq!(bugar.draft_type, "cardio");
        assert_eq!(bugar.payload["distance_km"].as_f64(), Some(5.0));
        assert_eq!(bugar.payload["duration_minutes"].as_f64(), Some(30.0));

        let dm = drafts
            .iter()
            .find(|d| d.target_app == "dompetmungil")
            .unwrap();
        assert_eq!(dm.draft_type, "expense");
        assert_eq!(dm.payload["amount"].as_f64(), Some(18000.0));
        let _ = fs::remove_dir_all(&dir);
    }
}
