use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;

use crate::config::TileItem;
use crate::db::{
    now_unix_i64, today_date_str, BridgeAppRow, BridgeDeviceSessionRow, BridgeProfileRow, HallDb,
    PendingDraftRow,
};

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
    pub profile_id: String,
    pub account_label: String,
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
            profile_id: r.profile_id.clone(),
            account_label: r.account_label.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeAccountOption {
    pub id: String,
    pub name: String,
    pub account_type: String,
    pub balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeCategoryOption {
    pub id: String,
    pub name: String,
    pub category_type: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BridgeProbeResult {
    pub ok: bool,
    pub app: String,
    pub status_code: u16,
    pub api_version: String,
    pub scopes: Vec<String>,
    pub account_label: String,
    pub accounts: Vec<BridgeAccountOption>,
    pub categories: Vec<BridgeCategoryOption>,
    pub message: String,
}

fn summarize_json_error(body: &str, fallback: &str) -> String {
    let raw = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("message")
                .or_else(|| v.pointer("/error/message"))
                .or_else(|| v.get("error"))
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| fallback.to_string());
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let clipped: String = collapsed.chars().take(180).collect();
    if clipped.is_empty() {
        fallback.to_string()
    } else {
        clipped
    }
}

fn parse_accounts_json(val: &Value) -> Vec<BridgeAccountOption> {
    let arr = val
        .get("accounts")
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.trim().to_string();
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or(&id).trim().to_string();
            if id.is_empty() {
                return None;
            }
            Some(BridgeAccountOption {
                id,
                name,
                account_type: item
                    .get("type")
                    .or_else(|| item.get("account_type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("cash")
                    .to_string(),
                balance: item.get("balance").and_then(|v| v.as_f64()).unwrap_or(0.0),
            })
        })
        .collect()
}

fn parse_categories_json(val: &Value) -> Vec<BridgeCategoryOption> {
    let arr = val
        .get("categories")
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.trim().to_string();
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or(&id).trim().to_string();
            if id.is_empty() {
                return None;
            }
            Some(BridgeCategoryOption {
                id,
                name,
                category_type: item
                    .get("type")
                    .or_else(|| item.get("category_type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("expense")
                    .to_string(),
            })
        })
        .collect()
}

pub async fn probe_bridge_app(
    client: &Client,
    base_url: &str,
    app_slug: &str,
    raw_token: &str,
) -> BridgeProbeResult {
    let base = base_url.trim().trim_end_matches('/');
    let tok = raw_token.trim();
    if tok.is_empty() {
        return BridgeProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: 0,
            api_version: String::new(),
            scopes: Vec::new(),
            account_label: String::new(),
            accounts: Vec::new(),
            categories: Vec::new(),
            message: "Token Bridge belum diisi.".to_string(),
        };
    }
    if tok.contains('\u{2022}') {
        return BridgeProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: 400,
            api_version: String::new(),
            scopes: Vec::new(),
            account_label: String::new(),
            accounts: Vec::new(),
            categories: Vec::new(),
            message: "Token Bridge mengandung karakter sensor (•). Salin ulang token asli bhb_...".to_string(),
        };
    }

    let resp = match client
        .get(format!("{base}/api/bridge/v1/health"))
        .header("X-Bridge-Token", tok)
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => {
            return BridgeProbeResult {
                ok: false,
                app: app_slug.to_string(),
                status_code: 0,
                api_version: String::new(),
                scopes: Vec::new(),
                account_label: String::new(),
                accounts: Vec::new(),
                categories: Vec::new(),
                message: format!("Layanan {app_slug} di {base} belum terjangkau."),
            };
        }
    };

    let code = resp.status().as_u16();
    let body_text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&code) {
        let msg = summarize_json_error(&body_text, "Token Bridge ditolak atau endpoint tidak tersedia.");
        return BridgeProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: code,
            api_version: String::new(),
            scopes: Vec::new(),
            account_label: String::new(),
            accounts: Vec::new(),
            categories: Vec::new(),
            message: format!("HTTP {code}: {msg}"),
        };
    }

    let parsed: Value = serde_json::from_str(&body_text).unwrap_or_default();
    let api_version = parsed
        .get("api_version")
        .and_then(|v| v.as_str())
        .unwrap_or("1")
        .to_string();
    let scopes: Vec<String> = parsed
        .get("scopes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let account_label = parsed
        .get("account_name")
        .or_else(|| parsed.get("display_name"))
        .or_else(|| parsed.get("owner_username"))
        .or_else(|| parsed.get("username"))
        .or_else(|| parsed.get("owner_role"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_default();

    let mut accounts = Vec::new();
    let mut categories = Vec::new();
    let has_read = scopes.iter().any(|s| s == "read");
    if app_slug == "dompetmungil" && has_read {
        if let Ok(r) = client
            .get(format!("{base}/api/bridge/v1/accounts"))
            .header("X-Bridge-Token", tok)
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    accounts = parse_accounts_json(&v);
                }
            }
        }
        if let Ok(r) = client
            .get(format!("{base}/api/bridge/v1/categories"))
            .header("X-Bridge-Token", tok)
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    categories = parse_categories_json(&v);
                }
            }
        }
    }

    let scopes_str = if scopes.is_empty() {
        "tanpa scope".to_string()
    } else {
        scopes.join(", ")
    };
    let msg = if !account_label.is_empty() {
        format!("Terhubung ke {app_slug} (akun: {account_label}, scope: {scopes_str}).")
    } else {
        format!("Terhubung ke {app_slug} Bridge v{api_version} (scope: {scopes_str}).")
    };

    BridgeProbeResult {
        ok: true,
        app: app_slug.to_string(),
        status_code: code,
        api_version,
        scopes,
        account_label,
        accounts,
        categories,
        message: msg,
    }
}

pub async fn fetch_bridge_meta_for_profile(
    client: &Client,
    db: &HallDb,
    profile: &BridgeProfileRow,
) -> (Vec<BridgeAccountOption>, Vec<BridgeCategoryOption>) {
    let tok = db
        .decrypt_secret(&profile.dm_token_enc)
        .ok()
        .unwrap_or_default();
    if tok.trim().is_empty() {
        return (Vec::new(), Vec::new());
    }
    let base = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");
    let mut accounts = Vec::new();
    let mut categories = Vec::new();
    if let Ok(r) = client
        .get(format!("{base}/api/bridge/v1/accounts"))
        .header("X-Bridge-Token", tok.trim())
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(v) = r.json::<Value>().await {
                accounts = parse_accounts_json(&v);
            }
        }
    }
    if let Ok(r) = client
        .get(format!("{base}/api/bridge/v1/categories"))
        .header("X-Bridge-Token", tok.trim())
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(v) = r.json::<Value>().await {
                categories = parse_categories_json(&v);
            }
        }
    }
    (accounts, categories)
}

pub async fn fetch_bridge_read_context(
    client: &Client,
    db: &HallDb,
    profile: Option<&BridgeProfileRow>,
    raw_msg: &str,
) -> Option<String> {
    let p = profile?;
    let lower = raw_msg.to_ascii_lowercase();
    let ask_bugar = [
        "bugar", "kalori", "makan", "sarapan", "makan siang", "makan malam", "camilan",
        "protein", "karbo", "lemak", "olahraga", "lari", "gym", "workout", "air", "minum",
        "tidur", "berat", "progres", "hari ini", "rekap", "ringkasan",
    ]
    .iter()
    .any(|k| lower.contains(k));
    let ask_dm = [
        "dompet", "saldo", "uang", "pengeluaran", "pemasukan", "budget", "anggaran",
        "beli", "bayar", "belanja", "jajan", "gaji", "transfer", "rekening", "kategori",
        "bulan ini", "transaksi", "keuangan", "rekap", "ringkasan",
    ]
    .iter()
    .any(|k| lower.contains(k));

    let mut sections: Vec<String> = Vec::new();
    if ask_bugar && !p.bugar_token_enc.trim().is_empty() {
        let tok = db.decrypt_secret(&p.bugar_token_enc).unwrap_or_default();
        if !tok.trim().is_empty() {
            let base = resolve_bridge_url(db, "bugar", "http://127.0.0.1:8080");
            let date = today_date_str();
            if let Ok(r) = client
                .get(format!("{base}/api/bridge/v1/summary?date={date}"))
                .header("X-Bridge-Token", tok.trim())
                .timeout(Duration::from_secs(3))
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(v) = r.json::<Value>().await {
                        let kcal = v.pointer("/nutrition/total_calories").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let prot = v.pointer("/nutrition/total_protein_g").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let food_cnt = v.pointer("/nutrition/count").and_then(|x| x.as_u64()).unwrap_or(0);
                        let target_kcal = v.pointer("/profile/target_calories").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let water_ml = v.pointer("/daily_habit/water_ml").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let cardio_cnt = v.get("cardio_logs").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                        let wo_cnt = v.get("workout_logs").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                        sections.push(format!(
                            "Ringkasan Bugar ({date}, Zero-ID): makanan={food_cnt} menu, kalori={kcal:.0}/{target_kcal:.0} kkal, protein={prot:.0} g, air={water_ml:.0} ml, kardio={cardio_cnt}, latihan_beban={wo_cnt}."
                        ));
                    }
                }
            }
        }
    }

    if ask_dm && !p.dm_token_enc.trim().is_empty() {
        let tok = db.decrypt_secret(&p.dm_token_enc).unwrap_or_default();
        if !tok.trim().is_empty() {
            let base = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");
            let month = &today_date_str()[..7];
            if let Ok(r) = client
                .get(format!("{base}/api/bridge/v1/summary?month={month}"))
                .header("X-Bridge-Token", tok.trim())
                .timeout(Duration::from_secs(3))
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(v) = r.json::<Value>().await {
                        let bal = v.pointer("/overview/total_balance").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let m_inc = v.pointer("/overview/month_income").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let m_exp = v.pointer("/overview/month_expense").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        sections.push(format!(
                            "Ringkasan DompetMungil ({month}, Zero-ID): total_saldo={}, pemasukan_bulan={}, pengeluaran_bulan={}.",
                            format_rupiah(bal),
                            format_rupiah(m_inc),
                            format_rupiah(m_exp),
                        ));
                    }
                }
            }
            let (accs, cats) = fetch_bridge_meta_for_profile(client, db, p).await;
            if !accs.is_empty() {
                let acc_list = accs
                    .iter()
                    .take(10)
                    .map(|a| format!("{} (id:{})", a.name, a.id))
                    .collect::<Vec<_>>()
                    .join(", ");
                sections.push(format!("Daftar dompet/rekening DompetMungil: {acc_list}."));
            }
            if !cats.is_empty() {
                let cat_list = cats
                    .iter()
                    .take(16)
                    .map(|c| format!("{} [{}] (id:{})", c.name, c.category_type, c.id))
                    .collect::<Vec<_>>()
                    .join(", ");
                sections.push(format!("Daftar kategori DompetMungil: {cat_list}."));
            }
        }
    }

    if sections.is_empty() {
        None
    } else {
        Some(sections.join("\n"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeDirectoryUser {
    pub id: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub is_app_admin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BridgeMasterProbeResult {
    pub ok: bool,
    pub app: String,
    pub status_code: u16,
    pub api_version: String,
    pub is_master: bool,
    pub scopes: Vec<String>,
    pub users_count: i64,
    pub message: String,
}

pub fn get_decrypted_master_token(db: &HallDb, app_slug: &str) -> Option<String> {
    let row = db.get_bridge_master_config(app_slug).ok()??;
    if row.token_enc.trim().is_empty() {
        return None;
    }
    let dec = db.decrypt_secret(&row.token_enc).ok()?;
    let trimmed = dec.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub async fn probe_bridge_master_app(
    client: &Client,
    base_url: &str,
    app_slug: &str,
    raw_token: &str,
) -> BridgeMasterProbeResult {
    let base = base_url.trim().trim_end_matches('/');
    let tok = raw_token.trim();
    if tok.is_empty() {
        return BridgeMasterProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: 0,
            api_version: String::new(),
            is_master: false,
            scopes: Vec::new(),
            users_count: 0,
            message: "Token Master Bridge belum diisi.".to_string(),
        };
    }
    if tok.contains('\u{2022}') {
        return BridgeMasterProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: 400,
            api_version: String::new(),
            is_master: false,
            scopes: Vec::new(),
            users_count: 0,
            message: "Token Master mengandung karakter sensor (•). Tempel token asli bhb_...".to_string(),
        };
    }

    let resp = match client
        .get(format!("{base}/api/bridge/v1/health"))
        .header("X-Bridge-Token", tok)
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => {
            return BridgeMasterProbeResult {
                ok: false,
                app: app_slug.to_string(),
                status_code: 0,
                api_version: String::new(),
                is_master: false,
                scopes: Vec::new(),
                users_count: 0,
                message: format!("Layanan {app_slug} di {base} belum terjangkau."),
            };
        }
    };

    let code = resp.status().as_u16();
    let body_text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&code) {
        let msg = summarize_json_error(&body_text, "Token Master ditolak atau endpoint tidak tersedia.");
        return BridgeMasterProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: code,
            api_version: String::new(),
            is_master: false,
            scopes: Vec::new(),
            users_count: 0,
            message: format!("HTTP {code}: {msg}"),
        };
    }

    let parsed: Value = serde_json::from_str(&body_text).unwrap_or_default();
    let api_version = parsed
        .get("api_version")
        .and_then(|v| v.as_str())
        .unwrap_or("1")
        .to_string();
    let scopes: Vec<String> = parsed
        .get("scopes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let is_master = parsed
        .get("is_master")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || scopes.iter().any(|s| s == "admin");
    let users_count = parsed
        .get("users_count")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    if !is_master {
        return BridgeMasterProbeResult {
            ok: false,
            app: app_slug.to_string(),
            status_code: code,
            api_version,
            is_master: false,
            scopes,
            users_count,
            message: "Token ini bukan Master Bridge (tidak memiliki scope 'admin'). Buat token Master lewat CLI terminal.".to_string(),
        };
    }

    BridgeMasterProbeResult {
        ok: true,
        app: app_slug.to_string(),
        status_code: code,
        api_version: api_version.clone(),
        is_master: true,
        scopes,
        users_count,
        message: format!("Master Bridge {app_slug} v{api_version} terhubung ({users_count} akun terdaftar)."),
    }
}

pub async fn fetch_bridge_directory_users(
    client: &Client,
    db: &HallDb,
    app_slug: &str,
) -> Result<Vec<BridgeDirectoryUser>, (u16, String)> {
    let fallback = if app_slug == "dompetmungil" {
        "http://127.0.0.1:1100"
    } else {
        "http://127.0.0.1:8080"
    };
    let Some(master_tok) = get_decrypted_master_token(db, app_slug) else {
        return Err((400, format!("Token Master Bridge untuk {app_slug} belum diatur oleh Admin.")));
    };
    let base = resolve_bridge_url(db, app_slug, fallback);
    let resp = client
        .get(format!("{base}/api/bridge/v1/users"))
        .header("X-Bridge-Token", &master_tok)
        .timeout(Duration::from_secs(4))
        .send()
        .await
        .map_err(|_| (502, format!("Layanan {app_slug} di {base} belum terjangkau.")))?;
    let code = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&code) {
        return Err((
            code,
            summarize_json_error(&text, "Gagal mengambil daftar akun dari aplikasi."),
        ));
    }
    let val: Value = serde_json::from_str(&text).unwrap_or_default();
    let arr = val.get("users").and_then(|v| v.as_array());
    let users = arr
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let username = item
                        .get("username")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if id.is_empty() && username.is_empty() {
                        return None;
                    }
                    let display_name = item
                        .get("display_name")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&username)
                        .to_string();
                    let role = item
                        .get("role")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let is_app_admin = item
                        .get("is_app_admin")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    Some(BridgeDirectoryUser {
                        id,
                        username,
                        display_name,
                        role,
                        is_app_admin,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(users)
}

pub async fn verify_bridge_user_credentials(
    client: &Client,
    db: &HallDb,
    app_slug: &str,
    username: &str,
    password: &str,
) -> Result<BridgeDirectoryUser, (u16, String)> {
    let fallback = if app_slug == "dompetmungil" {
        "http://127.0.0.1:1100"
    } else {
        "http://127.0.0.1:8080"
    };
    let Some(master_tok) = get_decrypted_master_token(db, app_slug) else {
        return Err((400, format!("Token Master Bridge untuk {app_slug} belum diatur oleh Admin.")));
    };
    let base = resolve_bridge_url(db, app_slug, fallback);
    let resp = client
        .post(format!("{base}/api/bridge/v1/users/verify"))
        .header("X-Bridge-Token", &master_tok)
        .timeout(Duration::from_secs(6))
        .json(&json!({
            "username": username.trim(),
            "password": password
        }))
        .send()
        .await
        .map_err(|_| (502, format!("Layanan {app_slug} di {base} belum terjangkau.")))?;
    let code = resp.status().as_u16();
    let text = resp.text().await.unwrap_or_default();
    if !(200..300).contains(&code) {
        return Err((
            code,
            summarize_json_error(&text, "Username atau password tidak sesuai."),
        ));
    }
    let val: Value = serde_json::from_str(&text).unwrap_or_default();
    let u = val.get("user").unwrap_or(&val);
    let id = u
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let uname = u
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or(username.trim())
        .trim()
        .to_string();
    let display_name = u
        .get("display_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&uname)
        .to_string();
    let role = u
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let is_app_admin = u
        .get("is_app_admin")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if id.is_empty() {
        return Err((502, "Respons verifikasi akun tidak memuat ID akun.".to_string()));
    }
    Ok(BridgeDirectoryUser {
        id,
        username: uname,
        display_name,
        role,
        is_app_admin,
    })
}

pub async fn fetch_bridge_meta_with_master(
    client: &Client,
    db: &HallDb,
    dm_account_id: &str,
) -> (Vec<BridgeAccountOption>, Vec<BridgeCategoryOption>) {
    if dm_account_id.trim().is_empty() {
        return (Vec::new(), Vec::new());
    }
    let Some(master_tok) = get_decrypted_master_token(db, "dompetmungil") else {
        return (Vec::new(), Vec::new());
    };
    let base = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");
    let mut accounts = Vec::new();
    let mut categories = Vec::new();
    if let Ok(r) = client
        .get(format!("{base}/api/bridge/v1/accounts"))
        .header("X-Bridge-Token", &master_tok)
        .header("X-Bridge-Account-Id", dm_account_id.trim())
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(v) = r.json::<Value>().await {
                accounts = parse_accounts_json(&v);
            }
        }
    }
    if let Ok(r) = client
        .get(format!("{base}/api/bridge/v1/categories"))
        .header("X-Bridge-Token", &master_tok)
        .header("X-Bridge-Account-Id", dm_account_id.trim())
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(v) = r.json::<Value>().await {
                categories = parse_categories_json(&v);
            }
        }
    }
    (accounts, categories)
}

pub async fn fetch_bridge_read_context_for_device(
    client: &Client,
    db: &HallDb,
    device: Option<&BridgeDeviceSessionRow>,
    raw_msg: &str,
) -> Option<String> {
    let dev = device?;
    let lower = raw_msg.to_ascii_lowercase();
    let ask_bugar = [
        "bugar", "kalori", "makan", "sarapan", "makan siang", "makan malam", "camilan",
        "protein", "karbo", "lemak", "olahraga", "lari", "gym", "workout", "air", "minum",
        "tidur", "berat", "progres", "hari ini", "rekap", "ringkasan",
    ]
    .iter()
    .any(|k| lower.contains(k));
    let ask_dm = [
        "dompet", "saldo", "uang", "pengeluaran", "pemasukan", "budget", "anggaran",
        "beli", "bayar", "belanja", "jajan", "gaji", "transfer", "rekening", "kategori",
        "bulan ini", "transaksi", "keuangan", "rekap", "ringkasan",
    ]
    .iter()
    .any(|k| lower.contains(k));

    let mut sections: Vec<String> = Vec::new();
    if ask_bugar && !dev.bugar_account_id.trim().is_empty() {
        if let Some(tok) = get_decrypted_master_token(db, "bugar") {
            let base = resolve_bridge_url(db, "bugar", "http://127.0.0.1:8080");
            let date = today_date_str();
            if let Ok(r) = client
                .get(format!("{base}/api/bridge/v1/summary?date={date}"))
                .header("X-Bridge-Token", &tok)
                .header("X-Bridge-Account-Id", dev.bugar_account_id.trim())
                .timeout(Duration::from_secs(3))
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(v) = r.json::<Value>().await {
                        let kcal = v.pointer("/nutrition/total_calories").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let prot = v.pointer("/nutrition/total_protein_g").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let food_cnt = v.pointer("/nutrition/count").and_then(|x| x.as_u64()).unwrap_or(0);
                        let target_kcal = v.pointer("/profile/target_calories").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let water_ml = v.pointer("/daily_habit/water_ml").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let cardio_cnt = v.get("cardio_logs").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                        let wo_cnt = v.get("workout_logs").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                        sections.push(format!(
                            "Ringkasan Bugar ({date}, Zero-ID): makanan={food_cnt} menu, kalori={kcal:.0}/{target_kcal:.0} kkal, protein={prot:.0} g, air={water_ml:.0} ml, kardio={cardio_cnt}, latihan_beban={wo_cnt}."
                        ));
                    }
                }
            }
        }
    }

    if ask_dm && !dev.dm_account_id.trim().is_empty() {
        if let Some(tok) = get_decrypted_master_token(db, "dompetmungil") {
            let base = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");
            let month = &today_date_str()[..7];
            if let Ok(r) = client
                .get(format!("{base}/api/bridge/v1/summary?month={month}"))
                .header("X-Bridge-Token", &tok)
                .header("X-Bridge-Account-Id", dev.dm_account_id.trim())
                .timeout(Duration::from_secs(3))
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(v) = r.json::<Value>().await {
                        let bal = v.pointer("/overview/total_balance").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let m_inc = v.pointer("/overview/month_income").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let m_exp = v.pointer("/overview/month_expense").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        sections.push(format!(
                            "Ringkasan DompetMungil ({month}, Zero-ID): total_saldo={}, pemasukan_bulan={}, pengeluaran_bulan={}.",
                            format_rupiah(bal),
                            format_rupiah(m_inc),
                            format_rupiah(m_exp),
                        ));
                    }
                }
            }
            let (accs, cats) = fetch_bridge_meta_with_master(client, db, &dev.dm_account_id).await;
            if !accs.is_empty() {
                let acc_list = accs
                    .iter()
                    .take(10)
                    .map(|a| format!("{} (id:{})", a.name, a.id))
                    .collect::<Vec<_>>()
                    .join(", ");
                sections.push(format!("Daftar dompet/rekening DompetMungil: {acc_list}."));
            }
            if !cats.is_empty() {
                let cat_list = cats
                    .iter()
                    .take(16)
                    .map(|c| format!("{} [{}] (id:{})", c.name, c.category_type, c.id))
                    .collect::<Vec<_>>()
                    .join(", ");
                sections.push(format!("Daftar kategori DompetMungil: {cat_list}."));
            }
        }
    }

    if sections.is_empty() {
        None
    } else {
        Some(sections.join("\n"))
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
        "catat", "masukkan", "masukin", "simpan", "beli", "bayar", "lari", "makan",
        "sarapan", "minum", "tidur", "rp", "rb", "ribu", "juta", "km", "menit", "kg",
        "kalori", "gym", "workout",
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
    RE.get_or_init(|| {
        Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*(?:menit|mnt|min)\b").expect("min regex")
    })
}

fn weight_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)berat(?:\s+badan)?\s*(\d+(?:[.,]\d+)?)\s*kg\b").expect("weight regex")
    })
}

fn water_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*(ml|liter|l)\b").expect("water regex"))
}

fn drafts_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<bh_drafts>\s*(.*?)\s*</bh_drafts>").expect("drafts tag regex"))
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

pub fn normalize_meal_type(raw: &str) -> &'static str {
    let l = raw.trim().to_ascii_lowercase();
    if l.contains("breakfast") || l.contains("sarapan") || l.contains("pagi") {
        "breakfast"
    } else if l.contains("lunch") || l.contains("siang") {
        "lunch"
    } else if l.contains("dinner") || l.contains("malam") {
        "dinner"
    } else {
        "snack"
    }
}

pub fn meal_type_label(meal_type: &str) -> &'static str {
    match meal_type {
        "breakfast" => "Sarapan",
        "lunch" => "Makan Siang",
        "dinner" => "Makan Malam",
        _ => "Camilan",
    }
}

fn extract_food_name_hint(message: &str) -> Option<String> {
    let lower = message.to_ascii_lowercase();
    let markers = [
        "sarapan ",
        "makan pagi ",
        "makan siang ",
        "makan malam ",
        "camilan ",
        "ngemil ",
        "makan ",
    ];
    for m in markers {
        if let Some(idx) = lower.find(m) {
            // Skip when preceded immediately by buying verb ("beli sarapan bubur 18rb")
            let prefix = lower[..idx].trim_end();
            if prefix.ends_with("beli")
                || prefix.ends_with("bayar")
                || prefix.ends_with("belanja")
                || prefix.ends_with("jajan")
                || prefix.ends_with("ongkos")
            {
                continue;
            }
            let tail = message[idx + m.len()..].trim();
            let stop_words = [" lalu ", " terus ", " dan minum ", " sama minum ", " minum ", ".", ","];
            let mut cut = tail.len();
            let tail_l = tail.to_ascii_lowercase();
            for sw in stop_words {
                if let Some(pos) = tail_l.find(sw) {
                    if pos > 0 && pos < cut {
                        cut = pos;
                    }
                }
            }
            let name = tail[..cut].trim().chars().take(64).collect::<String>();
            if name.len() >= 2 {
                return Some(name);
            }
        }
    }
    None
}

pub fn detect_chat_save_confirmation(message: &str) -> Option<Option<&'static str>> {
    let lower = message.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.split_whitespace().count() > 12 {
        return None;
    }
    // Reject negation or new price/metric narration
    let neg_or_new = [
        "jangan", "batal", "tidak jadi", "ga jadi", "gak jadi", "engga", "nggak",
        "beli ", "bayar ", "lari ", "km", "rp", "rb", "ribu", "juta", "ml", "kg",
    ];
    if neg_or_new.iter().any(|w| lower.contains(w)) {
        return None;
    }
    let confirm_phrases = [
        "okey masukkan",
        "oke masukkan",
        "ok masukkan",
        "ya masukkan",
        "iya masukkan",
        "masukkan ya",
        "masukkan ke",
        "masukin ke",
        "masukin ya",
        "ya simpan",
        "iya simpan",
        "oke simpan",
        "okey simpan",
        "ok simpan",
        "simpan sekarang",
        "simpan saja",
        "simpan aja",
        "simpan ya",
        "lanjut simpan",
        "ya catat",
        "iya catat",
        "oke catat",
        "okey catat",
        "catat ya",
        "konfirmasi simpan",
        "ya konfirmasi",
    ];
    let matched = confirm_phrases.iter().any(|p| lower.contains(p))
        || matches!(lower.as_str(), "ya" | "iya" | "oke" | "okey" | "ok" | "simpan" | "konfirmasi" | "gas simpan");
    if !matched {
        return None;
    }
    if lower.contains("bugar") {
        Some(Some("bugar"))
    } else if lower.contains("dompet") {
        Some(Some("dompetmungil"))
    } else {
        Some(None)
    }
}

pub fn extract_ai_drafts_block(raw_reply: &str) -> (String, Vec<Value>) {
    let mut items = Vec::new();
    for cap in drafts_tag_re().captures_iter(raw_reply) {
        if let Some(m) = cap.get(1) {
            let candidate = m
                .as_str()
                .trim()
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();
            if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(candidate) {
                items.extend(arr);
            } else if let Ok(obj @ Value::Object(_)) = serde_json::from_str::<Value>(candidate) {
                items.push(obj);
            }
        }
    }
    let cleaned = drafts_tag_re().replace_all(raw_reply, "").trim().to_string();
    (cleaned, items)
}

pub fn enforce_anti_hallucination_reply(
    reply: &str,
    drafts_created: usize,
    confirmed_now: bool,
) -> String {
    if confirmed_now {
        return reply.to_string();
    }
    let lower = reply.to_ascii_lowercase();
    let false_claims = [
        "sudah saya masukkan",
        "sudah dimasukkan",
        "sudah tersimpan",
        "sudah saya simpan",
        "berhasil disimpan",
        "sudah tercatat",
        "telah saya catat",
        "sudah saya catat",
        "catatan sudah disimpan",
    ];
    if false_claims.iter().any(|c| lower.contains(c)) {
        if drafts_created > 0 {
            return format!(
                "Catatan belum disimpan otomatis. Saya sudah menyiapkan {drafts_created} Kartu Verifikasi di bawah agar Anda dapat memeriksa detailnya (termasuk estimasi nutrisi AI bila ada). Tekan Konfirmasi & Simpan atau balas \"ya simpan\" untuk benar-benar mengirim ke aplikasi."
            );
        }
        return "Catatan belum tersimpan ke Bugar maupun DompetMungil karena belum ada draft verifikasi yang siap dikirim. Sebutkan ulang detail singkat (mis. menu makanan/waktu makan, jenis olahraga & durasi, atau nominal pengeluaran) agar saya siapkan Kartu Verifikasi.".to_string();
    }
    reply.to_string()
}

pub fn store_ai_extracted_drafts(
    db: &HallDb,
    items: &[Value],
    profile_id: &str,
    device_session_id: &str,
    bugar_label: &str,
    dm_label: &str,
    dm_default_account_id: &str,
    dm_default_account_name: &str,
) -> Vec<PendingDraftView> {
    let date = today_date_str();
    let now = now_unix_i64();
    let mut saved = Vec::new();

    for item in items.iter().take(6) {
        let target_raw = item
            .get("target_app")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let dtype_raw = item
            .get("draft_type")
            .or_else(|| item.get("type"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let item_date = item
            .get("date")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| s.len() == 10 && s.chars().nth(4) == Some('-'))
            .unwrap_or(&date)
            .to_string();

        if target_raw == "bugar" {
            match dtype_raw.as_str() {
                "food" | "meal" | "makanan" => {
                    let food_name = item
                        .get("food_name")
                        .or_else(|| item.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    if food_name.is_empty() {
                        continue;
                    }
                    let meal_type = normalize_meal_type(
                        item.get("meal_type").and_then(|v| v.as_str()).unwrap_or("snack"),
                    );
                    let serving_count = item
                        .get("serving_count")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0)
                        .clamp(0.1, 50.0);
                    let serving_unit = item
                        .get("serving_unit")
                        .and_then(|v| v.as_str())
                        .unwrap_or("porsi")
                        .trim();
                    let calories = item.get("calories").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 20_000.0);
                    let protein_g = item.get("protein_g").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 1000.0);
                    let carbs_g = item.get("carbs_g").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 2000.0);
                    let fat_g = item.get("fat_g").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 1000.0);
                    let estimated = item
                        .get("estimated_by_ai")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(calories > 0.0);

                    let payload = json!({
                        "date": item_date,
                        "meal_type": meal_type,
                        "food_name": food_name,
                        "serving_count": serving_count,
                        "serving_unit": if serving_unit.is_empty() { "porsi" } else { serving_unit },
                        "calories": calories.round(),
                        "protein_g": (protein_g * 10.0).round() / 10.0,
                        "carbs_g": (carbs_g * 10.0).round() / 10.0,
                        "fat_g": (fat_g * 10.0).round() / 10.0,
                        "estimated_by_ai": estimated
                    });
                    let summary = format!(
                        "{}: {food_name} ({:.1} {}, {:.0} kkal, P {:.0}g / K {:.0}g / L {:.0}g) pada {item_date}.",
                        meal_type_label(meal_type),
                        serving_count,
                        if serving_unit.is_empty() { "porsi" } else { serving_unit },
                        calories.round(),
                        protein_g,
                        carbs_g,
                        fat_g
                    );
                    let row = PendingDraftRow {
                        id: new_draft_id("bugar_food"),
                        target_app: "bugar".to_string(),
                        draft_type: "food".to_string(),
                        title: format!("Catatan {}: {food_name}", meal_type_label(meal_type)),
                        summary,
                        payload_json: payload.to_string(),
                        status: "PENDING".to_string(),
                        error_message: String::new(),
                        profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                        account_label: bugar_label.to_string(),
                        created_at: now,
                        updated_at: now,
                    };
                    if db.create_draft(&row).is_ok() {
                        saved.push(PendingDraftView::from_row(&row));
                    }
                }
                "workout" | "latihan" => {
                    let routine_name = item
                        .get("routine_name")
                        .or_else(|| item.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Latihan Beban")
                        .trim();
                    let duration_minutes = item
                        .get("duration_minutes")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(30.0)
                        .clamp(1.0, 1440.0)
                        .round() as u32;
                    let total_volume_kg = item
                        .get("total_volume_kg")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        .max(0.0);
                    let notes = item.get("notes").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let payload = json!({
                        "date": item_date,
                        "routine_name": routine_name,
                        "duration_minutes": duration_minutes,
                        "total_volume_kg": total_volume_kg,
                        "notes": notes
                    });
                    let row = PendingDraftRow {
                        id: new_draft_id("bugar_wo"),
                        target_app: "bugar".to_string(),
                        draft_type: "workout".to_string(),
                        title: format!("Catatan Latihan: {routine_name}"),
                        summary: format!("{routine_name} selama {duration_minutes} menit pada {item_date}."),
                        payload_json: payload.to_string(),
                        status: "PENDING".to_string(),
                        error_message: String::new(),
                        profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                        account_label: bugar_label.to_string(),
                        created_at: now,
                        updated_at: now,
                    };
                    if db.create_draft(&row).is_ok() {
                        saved.push(PendingDraftView::from_row(&row));
                    }
                }
                "cardio" => {
                    let act = item
                        .get("activity_type")
                        .or_else(|| item.get("activity"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("running")
                        .trim();
                    let dist = item.get("distance_km").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 500.0);
                    let dur = item.get("duration_minutes").and_then(|v| v.as_f64()).unwrap_or(20.0).clamp(1.0, 1440.0);
                    let cal = item.get("calories_burned").and_then(|v| v.as_f64()).unwrap_or((dur * 8.0).round()).max(0.0);
                    let payload = json!({
                        "date": item_date,
                        "activity_type": act,
                        "distance_km": dist,
                        "duration_minutes": dur,
                        "calories_burned": cal
                    });
                    let row = PendingDraftRow {
                        id: new_draft_id("bugar_cardio"),
                        target_app: "bugar".to_string(),
                        draft_type: "cardio".to_string(),
                        title: format!("Catatan Kardio: {act}"),
                        summary: format!("{act} {dist:.1} km selama {dur:.0} menit pada {item_date}."),
                        payload_json: payload.to_string(),
                        status: "PENDING".to_string(),
                        error_message: String::new(),
                        profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                        account_label: bugar_label.to_string(),
                        created_at: now,
                        updated_at: now,
                    };
                    if db.create_draft(&row).is_ok() {
                        saved.push(PendingDraftView::from_row(&row));
                    }
                }
                "body_metric" | "weight" => {
                    let w = item.get("weight_kg").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if w <= 10.0 || w > 400.0 {
                        continue;
                    }
                    let payload = json!({
                        "date": item_date,
                        "weight_kg": w,
                        "bmi": 0.0
                    });
                    let row = PendingDraftRow {
                        id: new_draft_id("bugar_weight"),
                        target_app: "bugar".to_string(),
                        draft_type: "body_metric".to_string(),
                        title: "Catatan Berat Badan".to_string(),
                        summary: format!("Berat badan {w:.1} kg pada {item_date}."),
                        payload_json: payload.to_string(),
                        status: "PENDING".to_string(),
                        error_message: String::new(),
                        profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                        account_label: bugar_label.to_string(),
                        created_at: now,
                        updated_at: now,
                    };
                    if db.create_draft(&row).is_ok() {
                        saved.push(PendingDraftView::from_row(&row));
                    }
                }
                "habit" | "water" => {
                    let water_ml = item.get("water_ml").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 15_000.0);
                    let sleep_minutes = item.get("sleep_minutes").and_then(|v| v.as_u64()).unwrap_or(0);
                    let steps = item.get("steps").and_then(|v| v.as_u64()).unwrap_or(0);
                    if water_ml <= 0.0 && sleep_minutes == 0 && steps == 0 {
                        continue;
                    }
                    let payload = json!({
                        "date": item_date,
                        "water_ml": water_ml,
                        "sleep_minutes": sleep_minutes,
                        "sleep_quality": item.get("sleep_quality").and_then(|v| v.as_u64()).unwrap_or(3),
                        "steps": steps
                    });
                    let row = PendingDraftRow {
                        id: new_draft_id("bugar_habit"),
                        target_app: "bugar".to_string(),
                        draft_type: "habit".to_string(),
                        title: if water_ml > 0.0 {
                            "Catatan Air Minum".to_string()
                        } else {
                            "Catatan Kebiasaan Harian".to_string()
                        },
                        summary: format!(
                            "Air minum {:.0} ml, tidur {} menit, langkah {} pada {item_date}.",
                            water_ml, sleep_minutes, steps
                        ),
                        payload_json: payload.to_string(),
                        status: "PENDING".to_string(),
                        error_message: String::new(),
                        profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                        account_label: bugar_label.to_string(),
                        created_at: now,
                        updated_at: now,
                    };
                    if db.create_draft(&row).is_ok() {
                        saved.push(PendingDraftView::from_row(&row));
                    }
                }
                _ => {}
            }
        } else if target_raw == "dompetmungil" {
            let kind = match dtype_raw.as_str() {
                "income" | "pemasukan" => "income",
                "transfer" => "transfer",
                "expense" | "pengeluaran" | "" => "expense",
                _ => continue,
            };
            let amount = item.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if amount <= 0.0 || !amount.is_finite() {
                continue;
            }
            let note = item
                .get("note")
                .and_then(|v| v.as_str())
                .unwrap_or("Catatan dari Asisten")
                .trim();
            let acc_id = item
                .get("account_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(dm_default_account_id);
            let cat_id = item
                .get("category_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            let to_acc_id = item
                .get("to_account_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            let title = match kind {
                "income" => "Catatan Pemasukan".to_string(),
                "transfer" => "Catatan Transfer".to_string(),
                _ => "Catatan Pengeluaran".to_string(),
            };
            let acc_label = if !dm_default_account_name.is_empty() && acc_id == dm_default_account_id {
                format!("{dm_label} / {dm_default_account_name}")
                    .trim_start_matches(" / ")
                    .to_string()
            } else {
                dm_label.to_string()
            };
            let payload = json!({
                "type": kind,
                "amount": amount,
                "date": item_date,
                "note": note,
                "account_id": acc_id,
                "to_account_id": to_acc_id,
                "category_id": cat_id
            });
            let row = PendingDraftRow {
                id: new_draft_id("dm_tx"),
                target_app: "dompetmungil".to_string(),
                draft_type: kind.to_string(),
                title: title.clone(),
                summary: format!("{} sebesar {} ({note}) pada {item_date}.", title, format_rupiah(amount)),
                payload_json: payload.to_string(),
                status: "PENDING".to_string(),
                error_message: String::new(),
                profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                account_label: acc_label,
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

#[allow(dead_code)]
pub fn parse_and_store_local_drafts(db: &HallDb, message: &str) -> Vec<PendingDraftView> {
    parse_and_store_local_drafts_for_profile(db, message, "", "", "", "", "", "")
}

#[allow(clippy::too_many_arguments)]
pub fn parse_and_store_local_drafts_for_profile(
    db: &HallDb,
    message: &str,
    profile_id: &str,
    device_session_id: &str,
    bugar_label: &str,
    dm_label: &str,
    dm_default_account_id: &str,
    dm_default_account_name: &str,
) -> Vec<PendingDraftView> {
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
            profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
            account_label: bugar_label.to_string(),
            created_at: now,
            updated_at: now,
        };
        if db.create_draft(&row).is_ok() {
            saved.push(PendingDraftView::from_row(&row));
        }
    } else if ["gym", "angkat beban", "latihan beban", "push up", "pull up", "squat", "workout", "plank"]
        .iter()
        .any(|k| lower.contains(k))
    {
        let duration_minutes = min_re()
            .captures(message)
            .and_then(|c| c.get(1))
            .and_then(|m| parse_f64_indo(m.as_str()))
            .unwrap_or(30.0)
            .round() as u32;
        let payload = json!({
            "date": date,
            "routine_name": "Latihan Beban",
            "duration_minutes": duration_minutes,
            "total_volume_kg": 0.0,
            "notes": message.chars().take(100).collect::<String>()
        });
        let row = PendingDraftRow {
            id: new_draft_id("bugar_wo"),
            target_app: "bugar".to_string(),
            draft_type: "workout".to_string(),
            title: "Catatan Latihan: Latihan Beban".to_string(),
            summary: format!("Latihan Beban selama {duration_minutes} menit pada {date}."),
            payload_json: payload.to_string(),
            status: "PENDING".to_string(),
            error_message: String::new(),
            profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
            account_label: bugar_label.to_string(),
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
                profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                account_label: bugar_label.to_string(),
                created_at: now,
                updated_at: now,
            };
            if db.create_draft(&row).is_ok() {
                saved.push(PendingDraftView::from_row(&row));
            }
        }
    }

    // 1b. Food log extraction (skip when purely part of a buying phrase like "beli sarapan bubur 18rb")
    if let Some(food_name) = extract_food_name_hint(message) {
        let meal_type = normalize_meal_type(&lower);
        let payload = json!({
            "date": date,
            "meal_type": meal_type,
            "food_name": food_name,
            "serving_count": 1.0,
            "serving_unit": "porsi",
            "calories": 0.0,
            "protein_g": 0.0,
            "carbs_g": 0.0,
            "fat_g": 0.0,
            "estimated_by_ai": false
        });
        let row = PendingDraftRow {
            id: new_draft_id("bugar_food"),
            target_app: "bugar".to_string(),
            draft_type: "food".to_string(),
            title: format!("Catatan {}: {food_name}", meal_type_label(meal_type)),
            summary: format!(
                "{}: {food_name} (1 porsi) pada {date}. Periksa atau isi estimasi kalori sebelum menyimpan.",
                meal_type_label(meal_type)
            ),
            payload_json: payload.to_string(),
            status: "PENDING".to_string(),
            error_message: String::new(),
            profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
            account_label: bugar_label.to_string(),
            created_at: now,
            updated_at: now,
        };
        if db.create_draft(&row).is_ok() {
            saved.push(PendingDraftView::from_row(&row));
        }
    }

    // 1c. Water habit extraction (default 250 ml when unit not specified)
    if lower.contains("minum air") || lower.contains("air putih") {
        let water_ml = if let Some(cap) = water_re().captures(message) {
            let raw_val = cap.get(1).and_then(|m| parse_f64_indo(m.as_str())).unwrap_or(250.0);
            let unit = cap.get(2).map(|m| m.as_str().to_ascii_lowercase()).unwrap_or_default();
            if unit == "liter" || unit == "l" {
                raw_val * 1000.0
            } else {
                raw_val
            }
        } else {
            250.0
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
                profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                account_label: bugar_label.to_string(),
                created_at: now,
                updated_at: now,
            };
            if db.create_draft(&row).is_ok() {
                saved.push(PendingDraftView::from_row(&row));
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
        let mut chosen_amount: Option<f64> = None;
        for cap in amount_re().captures_iter(message) {
            let num = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            let unit = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            let full = cap.get(0).map(|m| m.as_str()).unwrap_or("").to_ascii_lowercase();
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
            let acc_label = if !dm_default_account_name.is_empty() {
                format!("{dm_label} / {dm_default_account_name}")
                    .trim_start_matches(" / ")
                    .to_string()
            } else {
                dm_label.to_string()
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
                "account_id": dm_default_account_id,
                "to_account_id": "",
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
                profile_id: profile_id.to_string(),
                device_session_id: device_session_id.to_string(),
                account_label: acc_label,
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
    pub profile_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConfirmDraftResponse {
    pub ok: bool,
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs_auth: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs_app_login: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub login_app: Option<String>,
}

pub(crate) fn resolve_bridge_url(db: &HallDb, slug: &str, fallback: &str) -> String {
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
    profile: Option<&BridgeProfileRow>,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
            },
        );
    }

    let mut payload: Value = serde_json::from_str(&draft.payload_json).unwrap_or_else(|_| json!({}));
    if let (Some(edits), Some(dst_obj)) = (
        req.edits.as_ref().and_then(|e| e.as_object()),
        payload.as_object_mut(),
    ) {
        for (k, v) in edits {
            dst_obj.insert(k.clone(), v.clone());
        }
    }

    match draft.target_app.as_str() {
        "bugar" => confirm_bugar(client, db, &draft, &payload, req.bugar_pin.as_deref(), profile).await,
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
                profile,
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
                    needs_app_login: None,
                    login_app: None,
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
    profile: Option<&BridgeProfileRow>,
) -> (u16, ConfirmDraftResponse) {
    let base_url = resolve_bridge_url(db, "bugar", "http://127.0.0.1:8080");
    let date = payload
        .get("date")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(today_date_str);

    // Prefer Bridge API v1 token when configured on the active profile
    if let Some(p) = profile {
        let bridge_tok = db
            .decrypt_secret(&p.bugar_token_enc)
            .ok()
            .unwrap_or_default();
        if !bridge_tok.trim().is_empty() {
            let mut body = json!({
                "client_entry_id": draft.id,
                "date": date,
                "food_logs": [],
                "workout_logs": [],
                "cardio_logs": [],
                "body_metric_logs": [],
                "daily_habit_logs": []
            });

            match draft.draft_type.as_str() {
                "food" => {
                    let meal_type = normalize_meal_type(
                        payload.get("meal_type").and_then(|v| v.as_str()).unwrap_or("snack"),
                    );
                    body["food_logs"] = json!([{
                        "food_name": payload.get("food_name").and_then(|v| v.as_str()).unwrap_or("Makanan"),
                        "meal_type": meal_type,
                        "serving_count": payload.get("serving_count").and_then(|v| v.as_f64()).unwrap_or(1.0).max(0.1),
                        "serving_unit": payload.get("serving_unit").and_then(|v| v.as_str()).unwrap_or("porsi"),
                        "calories": payload.get("calories").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                        "protein_g": payload.get("protein_g").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                        "carbs_g": payload.get("carbs_g").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                        "fat_g": payload.get("fat_g").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                        "date": date
                    }]);
                }
                "workout" => {
                    body["workout_logs"] = json!([{
                        "routine_name": payload.get("routine_name").and_then(|v| v.as_str()).unwrap_or("Latihan Beban"),
                        "duration_minutes": payload.get("duration_minutes").and_then(|v| v.as_u64()).unwrap_or(30).max(1),
                        "total_volume_kg": payload.get("total_volume_kg").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                        "notes": payload.get("notes").and_then(|v| v.as_str()).unwrap_or(""),
                        "exercises": [],
                        "date": date
                    }]);
                }
                "cardio" => {
                    body["cardio_logs"] = json!([{
                        "activity": payload.get("activity_type").or_else(|| payload.get("activity")).and_then(|v| v.as_str()).unwrap_or("running"),
                        "distance_km": payload.get("distance_km").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                        "duration_minutes": payload.get("duration_minutes").and_then(|v| v.as_f64()).unwrap_or(20.0).max(1.0),
                        "calories_burned": payload.get("calories_burned").and_then(|v| v.as_f64()),
                        "date": date
                    }]);
                }
                "body_metric" => {
                    body["body_metric_logs"] = json!([{
                        "weight_kg": payload.get("weight_kg").and_then(|v| v.as_f64()).unwrap_or(0.0),
                        "date": date
                    }]);
                }
                "habit" => {
                    let sleep_minutes = payload
                        .get("sleep_minutes")
                        .and_then(|v| v.as_u64())
                        .filter(|&n| n > 0)
                        .or_else(|| {
                            payload
                                .get("sleep_hours")
                                .and_then(|v| v.as_f64())
                                .filter(|&h| h > 0.0)
                                .map(|h| (h * 60.0).round() as u64)
                        });
                    body["daily_habit_logs"] = json!([{
                        "water_ml": payload.get("water_ml").and_then(|v| v.as_f64()).filter(|&v| v > 0.0),
                        "sleep_minutes": sleep_minutes,
                        "sleep_quality": payload.get("sleep_quality").and_then(|v| v.as_u64()),
                        "steps": payload.get("steps").and_then(|v| v.as_u64()).filter(|&n| n > 0),
                        "date": date
                    }]);
                }
                _ => {}
            }

            let resp = client
                .post(format!("{base_url}/api/bridge/v1/logs"))
                .header("X-Bridge-Token", bridge_tok.trim())
                .header("Idempotency-Key", &draft.id)
                .timeout(Duration::from_secs(6))
                .json(&body)
                .send()
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    let v = r.json::<Value>().await.unwrap_or_default();
                    let replay = v.get("idempotent_replay").and_then(|b| b.as_bool()).unwrap_or(false);
                    let acct = if !p.bugar_account_label.is_empty() {
                        format!(" ({})", p.bugar_account_label)
                    } else {
                        String::new()
                    };
                    let msg = if replay {
                        format!("Sudah tersimpan sebelumnya di Bugar{acct} (idempotent).")
                    } else {
                        format!("Berhasil disimpan ke Bugar{acct} via Bridge API.")
                    };
                    let _ = db.update_draft_status(&draft.id, "CONFIRMED", "", Some(&payload.to_string()));
                    return (
                        200,
                        ConfirmDraftResponse {
                            ok: true,
                            status: "CONFIRMED".to_string(),
                            message: msg,
                            needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
                        },
                    );
                }
                Ok(r) => {
                    let code = r.status().as_u16();
                    let raw_body = r.text().await.unwrap_or_default();
                    let detail = summarize_json_error(&raw_body, "Bridge Bugar menolak permintaan.");
                    let msg = format!("Bugar Bridge HTTP {code}: {detail}");
                    let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
                    return (
                        code,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
                        },
                    );
                }
                Err(_) => {
                    let msg = format!("Gagal mengirim data ke Bugar Bridge ({base_url}).");
                    let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
                    return (
                        502,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
                        },
                    );
                }
            }
        }
    }

    // Legacy fallback: /api/sync + BUGAR_PIN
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
                    needs_app_login: None,
                    login_app: None,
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
                    message: "Bugar memerlukan PIN akses (atau atur Token Bridge bhb_... di Pengaturan Admin > Bridge & AI agar tanpa PIN).".to_string(),
                    needs_auth: Some("bugar_pin".to_string()),
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
                    },
                );
            }
        }
    }

    let ts_ms = now_unix_i64() * 1000;
    let mut food_logs = Vec::new();
    let mut workout_logs = Vec::new();
    let mut cardio_logs = Vec::new();
    let mut body_metric_logs = Vec::new();
    let mut daily_habit_logs = Vec::new();

    match draft.draft_type.as_str() {
        "food" => {
            food_logs.push(json!({
                "id": draft.id,
                "user_id": "local",
                "date": date,
                "meal_type": normalize_meal_type(payload.get("meal_type").and_then(|v| v.as_str()).unwrap_or("snack")),
                "food_name": payload.get("food_name").and_then(|v| v.as_str()).unwrap_or("Makanan"),
                "serving_count": payload.get("serving_count").and_then(|v| v.as_f64()).unwrap_or(1.0),
                "serving_unit": payload.get("serving_unit").and_then(|v| v.as_str()).unwrap_or("porsi"),
                "calories": payload.get("calories").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "protein_g": payload.get("protein_g").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "carbs_g": payload.get("carbs_g").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "fat_g": payload.get("fat_g").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "updated_at": ts_ms
            }));
        }
        "workout" => {
            workout_logs.push(json!({
                "id": draft.id,
                "user_id": "local",
                "date": date,
                "routine_name": payload.get("routine_name").and_then(|v| v.as_str()).unwrap_or("Latihan Beban"),
                "exercises": [],
                "duration_minutes": payload.get("duration_minutes").and_then(|v| v.as_u64()).unwrap_or(30),
                "total_volume_kg": payload.get("total_volume_kg").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "notes": payload.get("notes").and_then(|v| v.as_str()).unwrap_or(""),
                "is_pr": false,
                "updated_at": ts_ms
            }));
        }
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
        "food_logs": food_logs,
        "workout_logs": workout_logs,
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
            let _ = db.update_draft_status(&draft.id, "CONFIRMED", "", Some(&payload.to_string()));
            (
                200,
                ConfirmDraftResponse {
                    ok: true,
                    status: "CONFIRMED".to_string(),
                    message: "Berhasil disimpan ke Bugar.".to_string(),
                    needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
    profile: Option<&BridgeProfileRow>,
) -> (u16, ConfirmDraftResponse) {
    let base_url = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");

    // Prefer Bridge API v1 token when configured on the active profile
    if let Some(p) = profile {
        let bridge_tok = db
            .decrypt_secret(&p.dm_token_enc)
            .ok()
            .unwrap_or_default();
        if !bridge_tok.trim().is_empty() {
            let mut account_id = account_id_override.unwrap_or("").trim().to_string();
            if account_id.is_empty() {
                account_id = payload
                    .get("account_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            if account_id.is_empty() {
                account_id = p.dm_default_account_id.trim().to_string();
            }
            let mut category_id = category_id_override.unwrap_or("").trim().to_string();
            if category_id.is_empty() {
                category_id = payload
                    .get("category_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            let to_account_id = payload
                .get("to_account_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let tx_body = json!({
                "client_tx_id": draft.id,
                "account_id": account_id,
                "to_account_id": to_account_id,
                "category_id": category_id,
                "type": payload.get("type").and_then(|v| v.as_str()).unwrap_or("expense"),
                "amount": payload.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "date": payload.get("date").and_then(|v| v.as_str()).unwrap_or(&today_date_str()),
                "note": payload.get("note").and_then(|v| v.as_str()).unwrap_or("")
            });

            match client
                .post(format!("{base_url}/api/bridge/v1/transactions"))
                .header("X-Bridge-Token", bridge_tok.trim())
                .header("Idempotency-Key", &draft.id)
                .timeout(Duration::from_secs(6))
                .json(&tx_body)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    let v = r.json::<Value>().await.unwrap_or_default();
                    let replay = v.get("idempotent_replay").and_then(|b| b.as_bool()).unwrap_or(false);
                    let acct = if !p.dm_default_account_name.is_empty() && account_id == p.dm_default_account_id {
                        format!(" ({})", p.dm_default_account_name)
                    } else if !p.dm_account_label.is_empty() {
                        format!(" ({})", p.dm_account_label)
                    } else {
                        String::new()
                    };
                    let msg = if replay {
                        format!("Transaksi sudah tersimpan sebelumnya di DompetMungil{acct} (idempotent).")
                    } else {
                        format!("Transaksi berhasil disimpan ke DompetMungil{acct} via Bridge API.")
                    };
                    let _ = db.update_draft_status(&draft.id, "CONFIRMED", "", Some(&payload.to_string()));
                    return (
                        200,
                        ConfirmDraftResponse {
                            ok: true,
                            status: "CONFIRMED".to_string(),
                            message: msg,
                            needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
                        },
                    );
                }
                Ok(r) => {
                    let code = r.status().as_u16();
                    let raw_body = r.text().await.unwrap_or_default();
                    let detail = summarize_json_error(&raw_body, "Bridge DompetMungil menolak transaksi.");
                    let msg = format!("DompetMungil Bridge HTTP {code}: {detail}");
                    let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
                    return (
                        code,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
                        },
                    );
                }
                Err(_) => {
                    let msg = format!("Gagal mengirim transaksi ke DompetMungil Bridge ({base_url}).");
                    let _ = db.update_draft_status(&draft.id, "PENDING", &msg, Some(&payload.to_string()));
                    return (
                        502,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
                        },
                    );
                }
            }
        }
    }

    // Legacy fallback: ephemeral username/password login
    let user = username.unwrap_or("").trim();
    let pass = password.unwrap_or("");
    if user.is_empty() || pass.is_empty() {
        return (
            401,
            ConfirmDraftResponse {
                ok: false,
                status: "PENDING".to_string(),
                message: "Masukkan username dan password DompetMungil (atau atur Token Bridge bhb_... di Pengaturan Admin > Bridge & AI agar tanpa login ulang)."
                    .to_string(),
                needs_auth: Some("dompetmungil_login".to_string()),
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
                },
            );
        }
    };

    let mut account_id = account_id_override.unwrap_or("").trim().to_string();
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

    let mut category_id = category_id_override.unwrap_or("").trim().to_string();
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
            let _ = client
                .post(format!("{base_url}/api/v1/auth/logout"))
                .header("X-Auth-Token", &token)
                .timeout(Duration::from_secs(2))
                .send()
                .await;
            let _ = db.update_draft_status(&draft.id, "CONFIRMED", "", Some(&payload.to_string()));
            (
                200,
                ConfirmDraftResponse {
                    ok: true,
                    status: "CONFIRMED".to_string(),
                    message: "Transaksi berhasil disimpan ke DompetMungil.".to_string(),
                    needs_auth: None,
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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

fn build_bugar_bridge_log_body(draft: &PendingDraftRow, payload: &Value, date: &str) -> Value {
    let mut body = json!({
        "client_entry_id": draft.id,
        "date": date,
        "food_logs": [],
        "workout_logs": [],
        "cardio_logs": [],
        "body_metric_logs": [],
        "daily_habit_logs": []
    });

    match draft.draft_type.as_str() {
        "food" => {
            let meal_type = normalize_meal_type(
                payload
                    .get("meal_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("snack"),
            );
            body["food_logs"] = json!([{
                "food_name": payload.get("food_name").and_then(|v| v.as_str()).unwrap_or("Makanan"),
                "meal_type": meal_type,
                "serving_count": payload.get("serving_count").and_then(|v| v.as_f64()).unwrap_or(1.0).max(0.1),
                "serving_unit": payload.get("serving_unit").and_then(|v| v.as_str()).unwrap_or("porsi"),
                "calories": payload.get("calories").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                "protein_g": payload.get("protein_g").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                "carbs_g": payload.get("carbs_g").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                "fat_g": payload.get("fat_g").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                "date": date
            }]);
        }
        "workout" => {
            body["workout_logs"] = json!([{
                "routine_name": payload.get("routine_name").and_then(|v| v.as_str()).unwrap_or("Latihan Beban"),
                "duration_minutes": payload.get("duration_minutes").and_then(|v| v.as_u64()).unwrap_or(30).max(1),
                "total_volume_kg": payload.get("total_volume_kg").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                "notes": payload.get("notes").and_then(|v| v.as_str()).unwrap_or(""),
                "exercises": [],
                "date": date
            }]);
        }
        "cardio" => {
            body["cardio_logs"] = json!([{
                "activity": payload.get("activity_type").or_else(|| payload.get("activity")).and_then(|v| v.as_str()).unwrap_or("running"),
                "distance_km": payload.get("distance_km").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0),
                "duration_minutes": payload.get("duration_minutes").and_then(|v| v.as_f64()).unwrap_or(20.0).max(1.0),
                "calories_burned": payload.get("calories_burned").and_then(|v| v.as_f64()),
                "date": date
            }]);
        }
        "body_metric" => {
            body["body_metric_logs"] = json!([{
                "weight_kg": payload.get("weight_kg").and_then(|v| v.as_f64()).unwrap_or(0.0),
                "date": date
            }]);
        }
        "habit" => {
            let sleep_minutes = payload
                .get("sleep_minutes")
                .and_then(|v| v.as_u64())
                .filter(|&n| n > 0)
                .or_else(|| {
                    payload
                        .get("sleep_hours")
                        .and_then(|v| v.as_f64())
                        .filter(|&h| h > 0.0)
                        .map(|h| (h * 60.0).round() as u64)
                });
            body["daily_habit_logs"] = json!([{
                "water_ml": payload.get("water_ml").and_then(|v| v.as_f64()).filter(|&v| v > 0.0),
                "sleep_minutes": sleep_minutes,
                "sleep_quality": payload.get("sleep_quality").and_then(|v| v.as_u64()),
                "steps": payload.get("steps").and_then(|v| v.as_u64()).filter(|&n| n > 0),
                "date": date
            }]);
        }
        _ => {}
    }

    body
}

fn build_dm_bridge_tx_body(
    draft: &PendingDraftRow,
    payload: &Value,
    account_id: &str,
    category_id: &str,
) -> Value {
    let to_account_id = payload
        .get("to_account_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    json!({
        "client_tx_id": draft.id,
        "account_id": account_id,
        "to_account_id": to_account_id,
        "category_id": category_id,
        "type": payload.get("type").and_then(|v| v.as_str()).unwrap_or("expense"),
        "amount": payload.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        "date": payload.get("date").and_then(|v| v.as_str()).unwrap_or(&today_date_str()),
        "note": payload.get("note").and_then(|v| v.as_str()).unwrap_or("")
    })
}

pub async fn confirm_draft_with_master(
    client: &Client,
    db: &HallDb,
    draft_id: &str,
    req: ConfirmDraftRequest,
    device_session: Option<&BridgeDeviceSessionRow>,
    legacy_profile: Option<&BridgeProfileRow>,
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
                    needs_app_login: None,
                    login_app: None,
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
                    needs_app_login: None,
                    login_app: None,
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
                needs_app_login: None,
                login_app: None,
            },
        );
    }

    let Some(master_tok) = get_decrypted_master_token(db, &draft.target_app) else {
        return confirm_draft_to_app(client, db, draft_id, req, legacy_profile).await;
    };

    let mut payload: Value = serde_json::from_str(&draft.payload_json).unwrap_or_else(|_| json!({}));
    if let (Some(edits), Some(dst_obj)) = (
        req.edits.as_ref().and_then(|e| e.as_object()),
        payload.as_object_mut(),
    ) {
        for (k, v) in edits {
            dst_obj.insert(k.clone(), v.clone());
        }
    }

    let idem_key = format!("hall-draft-{}", draft.id);

    match draft.target_app.as_str() {
        "bugar" => {
            let Some(dev) = device_session.filter(|d| !d.bugar_account_id.trim().is_empty()) else {
                return (
                    401,
                    ConfirmDraftResponse {
                        ok: false,
                        status: "NEEDS_APP_LOGIN".to_string(),
                        message: "Belum login ke akun Bugar. Catatan belum tersimpan ke database."
                            .to_string(),
                        needs_auth: None,
                        needs_app_login: Some(true),
                        login_app: Some("bugar".to_string()),
                    },
                );
            };
            let base_url = resolve_bridge_url(db, "bugar", "http://127.0.0.1:8080");
            let date = payload
                .get("date")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(today_date_str);
            let body = build_bugar_bridge_log_body(&draft, &payload, &date);
            match client
                .post(format!("{base_url}/api/bridge/v1/logs"))
                .header("X-Bridge-Token", master_tok.trim())
                .header("X-Bridge-Account-Id", dev.bugar_account_id.trim())
                .header("Idempotency-Key", &idem_key)
                .timeout(Duration::from_secs(6))
                .json(&body)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    let v = r.json::<Value>().await.unwrap_or_default();
                    let replay = v
                        .get("idempotent_replay")
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false);
                    let label = if !dev.bugar_display_name.trim().is_empty() {
                        dev.bugar_display_name.trim()
                    } else {
                        dev.bugar_username.trim()
                    };
                    let _ = db.update_draft_account_label(&draft.id, label);
                    let _ = db.update_draft_status(
                        &draft.id,
                        "CONFIRMED",
                        "",
                        Some(&payload.to_string()),
                    );
                    let msg = if replay {
                        format!("Sudah tersimpan sebelumnya di Bugar ({label}, idempotent).")
                    } else {
                        format!("Berhasil disimpan ke Bugar ({label}).")
                    };
                    (
                        200,
                        ConfirmDraftResponse {
                            ok: true,
                            status: "CONFIRMED".to_string(),
                            message: msg,
                            needs_auth: None,
                            needs_app_login: None,
                            login_app: None,
                        },
                    )
                }
                Ok(r) => {
                    let code = r.status().as_u16();
                    let raw_body = r.text().await.unwrap_or_default();
                    let detail =
                        summarize_json_error(&raw_body, "Bridge Bugar menolak permintaan.");
                    let msg = format!("Bugar Bridge HTTP {code}: {detail}");
                    let _ = db.update_draft_status(
                        &draft.id,
                        "PENDING",
                        &msg,
                        Some(&payload.to_string()),
                    );
                    (
                        code,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                            needs_app_login: None,
                            login_app: None,
                        },
                    )
                }
                Err(_) => {
                    let msg = format!("Gagal mengirim catatan ke Bugar Bridge ({base_url}).");
                    let _ = db.update_draft_status(
                        &draft.id,
                        "PENDING",
                        &msg,
                        Some(&payload.to_string()),
                    );
                    (
                        502,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                            needs_app_login: None,
                            login_app: None,
                        },
                    )
                }
            }
        }
        "dompetmungil" => {
            let Some(dev) = device_session.filter(|d| !d.dm_account_id.trim().is_empty()) else {
                return (
                    401,
                    ConfirmDraftResponse {
                        ok: false,
                        status: "NEEDS_APP_LOGIN".to_string(),
                        message:
                            "Belum login ke akun DompetMungil. Catatan belum tersimpan ke database."
                                .to_string(),
                        needs_auth: None,
                        needs_app_login: Some(true),
                        login_app: Some("dompetmungil".to_string()),
                    },
                );
            };
            let base_url = resolve_bridge_url(db, "dompetmungil", "http://127.0.0.1:1100");
            let mut account_id = req.account_id.unwrap_or_default().trim().to_string();
            if account_id.is_empty() {
                account_id = payload
                    .get("account_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            if account_id.is_empty() {
                account_id = dev.dm_default_wallet_id.trim().to_string();
            }
            let mut category_id = req.category_id.unwrap_or_default().trim().to_string();
            if category_id.is_empty() {
                category_id = payload
                    .get("category_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            let tx_body = build_dm_bridge_tx_body(&draft, &payload, &account_id, &category_id);
            match client
                .post(format!("{base_url}/api/bridge/v1/transactions"))
                .header("X-Bridge-Token", master_tok.trim())
                .header("X-Bridge-Account-Id", dev.dm_account_id.trim())
                .header("Idempotency-Key", &idem_key)
                .timeout(Duration::from_secs(6))
                .json(&tx_body)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    let v = r.json::<Value>().await.unwrap_or_default();
                    let replay = v
                        .get("idempotent_replay")
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false);
                    let user_label = if !dev.dm_display_name.trim().is_empty() {
                        dev.dm_display_name.trim()
                    } else {
                        dev.dm_username.trim()
                    };
                    let full_label = if !dev.dm_default_wallet_name.trim().is_empty()
                        && account_id == dev.dm_default_wallet_id.trim()
                    {
                        format!("{user_label} / {}", dev.dm_default_wallet_name.trim())
                    } else {
                        user_label.to_string()
                    };
                    let _ = db.update_draft_account_label(&draft.id, &full_label);
                    let _ = db.update_draft_status(
                        &draft.id,
                        "CONFIRMED",
                        "",
                        Some(&payload.to_string()),
                    );
                    let msg = if replay {
                        format!(
                            "Transaksi sudah tersimpan sebelumnya di DompetMungil ({full_label}, idempotent)."
                        )
                    } else {
                        format!("Transaksi berhasil disimpan ke DompetMungil ({full_label}).")
                    };
                    (
                        200,
                        ConfirmDraftResponse {
                            ok: true,
                            status: "CONFIRMED".to_string(),
                            message: msg,
                            needs_auth: None,
                            needs_app_login: None,
                            login_app: None,
                        },
                    )
                }
                Ok(r) => {
                    let code = r.status().as_u16();
                    let raw_body = r.text().await.unwrap_or_default();
                    let detail =
                        summarize_json_error(&raw_body, "Bridge DompetMungil menolak transaksi.");
                    let msg = format!("DompetMungil Bridge HTTP {code}: {detail}");
                    let _ = db.update_draft_status(
                        &draft.id,
                        "PENDING",
                        &msg,
                        Some(&payload.to_string()),
                    );
                    (
                        code,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                            needs_app_login: None,
                            login_app: None,
                        },
                    )
                }
                Err(_) => {
                    let msg =
                        format!("Gagal mengirim transaksi ke DompetMungil Bridge ({base_url}).");
                    let _ = db.update_draft_status(
                        &draft.id,
                        "PENDING",
                        &msg,
                        Some(&payload.to_string()),
                    );
                    (
                        502,
                        ConfirmDraftResponse {
                            ok: false,
                            status: "PENDING".to_string(),
                            message: msg,
                            needs_auth: None,
                            needs_app_login: None,
                            login_app: None,
                        },
                    )
                }
            }
        }
        _ => (
            400,
            ConfirmDraftResponse {
                ok: false,
                status: "PENDING".to_string(),
                message: "Target aplikasi Bridge tidak didukung.".to_string(),
                needs_auth: None,
                needs_app_login: None,
                login_app: None,
            },
        ),
    }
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

        // Food + water without explicit ml defaults to 250 ml
        let food_drafts = parse_and_store_local_drafts_for_profile(
            &db,
            "Tadi sarapan mie chili oil sama minum air putih",
            "faisal",
            "",
            "Akun Faisal",
            "",
            "",
            "",
        );
        assert!(food_drafts.iter().any(|d| d.draft_type == "food" && d.payload["meal_type"] == "breakfast"));
        assert!(food_drafts.iter().any(|d| d.draft_type == "habit" && d.payload["water_ml"].as_f64() == Some(250.0)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_extract_ai_drafts_confirm_intent_and_anti_hallucination() {
        let raw = "Siap, ini rincian estimasinya.\n<bh_drafts>[{\"target_app\":\"bugar\",\"draft_type\":\"food\",\"meal_type\":\"breakfast\",\"food_name\":\"Mie Chili Oil\",\"calories\":450,\"protein_g\":11,\"carbs_g\":62,\"fat_g\":17}]</bh_drafts>";
        let (clean, items) = extract_ai_drafts_block(raw);
        assert!(!clean.contains("bh_drafts"));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["food_name"], "Mie Chili Oil");

        assert_eq!(detect_chat_save_confirmation("okey masukkan ya ke bugar yah"), Some(Some("bugar")));
        assert_eq!(detect_chat_save_confirmation("ya simpan"), Some(None));
        assert_eq!(detect_chat_save_confirmation("jangan disimpan dulu"), None);
        assert_eq!(detect_chat_save_confirmation("beli sarapan bubur 18rb"), None);

        let corrected = enforce_anti_hallucination_reply("Siap, sudah saya masukkan ke catatan Bugar. Catatan sudah tersimpan.", 1, false);
        assert!(corrected.contains("belum disimpan otomatis"));
        let kept = enforce_anti_hallucination_reply("Siap, sudah tersimpan.", 0, true);
        assert_eq!(kept, "Siap, sudah tersimpan.");
    }
}
