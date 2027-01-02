use base64::{
    engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64_URL},
    Engine as _,
};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Nonce,
};
use chrono::Local;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_ROUTER_URL: &str = "http://127.0.0.1:20130/v1";

pub fn now_unix_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn today_date_str() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn current_month_str() -> String {
    Local::now().format("%Y-%m").to_string()
}

pub fn resolve_db_path(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(p) = explicit {
        return p;
    }
    if let Ok(env_path) = std::env::var("BUMIAYU_DB_PATH") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    PathBuf::from("hall.db")
}

fn key_path_for(db_path: &Path) -> PathBuf {
    let mut name = db_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("hall")
        .to_string();
    name.push_str(".key");
    db_path.with_file_name(name)
}

#[cfg(unix)]
fn set_file_mode_0600(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o600);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_file_mode_0600(_path: &Path) {}

fn load_or_create_key(key_path: &Path) -> Result<[u8; 32], String> {
    if let Some(parent) = key_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder key: {e}"))?;
        }
    }
    if key_path.exists() {
        let raw = fs::read_to_string(key_path)
            .map_err(|e| format!("Gagal membaca kunci enkripsi: {e}"))?;
        let decoded = B64
            .decode(raw.trim())
            .map_err(|e| format!("Format kunci enkripsi tidak valid: {e}"))?;
        if decoded.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&decoded);
            set_file_mode_0600(key_path);
            return Ok(key);
        }
        return Err("Panjang kunci enkripsi hall.key tidak valid (harus 32 byte).".to_string());
    }
    let mut key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    let encoded = B64.encode(key);
    fs::write(key_path, encoded).map_err(|e| format!("Gagal menyimpan kunci enkripsi: {e}"))?;
    set_file_mode_0600(key_path);
    Ok(key)
}

pub fn validate_free_model_entry(
    tier: &str,
    model_id: &str,
    provider_name: &str,
) -> Result<(), String> {
    let norm_tier = tier.trim().to_ascii_lowercase();
    if norm_tier != "free" {
        return Err(format!(
            "Hard Free-Only Lock: tier '{tier}' ditolak. Hanya model dengan tier 'free' yang diizinkan (Rp0)."
        ));
    }
    let hay = format!(
        "{} {}",
        model_id.trim().to_ascii_lowercase(),
        provider_name.trim().to_ascii_lowercase()
    );
    let forbidden_markers = [":paid", "tier:paid", "billing_required", "paid-only"];
    for marker in forbidden_markers {
        if hay.contains(marker) {
            return Err(format!(
                "Hard Free-Only Lock: penanda berbayar '{marker}' terdeteksi pada model atau provider."
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettingsRow {
    pub router_base_url: String,
    pub router_api_key_enc: String,
    pub hybrid_direct_fallback: bool,
    pub auto_switch_threshold_pct: i64,
    pub per_user_rpm_limit: i64,
    pub zero_id_enabled: bool,
    pub medical_web_search_enabled: bool,
    pub server_access_mode: String,
    pub publish_domain: String,
    pub chat_ai_enabled: bool,
    pub ai_engine_kind: String,
    pub ai_bind_mode: String,
    pub ai_bind_host: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettingsView {
    pub router_base_url: String,
    pub router_api_key_set: bool,
    pub hybrid_direct_fallback: bool,
    pub auto_switch_threshold_pct: i64,
    pub per_user_rpm_limit: i64,
    pub zero_id_enabled: bool,
    pub medical_web_search_enabled: bool,
    pub server_access_mode: String,
    pub publish_domain: String,
    pub chat_ai_enabled: bool,
    pub ai_engine_kind: String,
    pub ai_bind_mode: String,
    pub ai_bind_host: String,
    pub updated_at: i64,
}

impl From<&AiSettingsRow> for AiSettingsView {
    fn from(r: &AiSettingsRow) -> Self {
        Self {
            router_base_url: r.router_base_url.clone(),
            router_api_key_set: !r.router_api_key_enc.trim().is_empty(),
            hybrid_direct_fallback: r.hybrid_direct_fallback,
            auto_switch_threshold_pct: r.auto_switch_threshold_pct,
            per_user_rpm_limit: r.per_user_rpm_limit,
            zero_id_enabled: r.zero_id_enabled,
            medical_web_search_enabled: r.medical_web_search_enabled,
            server_access_mode: r.server_access_mode.clone(),
            publish_domain: r.publish_domain.clone(),
            chat_ai_enabled: r.chat_ai_enabled,
            ai_engine_kind: r.ai_engine_kind.clone(),
            ai_bind_mode: r.ai_bind_mode.clone(),
            ai_bind_host: r.ai_bind_host.clone(),
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiModelRow {
    pub id: String,
    pub priority: i64,
    pub display_name: String,
    pub provider_name: String,
    pub route_mode: String,
    pub base_url: String,
    pub model_id: String,
    pub api_key_enc: String,
    pub tier: String,
    pub daily_token_cap: i64,
    pub monthly_token_cap: i64,
    pub enabled: bool,
    pub cooldown_until: i64,
    pub last_error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiModelView {
    pub id: String,
    pub priority: i64,
    pub display_name: String,
    pub provider_name: String,
    pub route_mode: String,
    pub base_url: String,
    pub model_id: String,
    pub api_key_set: bool,
    pub tier: String,
    pub daily_token_cap: i64,
    pub monthly_token_cap: i64,
    pub enabled: bool,
    pub cooldown_until: i64,
    pub cooldown_active: bool,
    pub last_error: String,
    pub daily_used_tokens: i64,
    pub monthly_used_tokens: i64,
    pub daily_pct: f64,
    pub monthly_pct: f64,
    pub guard_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelUsageTotals {
    pub daily_prompt: i64,
    pub daily_completion: i64,
    pub daily_total: i64,
    pub daily_requests: i64,
    pub monthly_prompt: i64,
    pub monthly_completion: i64,
    pub monthly_total: i64,
    pub monthly_requests: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsagePerModel {
    pub model_id: String,
    pub provider_name: String,
    pub daily_prompt: i64,
    pub daily_completion: i64,
    pub daily_total: i64,
    pub daily_requests: i64,
    pub monthly_prompt: i64,
    pub monthly_completion: i64,
    pub monthly_total: i64,
    pub monthly_requests: i64,
    pub blocked_events_today: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsageSummary {
    pub usage_date: String,
    pub usage_month: String,
    pub today_prompt_tokens: i64,
    pub today_completion_tokens: i64,
    pub today_total_tokens: i64,
    pub today_requests: i64,
    pub month_prompt_tokens: i64,
    pub month_completion_tokens: i64,
    pub month_total_tokens: i64,
    pub month_requests: i64,
    pub blocked_events_today: i64,
    pub per_model: Vec<TokenUsagePerModel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeAppRow {
    pub slug: String,
    pub display_name: String,
    pub app_type: String,
    pub local_url: String,
    pub enabled: bool,
    pub aliases: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeProfileRow {
    pub id: String,
    pub display_name: String,
    pub pin_hash: String,
    pub bugar_token_enc: String,
    pub bugar_account_label: String,
    pub bugar_scopes: Vec<String>,
    pub dm_token_enc: String,
    pub dm_account_label: String,
    pub dm_default_account_id: String,
    pub dm_default_account_name: String,
    pub dm_scopes: Vec<String>,
    pub is_default: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeProfileAdminView {
    pub id: String,
    pub display_name: String,
    pub has_pin: bool,
    pub bugar_token_set: bool,
    pub bugar_account_label: String,
    pub bugar_scopes: Vec<String>,
    pub dm_token_set: bool,
    pub dm_account_label: String,
    pub dm_default_account_id: String,
    pub dm_default_account_name: String,
    pub dm_scopes: Vec<String>,
    pub is_default: bool,
    pub updated_at: i64,
}

impl From<&BridgeProfileRow> for BridgeProfileAdminView {
    fn from(r: &BridgeProfileRow) -> Self {
        Self {
            id: r.id.clone(),
            display_name: r.display_name.clone(),
            has_pin: !r.pin_hash.trim().is_empty(),
            bugar_token_set: !r.bugar_token_enc.trim().is_empty(),
            bugar_account_label: r.bugar_account_label.clone(),
            bugar_scopes: r.bugar_scopes.clone(),
            dm_token_set: !r.dm_token_enc.trim().is_empty(),
            dm_account_label: r.dm_account_label.clone(),
            dm_default_account_id: r.dm_default_account_id.clone(),
            dm_default_account_name: r.dm_default_account_name.clone(),
            dm_scopes: r.dm_scopes.clone(),
            is_default: r.is_default,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeProfilePublicView {
    pub id: String,
    pub display_name: String,
    pub has_pin: bool,
    pub bugar_connected: bool,
    pub bugar_account_label: String,
    pub dm_connected: bool,
    pub dm_account_label: String,
    pub dm_default_account_name: String,
    pub is_default: bool,
}

impl From<&BridgeProfileRow> for BridgeProfilePublicView {
    fn from(r: &BridgeProfileRow) -> Self {
        Self {
            id: r.id.clone(),
            display_name: r.display_name.clone(),
            has_pin: !r.pin_hash.trim().is_empty(),
            bugar_connected: !r.bugar_token_enc.trim().is_empty(),
            bugar_account_label: r.bugar_account_label.clone(),
            dm_connected: !r.dm_token_enc.trim().is_empty(),
            dm_account_label: r.dm_account_label.clone(),
            dm_default_account_name: r.dm_default_account_name.clone(),
            is_default: r.is_default,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertBridgeProfileInput {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub pin: Option<String>,
    #[serde(default)]
    pub clear_pin: Option<bool>,
    #[serde(default)]
    pub bugar_token: Option<String>,
    #[serde(default)]
    pub clear_bugar_token: Option<bool>,
    #[serde(default)]
    pub bugar_account_label: Option<String>,
    #[serde(default)]
    pub dm_token: Option<String>,
    #[serde(default)]
    pub clear_dm_token: Option<bool>,
    #[serde(default)]
    pub dm_account_label: Option<String>,
    #[serde(default)]
    pub dm_default_account_id: Option<String>,
    #[serde(default)]
    pub dm_default_account_name: Option<String>,
    #[serde(default)]
    pub is_default: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingDraftRow {
    pub id: String,
    pub target_app: String,
    pub draft_type: String,
    pub title: String,
    pub summary: String,
    pub payload_json: String,
    pub status: String,
    pub error_message: String,
    pub profile_id: String,
    pub account_label: String,
    #[serde(default)]
    pub device_session_id: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct BridgeMasterConfigRow {
    pub app_slug: String,
    pub token_enc: String,
    pub last_verified_at: i64,
    pub last_error: String,
    pub users_count: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeMasterStatusView {
    pub app_slug: String,
    pub token_set: bool,
    pub last_verified_at: i64,
    pub last_error: String,
    pub users_count: i64,
    pub updated_at: i64,
}

impl From<&BridgeMasterConfigRow> for BridgeMasterStatusView {
    fn from(r: &BridgeMasterConfigRow) -> Self {
        Self {
            app_slug: r.app_slug.clone(),
            token_set: !r.token_enc.trim().is_empty(),
            last_verified_at: r.last_verified_at,
            last_error: r.last_error.clone(),
            users_count: r.users_count,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BridgeDeviceSessionRow {
    pub id: String,
    pub token_hash: String,
    pub device_label: String,
    pub bugar_account_id: String,
    pub bugar_username: String,
    pub bugar_display_name: String,
    pub dm_account_id: String,
    pub dm_username: String,
    pub dm_display_name: String,
    pub dm_role: String,
    pub dm_default_wallet_id: String,
    pub dm_default_wallet_name: String,
    pub created_at: i64,
    pub last_used_at: i64,
    pub expires_at: i64,
    pub revoked_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeDeviceSessionView {
    pub id: String,
    pub device_label: String,
    pub bugar_account_id: String,
    pub bugar_username: String,
    pub bugar_display_name: String,
    pub dm_account_id: String,
    pub dm_username: String,
    pub dm_display_name: String,
    pub dm_role: String,
    pub dm_default_wallet_id: String,
    pub dm_default_wallet_name: String,
    pub created_at: i64,
    pub last_used_at: i64,
    pub expires_at: i64,
}

impl From<&BridgeDeviceSessionRow> for BridgeDeviceSessionView {
    fn from(r: &BridgeDeviceSessionRow) -> Self {
        Self {
            id: r.id.clone(),
            device_label: r.device_label.clone(),
            bugar_account_id: r.bugar_account_id.clone(),
            bugar_username: r.bugar_username.clone(),
            bugar_display_name: r.bugar_display_name.clone(),
            dm_account_id: r.dm_account_id.clone(),
            dm_username: r.dm_username.clone(),
            dm_display_name: r.dm_display_name.clone(),
            dm_role: r.dm_role.clone(),
            dm_default_wallet_id: r.dm_default_wallet_id.clone(),
            dm_default_wallet_name: r.dm_default_wallet_name.clone(),
            created_at: r.created_at,
            last_used_at: r.last_used_at,
            expires_at: r.expires_at,
        }
    }
}

pub fn hash_device_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.trim().as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff = a.len() ^ b.len();
    for i in 0..max_len {
        let ab = *a.get(i).unwrap_or(&0);
        let bb = *b.get(i).unwrap_or(&0);
        diff |= (ab ^ bb) as usize;
    }
    diff == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MedicalKbRow {
    pub id: i64,
    pub title: String,
    pub keywords: String,
    pub content: String,
    pub source_domain: String,
    pub is_red_flag: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MedicalWhitelistRow {
    pub domain: String,
    pub label: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertModelInput {
    pub id: String,
    pub priority: Option<i64>,
    pub display_name: String,
    pub provider_name: String,
    pub route_mode: String,
    pub base_url: Option<String>,
    pub model_id: String,
    pub api_key: Option<String>,
    pub clear_api_key: Option<bool>,
    pub tier: String,
    pub daily_token_cap: i64,
    pub monthly_token_cap: i64,
    pub enabled: bool,
}

#[derive(Clone)]
pub struct HallDb {
    pub path: PathBuf,
    key: [u8; 32],
    conn: Arc<Mutex<Connection>>,
}

impl HallDb {
    pub fn open(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Gagal membuat direktori DB: {e}"))?;
            }
        }
        let kpath = key_path_for(&path);
        let key = load_or_create_key(&kpath)?;
        let conn = Connection::open(&path)
            .map_err(|e| format!("Gagal membuka SQLite {}: {e}", path.display()))?;
        set_file_mode_0600(&path);

        let db = Self {
            path,
            key,
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        db.seed_defaults()?;
        Ok(db)
    }

    pub fn encrypt_secret(&self, plain: &str) -> Result<String, String> {
        let trimmed = plain.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let cipher = ChaCha20Poly1305::new((&self.key).into());
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ct = cipher
            .encrypt(nonce, trimmed.as_bytes())
            .map_err(|_| "Gagal mengenkripsi kredensial lokal.".to_string())?;
        let mut combined = Vec::with_capacity(12 + ct.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&ct);
        Ok(B64.encode(combined))
    }

    pub fn decrypt_secret(&self, encoded: &str) -> Result<String, String> {
        let trimmed = encoded.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let raw = B64
            .decode(trimmed)
            .map_err(|_| "Format sandi terenkripsi tidak valid.".to_string())?;
        if raw.len() < 13 {
            return Err("Data sandi terenkripsi rusak.".to_string());
        }
        let cipher = ChaCha20Poly1305::new((&self.key).into());
        let nonce = Nonce::from_slice(&raw[..12]);
        let pt = cipher
            .decrypt(nonce, &raw[12..])
            .map_err(|_| "Gagal mendekripsi kredensial lokal (periksa hall.key).".to_string())?;
        String::from_utf8(pt).map_err(|_| "Isi kredensial bukan UTF-8 valid.".to_string())
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA busy_timeout = 5000;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS ai_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                router_base_url TEXT NOT NULL DEFAULT 'http://127.0.0.1:20130/v1',
                router_api_key_enc TEXT NOT NULL DEFAULT '',
                hybrid_direct_fallback INTEGER NOT NULL DEFAULT 1,
                auto_switch_threshold_pct INTEGER NOT NULL DEFAULT 90,
                per_user_rpm_limit INTEGER NOT NULL DEFAULT 20,
                zero_id_enabled INTEGER NOT NULL DEFAULT 1,
                medical_web_search_enabled INTEGER NOT NULL DEFAULT 1,
                server_access_mode TEXT NOT NULL DEFAULT 'private',
                publish_domain TEXT NOT NULL DEFAULT '',
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS ai_models (
                id TEXT PRIMARY KEY,
                priority INTEGER NOT NULL,
                display_name TEXT NOT NULL,
                provider_name TEXT NOT NULL,
                route_mode TEXT NOT NULL CHECK (route_mode IN ('9router_go', 'direct_openai')),
                base_url TEXT NOT NULL DEFAULT '',
                model_id TEXT NOT NULL,
                api_key_enc TEXT NOT NULL DEFAULT '',
                tier TEXT NOT NULL CHECK (tier = 'free'),
                daily_token_cap INTEGER NOT NULL DEFAULT 100000,
                monthly_token_cap INTEGER NOT NULL DEFAULT 2000000,
                enabled INTEGER NOT NULL DEFAULT 1,
                cooldown_until INTEGER NOT NULL DEFAULT 0,
                last_error TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS ai_token_usage (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                model_id TEXT NOT NULL,
                provider_name TEXT NOT NULL,
                usage_date TEXT NOT NULL,
                usage_month TEXT NOT NULL,
                prompt_tokens INTEGER NOT NULL DEFAULT 0,
                completion_tokens INTEGER NOT NULL DEFAULT 0,
                total_tokens INTEGER NOT NULL DEFAULT 0,
                request_count INTEGER NOT NULL DEFAULT 1,
                blocked_reason TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_token_usage_model_date
                ON ai_token_usage(model_id, usage_date);
            CREATE INDEX IF NOT EXISTS idx_token_usage_model_month
                ON ai_token_usage(model_id, usage_month);

            CREATE TABLE IF NOT EXISTS bridge_apps (
                slug TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                app_type TEXT NOT NULL,
                local_url TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                aliases TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS pending_drafts (
                id TEXT PRIMARY KEY,
                target_app TEXT NOT NULL CHECK (target_app IN ('bugar', 'dompetmungil')),
                draft_type TEXT NOT NULL,
                title TEXT NOT NULL,
                summary TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                status TEXT NOT NULL CHECK (status IN ('PENDING', 'CONFIRMED', 'CANCELLED')),
                error_message TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS medical_kb (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                keywords TEXT NOT NULL,
                content TEXT NOT NULL,
                source_domain TEXT NOT NULL,
                is_red_flag INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS medical_kb_fts USING fts5(
                title,
                keywords,
                content,
                source_domain,
                content='medical_kb',
                content_rowid='id'
            );

            CREATE TRIGGER IF NOT EXISTS medical_kb_ai AFTER INSERT ON medical_kb BEGIN
                INSERT INTO medical_kb_fts(rowid, title, keywords, content, source_domain)
                VALUES (new.id, new.title, new.keywords, new.content, new.source_domain);
            END;

            CREATE TRIGGER IF NOT EXISTS medical_kb_ad AFTER DELETE ON medical_kb BEGIN
                INSERT INTO medical_kb_fts(medical_kb_fts, rowid, title, keywords, content, source_domain)
                VALUES ('delete', old.id, old.title, old.keywords, old.content, old.source_domain);
            END;

            CREATE TRIGGER IF NOT EXISTS medical_kb_au AFTER UPDATE ON medical_kb BEGIN
                INSERT INTO medical_kb_fts(medical_kb_fts, rowid, title, keywords, content, source_domain)
                VALUES ('delete', old.id, old.title, old.keywords, old.content, old.source_domain);
                INSERT INTO medical_kb_fts(rowid, title, keywords, content, source_domain)
                VALUES (new.id, new.title, new.keywords, new.content, new.source_domain);
            END;

            CREATE TABLE IF NOT EXISTS medical_whitelist (
                domain TEXT PRIMARY KEY,
                label TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS bridge_profiles (
                id TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                pin_hash TEXT NOT NULL DEFAULT '',
                bugar_token_enc TEXT NOT NULL DEFAULT '',
                bugar_account_label TEXT NOT NULL DEFAULT '',
                bugar_scopes TEXT NOT NULL DEFAULT '[]',
                dm_token_enc TEXT NOT NULL DEFAULT '',
                dm_account_label TEXT NOT NULL DEFAULT '',
                dm_default_account_id TEXT NOT NULL DEFAULT '',
                dm_default_account_name TEXT NOT NULL DEFAULT '',
                dm_scopes TEXT NOT NULL DEFAULT '[]',
                is_default INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS bridge_profile_sessions (
                session_token TEXT PRIMARY KEY,
                profile_id TEXT NOT NULL,
                expires_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS bridge_master_config (
                app_slug TEXT PRIMARY KEY CHECK (app_slug IN ('bugar', 'dompetmungil')),
                token_enc TEXT NOT NULL DEFAULT '',
                last_verified_at INTEGER NOT NULL DEFAULT 0,
                last_error TEXT NOT NULL DEFAULT '',
                users_count INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS bridge_device_sessions (
                id TEXT PRIMARY KEY,
                token_hash TEXT NOT NULL UNIQUE,
                device_label TEXT NOT NULL DEFAULT '',
                bugar_account_id TEXT NOT NULL DEFAULT '',
                bugar_username TEXT NOT NULL DEFAULT '',
                bugar_display_name TEXT NOT NULL DEFAULT '',
                dm_account_id TEXT NOT NULL DEFAULT '',
                dm_username TEXT NOT NULL DEFAULT '',
                dm_display_name TEXT NOT NULL DEFAULT '',
                dm_role TEXT NOT NULL DEFAULT '',
                dm_default_wallet_id TEXT NOT NULL DEFAULT '',
                dm_default_wallet_name TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL,
                last_used_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL,
                revoked_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_device_sessions_active
                ON bridge_device_sessions (revoked_at, expires_at);
            "#,
        )
        .map_err(|e| format!("Gagal inisialisasi skema hall.db: {e}"))?;

        let migrations = [
            "ALTER TABLE ai_settings ADD COLUMN chat_ai_enabled INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE ai_settings ADD COLUMN ai_engine_kind TEXT NOT NULL DEFAULT '9router_go'",
            "ALTER TABLE ai_settings ADD COLUMN ai_bind_mode TEXT NOT NULL DEFAULT 'local'",
            "ALTER TABLE ai_settings ADD COLUMN ai_bind_host TEXT NOT NULL DEFAULT '127.0.0.1'",
            "ALTER TABLE pending_drafts ADD COLUMN profile_id TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE pending_drafts ADD COLUMN account_label TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE pending_drafts ADD COLUMN device_session_id TEXT NOT NULL DEFAULT ''",
        ];
        for sql in migrations {
            let _ = conn.execute(sql, []);
        }
        Ok(())
    }

    fn seed_defaults(&self) -> Result<(), String> {
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;

        conn.execute(
            "INSERT OR IGNORE INTO ai_settings (id, router_base_url, updated_at) VALUES (1, ?1, ?2)",
            params![DEFAULT_ROUTER_URL, now],
        )
        .map_err(|e| format!("Gagal seed ai_settings: {e}"))?;

        for slug in ["bugar", "dompetmungil"] {
            conn.execute(
                "INSERT OR IGNORE INTO bridge_master_config (app_slug, token_enc, last_verified_at, last_error, users_count, updated_at)
                 VALUES (?1, '', 0, '', 0, ?2)",
                params![slug, now],
            )
            .map_err(|e| format!("Gagal seed bridge_master_config ({slug}): {e}"))?;
        }

        let model_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM ai_models", [], |r| r.get(0))
            .unwrap_or(0);
        if model_count == 0 {
            let defaults = [
                (
                    "9router-free-primary",
                    1i64,
                    "Router Lokal Gratis #1",
                    "9router-go",
                    "9router_go",
                    "",
                    "free/auto",
                    100_000i64,
                    2_000_000i64,
                    1i64,
                ),
                (
                    "groq-llama-free",
                    2i64,
                    "Cadangan Cepat Gratis (Groq)",
                    "groq-free",
                    "direct_openai",
                    "https://api.groq.com/openai/v1",
                    "llama-3.1-8b-instant",
                    80_000i64,
                    1_500_000i64,
                    0i64,
                ),
                (
                    "openrouter-free",
                    3i64,
                    "Cadangan Gratis (OpenRouter)",
                    "openrouter-free",
                    "direct_openai",
                    "https://openrouter.ai/api/v1",
                    "meta-llama/llama-3.2-3b-instruct:free",
                    50_000i64,
                    1_000_000i64,
                    0i64,
                ),
            ];
            for d in defaults {
                conn.execute(
                    "INSERT OR IGNORE INTO ai_models (id, priority, display_name, provider_name, route_mode, base_url, model_id, api_key_enc, tier, daily_token_cap, monthly_token_cap, enabled, cooldown_until, last_error)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', 'free', ?8, ?9, ?10, 0, '')",
                    params![d.0, d.1, d.2, d.3, d.4, d.5, d.6, d.7, d.8, d.9],
                )
                .map_err(|e| format!("Gagal seed ai_models: {e}"))?;
            }
        }

        let bridge_defaults = [
            (
                "senandung",
                "Senandung",
                "senandung",
                "http://127.0.0.1:8989",
                "senandung,musik,lagu,audio",
            ),
            (
                "bugar",
                "Bugar",
                "bugar",
                "http://127.0.0.1:8080",
                "bugar,olahraga,fitness,nutrisi,kesehatan",
            ),
            (
                "dompetmungil",
                "DompetMungil",
                "dompetmungil",
                "http://127.0.0.1:1100",
                "dompetmungil,dompet mungil,dompet,keuangan,uang",
            ),
        ];
        for b in bridge_defaults {
            conn.execute(
                "INSERT OR IGNORE INTO bridge_apps (slug, display_name, app_type, local_url, enabled, aliases)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                params![b.0, b.1, b.2, b.3, b.4],
            )
            .map_err(|e| format!("Gagal seed bridge_apps: {e}"))?;
        }

        let whitelist_defaults = [
            ("kemkes.go.id", "Kementerian Kesehatan RI"),
            ("who.int", "World Health Organization"),
            ("cdc.gov", "Centers for Disease Control and Prevention"),
            ("nhs.uk", "National Health Service UK"),
            ("mayoclinic.org", "Mayo Clinic"),
            ("medlineplus.gov", "MedlinePlus (NIH)"),
        ];
        for (domain, label) in whitelist_defaults {
            conn.execute(
                "INSERT OR IGNORE INTO medical_whitelist (domain, label, enabled) VALUES (?1, ?2, 1)",
                params![domain, label],
            )
            .map_err(|e| format!("Gagal seed medical_whitelist: {e}"))?;
        }

        let kb_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM medical_kb", [], |r| r.get(0))
            .unwrap_or(0);
        if kb_count == 0 {
            let entries = [
                (
                    "Demam Ringan pada Dewasa",
                    "demam panas suhu tubuh menggigil parasetamol",
                    "Demam adalah respons alami tubuh melawan infeksi. Perbanyak minum air putih, istirahat cukup, gunakan pakaian tipis, dan kompres hangat. Periksa ke dokter jika suhu di atas 39 C, berlangsung lebih dari 3 hari, atau disertai sesak dan kaku leher.",
                    "kemkes.go.id",
                    0i64,
                ),
                (
                    "Pencegahan Dehidrasi dan Kebutuhan Cairan",
                    "dehidrasi haus kurang minum air putih elektrolit olahraga urin",
                    "Dehidrasi terjadi saat cairan tubuh keluar lebih banyak daripada yang masuk. Minum air secara bertahap sebelum, selama, dan setelah aktivitas fisik. Tanda hidrasi baik adalah urin berwarna kuning muda. Jika muntah atau diare berat, tambahkan oralit.",
                    "who.int",
                    0i64,
                ),
                (
                    "Flu, Pilek, dan Batuk Ringan",
                    "flu pilek batuk radang tenggorokan bersin hidung tersumbat",
                    "Sebagian besar flu ringan disebabkan virus sehingga tidak memerlukan antibiotik. Fokus pada istirahat, cukup cairan hangat, uap lembap, dan etika batuk memakai masker. Waspadai bila batuk berdarah, demam menetap, atau napas terasa pendek.",
                    "nhs.uk",
                    0i64,
                ),
                (
                    "Nyeri Otot Pasca-Olahraga (DOMS)",
                    "nyeri otot pegal kaku lari olahraga latihan doms pemulihan",
                    "Rasa pegal 24 hingga 48 jam setelah latihan baru umumnya merupakan DOMS yang wajar. Lakukan peregangan ringan, hidrasi, cukup tidur, dan asupan protein memadai. Hindari memaksakan beban tinggi pada otot yang masih nyeri tajam atau bengkak.",
                    "mayoclinic.org",
                    0i64,
                ),
                (
                    "Gangguan Lambung dan Maag Ringan",
                    "maag perih lambung asam lambung gerd mual kembung telat makan",
                    "Untuk mengurangi keluhan asam lambung ringan, makan dalam porsi kecil namun teratur, hindari makanan terlalu pedas, berlemak, dan kafein berlebih, serta beri jeda minimal 2 hingga 3 jam sebelum tidur. Konsultasikan ke dokter jika nyeri menetap atau BAB hitam.",
                    "kemkes.go.id",
                    0i64,
                ),
                (
                    "Pengelolaan Tekanan Darah Tinggi",
                    "hipertensi darah tinggi tensi garam natrium olahraga",
                    "Langkah gaya hidup utama mencakup membatasi garam (natrium) di bawah 5 gram per hari, rutin aktivitas fisik sedang sekitar 150 menit per minggu, menjaga berat badan ideal, tidak merokok, dan rutin memantau tensi sesuai anjuran tenaga kesehatan.",
                    "cdc.gov",
                    0i64,
                ),
                (
                    "Kebiasaan Tidur Sehat",
                    "tidur insomnia susah tidur lelah begadang kualitas tidur",
                    "Orang dewasa umumnya membutuhkan 7 hingga 9 jam tidur per malam. Jaga jadwal tidur dan bangun yang konsisten, redupkan layar gadget 1 jam sebelum tidur, hindari kafein sore hari, dan pastikan ruangan sejuk serta tenang.",
                    "medlineplus.gov",
                    0i64,
                ),
                (
                    "Prinsip Gizi Seimbang (Isi Piringku)",
                    "gizi nutrisi makan sehat karbohidrat protein sayur buah serat",
                    "Pola makan seimbang memuat sumber karbohidrat kompleks, protein hewani atau nabati, serta sayur dan buah yang kaya serat, vitamin, dan mineral. Batasi gula tambahan, garam, dan lemak jenuh sesuai kebutuhan kalori harian.",
                    "kemkes.go.id",
                    0i64,
                ),
                (
                    "Tanda Bahaya Jantung dan Pernapasan",
                    "nyeri dada sesak napas berat dada ditekan keringat dingin pingsan darurat",
                    "Nyeri dada yang menjalar ke lengan/rahang, sesak napas berat saat istirahat, pingsan, atau bibir kebiruan merupakan tanda darurat medis. Segera hubungi 119 atau menuju IGD terdekat dan jangan mengemudi sendiri.",
                    "who.int",
                    1i64,
                ),
                (
                    "Tanda Bahaya Stroke dan Neurologis",
                    "stroke wajah mencong bicara pelo lumpuh sebelah kejang darurat",
                    "Kelemahan mendadak pada satu sisi tubuh, wajah terlihat tidak simetris, bicara pelo, atau kejang membutuhkan penanganan segera di IGD. Catat waktu munculnya gejala dan segera hubungi layanan darurat 119.",
                    "cdc.gov",
                    1i64,
                ),
            ];
            for e in entries {
                conn.execute(
                    "INSERT INTO medical_kb (title, keywords, content, source_domain, is_red_flag, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![e.0, e.1, e.2, e.3, e.4, now],
                )
                .map_err(|err| format!("Gagal seed medical_kb: {err}"))?;
            }
        }

        Ok(())
    }

    pub fn get_ai_settings(&self) -> Result<AiSettingsRow, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.query_row(
            "SELECT router_base_url, router_api_key_enc, hybrid_direct_fallback, auto_switch_threshold_pct,
                    per_user_rpm_limit, zero_id_enabled, medical_web_search_enabled, server_access_mode,
                    publish_domain, chat_ai_enabled, ai_engine_kind, ai_bind_mode, ai_bind_host, updated_at
             FROM ai_settings WHERE id = 1",
            [],
            |r| {
                Ok(AiSettingsRow {
                    router_base_url: r.get(0)?,
                    router_api_key_enc: r.get(1)?,
                    hybrid_direct_fallback: r.get::<_, i64>(2)? != 0,
                    auto_switch_threshold_pct: r.get(3)?,
                    per_user_rpm_limit: r.get(4)?,
                    zero_id_enabled: r.get::<_, i64>(5)? != 0,
                    medical_web_search_enabled: r.get::<_, i64>(6)? != 0,
                    server_access_mode: r.get(7)?,
                    publish_domain: r.get(8)?,
                    chat_ai_enabled: r.get::<_, i64>(9)? != 0,
                    ai_engine_kind: r.get(10)?,
                    ai_bind_mode: r.get(11)?,
                    ai_bind_host: r.get(12)?,
                    updated_at: r.get(13)?,
                })
            },
        )
        .map_err(|e| format!("Gagal membaca ai_settings: {e}"))
    }

    pub fn save_ai_options(
        &self,
        chat_ai_enabled: bool,
        ai_engine_kind: &str,
        ai_bind_mode: &str,
        ai_bind_host: &str,
    ) -> Result<AiSettingsRow, String> {
        let engine_clean = match ai_engine_kind.trim().to_ascii_lowercase().as_str() {
            "none" => "none",
            "9routerx" => "9routerx",
            "ollama" => "ollama",
            "manual_openai" => "manual_openai",
            _ => "9router_go",
        };
        let bind_clean = match ai_bind_mode.trim().to_ascii_lowercase().as_str() {
            "tailscale" => "tailscale",
            "publish" => "publish",
            _ => "local",
        };
        let host_clean = match bind_clean {
            "tailscale" => {
                let t = ai_bind_host.trim();
                if t.is_empty() {
                    "0.0.0.0"
                } else {
                    t
                }
            }
            _ => "127.0.0.1",
        };
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "UPDATE ai_settings
             SET chat_ai_enabled = ?1,
                 ai_engine_kind = ?2,
                 ai_bind_mode = ?3,
                 ai_bind_host = ?4,
                 updated_at = ?5
             WHERE id = 1",
            params![
                if chat_ai_enabled { 1 } else { 0 },
                engine_clean,
                bind_clean,
                host_clean,
                now
            ],
        )
        .map_err(|e| format!("Gagal menyimpan opsi AI: {e}"))?;
        drop(conn);
        self.get_ai_settings()
    }

    pub fn save_ai_settings(
        &self,
        router_base_url: &str,
        router_api_key_plain: Option<&str>,
        clear_router_key: bool,
        hybrid_direct_fallback: bool,
        auto_switch_threshold_pct: i64,
        per_user_rpm_limit: i64,
        zero_id_enabled: bool,
        medical_web_search_enabled: bool,
        server_access_mode: &str,
        publish_domain: &str,
    ) -> Result<AiSettingsRow, String> {
        let url_raw = router_base_url.trim();
        if url_raw.is_empty()
            || (!url_raw.starts_with("http://") && !url_raw.starts_with("https://"))
        {
            return Err("Alamat 9router-go harus diawali http:// atau https://.".to_string());
        }
        let url_clean = crate::ai_engine::normalize_openai_base_url(url_raw);
        let mode_clean = match server_access_mode.trim().to_ascii_lowercase().as_str() {
            "publish" => "publish",
            _ => "private",
        };
        let threshold = auto_switch_threshold_pct.clamp(10, 100);
        let rpm = per_user_rpm_limit.clamp(1, 240);

        let existing = self.get_ai_settings()?;
        let new_enc = if clear_router_key {
            String::new()
        } else if let Some(plain) = router_api_key_plain {
            let t = plain.trim();
            if t.is_empty() {
                existing.router_api_key_enc
            } else {
                self.encrypt_secret(t)?
            }
        } else {
            existing.router_api_key_enc
        };

        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "UPDATE ai_settings
             SET router_base_url = ?1,
                 router_api_key_enc = ?2,
                 hybrid_direct_fallback = ?3,
                 auto_switch_threshold_pct = ?4,
                 per_user_rpm_limit = ?5,
                 zero_id_enabled = ?6,
                 medical_web_search_enabled = ?7,
                 server_access_mode = ?8,
                 publish_domain = ?9,
                 updated_at = ?10
             WHERE id = 1",
            params![
                url_clean,
                new_enc,
                if hybrid_direct_fallback { 1 } else { 0 },
                threshold,
                rpm,
                if zero_id_enabled { 1 } else { 0 },
                if medical_web_search_enabled { 1 } else { 0 },
                mode_clean,
                publish_domain.trim(),
                now
            ],
        )
        .map_err(|e| format!("Gagal menyimpan ai_settings: {e}"))?;
        drop(conn);
        self.get_ai_settings()
    }

    pub fn list_models(&self) -> Result<Vec<AiModelRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, priority, display_name, provider_name, route_mode, base_url, model_id,
                        api_key_enc, tier, daily_token_cap, monthly_token_cap, enabled, cooldown_until, last_error
                 FROM ai_models
                 ORDER BY priority ASC, id ASC",
            )
            .map_err(|e| format!("Gagal query ai_models: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(AiModelRow {
                    id: r.get(0)?,
                    priority: r.get(1)?,
                    display_name: r.get(2)?,
                    provider_name: r.get(3)?,
                    route_mode: r.get(4)?,
                    base_url: r.get(5)?,
                    model_id: r.get(6)?,
                    api_key_enc: r.get(7)?,
                    tier: r.get(8)?,
                    daily_token_cap: r.get(9)?,
                    monthly_token_cap: r.get(10)?,
                    enabled: r.get::<_, i64>(11)? != 0,
                    cooldown_until: r.get(12)?,
                    last_error: r.get(13)?,
                })
            })
            .map_err(|e| format!("Gagal membaca ai_models: {e}"))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Gagal decode ai_models: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_models_with_usage(&self) -> Result<Vec<AiModelView>, String> {
        let models = self.list_models()?;
        let usage_map = self.get_model_usage_totals()?;
        let settings = self.get_ai_settings()?;
        let now = now_unix_i64();

        Ok(models
            .into_iter()
            .map(|m| {
                let totals = usage_map.get(&m.id).cloned().unwrap_or_default();
                let daily_pct = if m.daily_token_cap > 0 {
                    (totals.daily_total as f64 / m.daily_token_cap as f64) * 100.0
                } else {
                    0.0
                };
                let monthly_pct = if m.monthly_token_cap > 0 {
                    (totals.monthly_total as f64 / m.monthly_token_cap as f64) * 100.0
                } else {
                    0.0
                };
                let cooldown_active = m.cooldown_until > now;
                let thresh = settings.auto_switch_threshold_pct as f64;
                let guard_status = if !m.enabled {
                    "Nonaktif"
                } else if m.tier != "free" {
                    "Ditolak (Non-Free)"
                } else if daily_pct >= thresh || monthly_pct >= thresh {
                    "Batas Aman Tercapai"
                } else if cooldown_active {
                    "Cooldown"
                } else {
                    "Siap (Rp0)"
                };

                AiModelView {
                    id: m.id,
                    priority: m.priority,
                    display_name: m.display_name,
                    provider_name: m.provider_name,
                    route_mode: m.route_mode,
                    base_url: m.base_url,
                    model_id: m.model_id,
                    api_key_set: !m.api_key_enc.trim().is_empty(),
                    tier: m.tier,
                    daily_token_cap: m.daily_token_cap,
                    monthly_token_cap: m.monthly_token_cap,
                    enabled: m.enabled,
                    cooldown_until: m.cooldown_until,
                    cooldown_active,
                    last_error: m.last_error,
                    daily_used_tokens: totals.daily_total,
                    monthly_used_tokens: totals.monthly_total,
                    daily_pct: (daily_pct * 10.0).round() / 10.0,
                    monthly_pct: (monthly_pct * 10.0).round() / 10.0,
                    guard_status: guard_status.to_string(),
                }
            })
            .collect())
    }

    pub fn upsert_model(&self, input: &UpsertModelInput) -> Result<AiModelRow, String> {
        validate_free_model_entry(&input.tier, &input.model_id, &input.provider_name)?;

        let id = input.id.trim().to_ascii_lowercase();
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        {
            return Err("ID model hanya boleh huruf kecil, angka, '-', atau '_'.".to_string());
        }
        let route_mode = match input.route_mode.trim() {
            "9router_go" => "9router_go",
            "direct_openai" => "direct_openai",
            other => {
                return Err(format!(
                    "route_mode '{other}' tidak valid (gunakan 9router_go atau direct_openai)."
                ))
            }
        };
        let base_url = input.base_url.as_deref().unwrap_or("").trim().to_string();
        if route_mode == "direct_openai"
            && !base_url.starts_with("http://")
            && !base_url.starts_with("https://")
        {
            return Err(
                "Endpoint base_url wajib diisi (http:// atau https://) untuk direct_openai."
                    .to_string(),
            );
        }
        let daily_cap = input.daily_token_cap.max(100);
        let monthly_cap = input.monthly_token_cap.max(daily_cap);

        let existing = self
            .list_models()?
            .into_iter()
            .find(|m| m.id == id);

        let api_key_enc = if input.clear_api_key.unwrap_or(false) {
            String::new()
        } else if let Some(ref raw_key) = input.api_key {
            if raw_key.trim().is_empty() {
                existing.as_ref().map(|e| e.api_key_enc.clone()).unwrap_or_default()
            } else {
                self.encrypt_secret(raw_key)?
            }
        } else {
            existing.as_ref().map(|e| e.api_key_enc.clone()).unwrap_or_default()
        };

        let priority = input.priority.unwrap_or_else(|| {
            existing.as_ref().map(|e| e.priority).unwrap_or(99)
        });

        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO ai_models (id, priority, display_name, provider_name, route_mode, base_url, model_id, api_key_enc, tier, daily_token_cap, monthly_token_cap, enabled, cooldown_until, last_error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'free', ?9, ?10, ?11, 0, '')
             ON CONFLICT(id) DO UPDATE SET
                 priority = excluded.priority,
                 display_name = excluded.display_name,
                 provider_name = excluded.provider_name,
                 route_mode = excluded.route_mode,
                 base_url = excluded.base_url,
                 model_id = excluded.model_id,
                 api_key_enc = excluded.api_key_enc,
                 tier = 'free',
                 daily_token_cap = excluded.daily_token_cap,
                 monthly_token_cap = excluded.monthly_token_cap,
                 enabled = excluded.enabled,
                 cooldown_until = 0,
                 last_error = ''",
            params![
                id,
                priority,
                input.display_name.trim(),
                input.provider_name.trim(),
                route_mode,
                base_url,
                input.model_id.trim(),
                api_key_enc,
                daily_cap,
                monthly_cap,
                if input.enabled { 1 } else { 0 },
            ],
        )
        .map_err(|e| format!("Gagal menyimpan model gratis: {e}"))?;
        drop(conn);

        self.list_models()?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| "Model tidak ditemukan setelah disimpan.".to_string())
    }

    pub fn delete_model(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute("DELETE FROM ai_models WHERE id = ?1", params![id.trim()])
            .map_err(|e| format!("Gagal menghapus model: {e}"))?;
        Ok(())
    }

    pub fn reorder_models(&self, ordered_ids: &[String]) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        for (idx, id) in ordered_ids.iter().enumerate() {
            conn.execute(
                "UPDATE ai_models SET priority = ?1 WHERE id = ?2",
                params![(idx + 1) as i64, id.trim()],
            )
            .map_err(|e| format!("Gagal mengubah urutan model: {e}"))?;
        }
        Ok(())
    }

    pub fn set_model_cooldown(
        &self,
        id: &str,
        cooldown_until: i64,
        last_error: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "UPDATE ai_models SET cooldown_until = ?1, last_error = ?2 WHERE id = ?3",
            params![cooldown_until, last_error, id],
        )
        .map_err(|e| format!("Gagal memperbarui cooldown model: {e}"))?;
        Ok(())
    }

    pub fn clear_all_model_cooldowns(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "UPDATE ai_models SET cooldown_until = 0, last_error = ''",
            [],
        )
        .map_err(|e| format!("Gagal mereset cooldown model: {e}"))?;
        Ok(())
    }

    pub fn record_token_usage(
        &self,
        model_id: &str,
        provider_name: &str,
        prompt_tokens: i64,
        completion_tokens: i64,
        total_tokens: i64,
        blocked_reason: &str,
    ) -> Result<(), String> {
        let date = today_date_str();
        let month = current_month_str();
        let now = now_unix_i64();
        let req_count = if blocked_reason.is_empty() { 1 } else { 0 };
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO ai_token_usage (model_id, provider_name, usage_date, usage_month, prompt_tokens, completion_tokens, total_tokens, request_count, blocked_reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                model_id,
                provider_name,
                date,
                month,
                prompt_tokens.max(0),
                completion_tokens.max(0),
                total_tokens.max(0),
                req_count,
                blocked_reason,
                now
            ],
        )
        .map_err(|e| format!("Gagal mencatat pemakaian token: {e}"))?;
        Ok(())
    }

    pub fn get_model_usage_totals(&self) -> Result<HashMap<String, ModelUsageTotals>, String> {
        let date = today_date_str();
        let month = current_month_str();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut map: HashMap<String, ModelUsageTotals> = HashMap::new();

        {
            let mut stmt = conn
                .prepare(
                    "SELECT model_id,
                            COALESCE(SUM(prompt_tokens), 0),
                            COALESCE(SUM(completion_tokens), 0),
                            COALESCE(SUM(total_tokens), 0),
                            COALESCE(SUM(request_count), 0)
                     FROM ai_token_usage
                     WHERE usage_date = ?1
                     GROUP BY model_id",
                )
                .map_err(|e| format!("Gagal query token harian: {e}"))?;
            let rows = stmt
                .query_map(params![date], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                })
                .map_err(|e| format!("Gagal membaca token harian: {e}"))?;
            for row in rows.flatten() {
                let entry = map.entry(row.0).or_default();
                entry.daily_prompt = row.1;
                entry.daily_completion = row.2;
                entry.daily_total = row.3;
                entry.daily_requests = row.4;
            }
        }

        {
            let mut stmt = conn
                .prepare(
                    "SELECT model_id,
                            COALESCE(SUM(prompt_tokens), 0),
                            COALESCE(SUM(completion_tokens), 0),
                            COALESCE(SUM(total_tokens), 0),
                            COALESCE(SUM(request_count), 0)
                     FROM ai_token_usage
                     WHERE usage_month = ?1
                     GROUP BY model_id",
                )
                .map_err(|e| format!("Gagal query token bulanan: {e}"))?;
            let rows = stmt
                .query_map(params![month], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                })
                .map_err(|e| format!("Gagal membaca token bulanan: {e}"))?;
            for row in rows.flatten() {
                let entry = map.entry(row.0).or_default();
                entry.monthly_prompt = row.1;
                entry.monthly_completion = row.2;
                entry.monthly_total = row.3;
                entry.monthly_requests = row.4;
            }
        }

        Ok(map)
    }

    pub fn get_token_usage_summary(&self) -> Result<TokenUsageSummary, String> {
        let date = today_date_str();
        let month = current_month_str();
        let models = self.list_models()?;
        let totals_map = self.get_model_usage_totals()?;

        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut blocked_map: HashMap<String, i64> = HashMap::new();
        let mut blocked_total = 0i64;
        {
            let mut stmt = conn
                .prepare(
                    "SELECT model_id, COUNT(*) FROM ai_token_usage
                     WHERE usage_date = ?1 AND blocked_reason != ''
                     GROUP BY model_id",
                )
                .map_err(|e| format!("Gagal query blocked token: {e}"))?;
            let rows = stmt
                .query_map(params![date], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(|e| format!("Gagal membaca blocked token: {e}"))?;
            for row in rows.flatten() {
                blocked_total += row.1;
                blocked_map.insert(row.0, row.1);
            }
        }
        drop(conn);

        let mut today_p = 0i64;
        let mut today_c = 0i64;
        let mut today_t = 0i64;
        let mut today_r = 0i64;
        let mut month_p = 0i64;
        let mut month_c = 0i64;
        let mut month_t = 0i64;
        let mut month_r = 0i64;

        let mut per_model = Vec::new();
        for m in models {
            let t = totals_map.get(&m.id).cloned().unwrap_or_default();
            today_p += t.daily_prompt;
            today_c += t.daily_completion;
            today_t += t.daily_total;
            today_r += t.daily_requests;
            month_p += t.monthly_prompt;
            month_c += t.monthly_completion;
            month_t += t.monthly_total;
            month_r += t.monthly_requests;

            per_model.push(TokenUsagePerModel {
                model_id: m.id.clone(),
                provider_name: m.provider_name,
                daily_prompt: t.daily_prompt,
                daily_completion: t.daily_completion,
                daily_total: t.daily_total,
                daily_requests: t.daily_requests,
                monthly_prompt: t.monthly_prompt,
                monthly_completion: t.monthly_completion,
                monthly_total: t.monthly_total,
                monthly_requests: t.monthly_requests,
                blocked_events_today: blocked_map.get(&m.id).copied().unwrap_or(0),
            });
        }

        Ok(TokenUsageSummary {
            usage_date: date,
            usage_month: month,
            today_prompt_tokens: today_p,
            today_completion_tokens: today_c,
            today_total_tokens: today_t,
            today_requests: today_r,
            month_prompt_tokens: month_p,
            month_completion_tokens: month_c,
            month_total_tokens: month_t,
            month_requests: month_r,
            blocked_events_today: blocked_total,
            per_model,
        })
    }

    pub fn list_bridge_apps(&self) -> Result<Vec<BridgeAppRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT slug, display_name, app_type, local_url, enabled, aliases
                 FROM bridge_apps ORDER BY slug ASC",
            )
            .map_err(|e| format!("Gagal query bridge_apps: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(BridgeAppRow {
                    slug: r.get(0)?,
                    display_name: r.get(1)?,
                    app_type: r.get(2)?,
                    local_url: r.get(3)?,
                    enabled: r.get::<_, i64>(4)? != 0,
                    aliases: r.get(5)?,
                })
            })
            .map_err(|e| format!("Gagal membaca bridge_apps: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode bridge_apps: {e}"))?);
        }
        Ok(out)
    }

    pub fn upsert_bridge_app(&self, app: &BridgeAppRow) -> Result<(), String> {
        let slug = app.slug.trim().to_ascii_lowercase();
        let url_clean = app.local_url.trim();
        if !url_clean.starts_with("http://") && !url_clean.starts_with("https://") {
            return Err("URL lokal aplikasi harus diawali http:// atau https://.".to_string());
        }
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO bridge_apps (slug, display_name, app_type, local_url, enabled, aliases)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(slug) DO UPDATE SET
                 display_name = excluded.display_name,
                 app_type = excluded.app_type,
                 local_url = excluded.local_url,
                 enabled = excluded.enabled,
                 aliases = excluded.aliases",
            params![
                slug,
                app.display_name.trim(),
                app.app_type.trim(),
                url_clean,
                if app.enabled { 1 } else { 0 },
                app.aliases.trim().to_ascii_lowercase()
            ],
        )
        .map_err(|e| format!("Gagal menyimpan bridge_apps: {e}"))?;
        Ok(())
    }

    pub fn list_bridge_profiles(&self) -> Result<Vec<BridgeProfileRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, display_name, pin_hash, bugar_token_enc, bugar_account_label, bugar_scopes,
                        dm_token_enc, dm_account_label, dm_default_account_id, dm_default_account_name,
                        dm_scopes, is_default, updated_at
                 FROM bridge_profiles
                 ORDER BY is_default DESC, display_name ASC, id ASC",
            )
            .map_err(|e| format!("Gagal query bridge_profiles: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let b_scopes_raw: String = r.get(5)?;
                let d_scopes_raw: String = r.get(10)?;
                Ok(BridgeProfileRow {
                    id: r.get(0)?,
                    display_name: r.get(1)?,
                    pin_hash: r.get(2)?,
                    bugar_token_enc: r.get(3)?,
                    bugar_account_label: r.get(4)?,
                    bugar_scopes: serde_json::from_str(&b_scopes_raw).unwrap_or_default(),
                    dm_token_enc: r.get(6)?,
                    dm_account_label: r.get(7)?,
                    dm_default_account_id: r.get(8)?,
                    dm_default_account_name: r.get(9)?,
                    dm_scopes: serde_json::from_str(&d_scopes_raw).unwrap_or_default(),
                    is_default: r.get::<_, i64>(11)? != 0,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| format!("Gagal membaca bridge_profiles: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode bridge_profiles: {e}"))?);
        }
        Ok(out)
    }

    pub fn get_bridge_profile(&self, id: &str) -> Result<Option<BridgeProfileRow>, String> {
        let clean = id.trim().to_ascii_lowercase();
        if clean.is_empty() {
            return Ok(None);
        }
        Ok(self
            .list_bridge_profiles()?
            .into_iter()
            .find(|p| p.id == clean))
    }

    pub fn get_default_bridge_profile(&self) -> Result<Option<BridgeProfileRow>, String> {
        let list = self.list_bridge_profiles()?;
        Ok(list
            .iter()
            .find(|p| p.is_default)
            .cloned()
            .or_else(|| list.into_iter().next()))
    }

    pub fn upsert_bridge_profile(
        &self,
        input: &UpsertBridgeProfileInput,
    ) -> Result<BridgeProfileRow, String> {
        let id = input.id.trim().to_ascii_lowercase();
        if id.is_empty()
            || id.len() > 48
            || !id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        {
            return Err("ID profil hanya boleh huruf kecil, angka, '-', atau '_' (maks 48 karakter).".to_string());
        }
        let display_name = input.display_name.trim();
        if display_name.is_empty() {
            return Err("Nama profil wajib diisi.".to_string());
        }
        if let Some(ref bt) = input.bugar_token {
            if bt.contains('\u{2022}') {
                return Err("Token Bridge Bugar mengandung karakter sensor (•). Salin ulang token asli.".to_string());
            }
        }
        if let Some(ref dt) = input.dm_token {
            if dt.contains('\u{2022}') {
                return Err("Token Bridge DompetMungil mengandung karakter sensor (•). Salin ulang token asli.".to_string());
            }
        }

        let existing = self.get_bridge_profile(&id)?;
        let existing_count = self.list_bridge_profiles()?.len();

        let pin_hash = if input.clear_pin.unwrap_or(false) {
            String::new()
        } else if let Some(ref pin_raw) = input.pin {
            let p = pin_raw.trim();
            if p.is_empty() {
                existing.as_ref().map(|e| e.pin_hash.clone()).unwrap_or_default()
            } else if p.len() < 4 {
                return Err("PIN profil minimal 4 karakter.".to_string());
            } else {
                crate::auth::hash_password(p)
                    .map_err(|e| format!("Gagal mengenkripsi PIN profil: {e}"))?
            }
        } else {
            existing.as_ref().map(|e| e.pin_hash.clone()).unwrap_or_default()
        };

        let bugar_token_enc = if input.clear_bugar_token.unwrap_or(false) {
            String::new()
        } else if let Some(ref tok) = input.bugar_token {
            let t = tok.trim();
            if t.is_empty() {
                existing.as_ref().map(|e| e.bugar_token_enc.clone()).unwrap_or_default()
            } else {
                self.encrypt_secret(t)?
            }
        } else {
            existing.as_ref().map(|e| e.bugar_token_enc.clone()).unwrap_or_default()
        };

        let dm_token_enc = if input.clear_dm_token.unwrap_or(false) {
            String::new()
        } else if let Some(ref tok) = input.dm_token {
            let t = tok.trim();
            if t.is_empty() {
                existing.as_ref().map(|e| e.dm_token_enc.clone()).unwrap_or_default()
            } else {
                self.encrypt_secret(t)?
            }
        } else {
            existing.as_ref().map(|e| e.dm_token_enc.clone()).unwrap_or_default()
        };

        let bugar_account_label = if input.clear_bugar_token.unwrap_or(false) {
            String::new()
        } else {
            input
                .bugar_account_label
                .as_deref()
                .map(str::trim)
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    existing
                        .as_ref()
                        .map(|e| e.bugar_account_label.clone())
                        .unwrap_or_default()
                })
        };
        let dm_account_label = if input.clear_dm_token.unwrap_or(false) {
            String::new()
        } else {
            input
                .dm_account_label
                .as_deref()
                .map(str::trim)
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    existing
                        .as_ref()
                        .map(|e| e.dm_account_label.clone())
                        .unwrap_or_default()
                })
        };
        let bugar_scopes = if input.clear_bugar_token.unwrap_or(false) {
            Vec::new()
        } else {
            existing
                .as_ref()
                .map(|e| e.bugar_scopes.clone())
                .unwrap_or_default()
        };
        let dm_scopes = if input.clear_dm_token.unwrap_or(false) {
            Vec::new()
        } else {
            existing
                .as_ref()
                .map(|e| e.dm_scopes.clone())
                .unwrap_or_default()
        };
        let dm_default_account_id = if input.clear_dm_token.unwrap_or(false) {
            String::new()
        } else {
            input
                .dm_default_account_id
                .as_deref()
                .map(str::trim)
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    existing
                        .as_ref()
                        .map(|e| e.dm_default_account_id.clone())
                        .unwrap_or_default()
                })
        };
        let dm_default_account_name = if input.clear_dm_token.unwrap_or(false) {
            String::new()
        } else {
            input
                .dm_default_account_name
                .as_deref()
                .map(str::trim)
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    existing
                        .as_ref()
                        .map(|e| e.dm_default_account_name.clone())
                        .unwrap_or_default()
                })
        };

        let is_default = input
            .is_default
            .unwrap_or_else(|| existing.as_ref().map(|e| e.is_default).unwrap_or(existing_count == 0));

        let now = now_unix_i64();
        let b_scopes_json = serde_json::to_string(&bugar_scopes).unwrap_or_else(|_| "[]".to_string());
        let d_scopes_json = serde_json::to_string(&dm_scopes).unwrap_or_else(|_| "[]".to_string());

        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        if is_default {
            let _ = conn.execute("UPDATE bridge_profiles SET is_default = 0", []);
        }
        conn.execute(
            "INSERT INTO bridge_profiles (
                id, display_name, pin_hash, bugar_token_enc, bugar_account_label, bugar_scopes,
                dm_token_enc, dm_account_label, dm_default_account_id, dm_default_account_name,
                dm_scopes, is_default, updated_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
                 display_name = excluded.display_name,
                 pin_hash = excluded.pin_hash,
                 bugar_token_enc = excluded.bugar_token_enc,
                 bugar_account_label = excluded.bugar_account_label,
                 bugar_scopes = excluded.bugar_scopes,
                 dm_token_enc = excluded.dm_token_enc,
                 dm_account_label = excluded.dm_account_label,
                 dm_default_account_id = excluded.dm_default_account_id,
                 dm_default_account_name = excluded.dm_default_account_name,
                 dm_scopes = excluded.dm_scopes,
                 is_default = excluded.is_default,
                 updated_at = excluded.updated_at",
            params![
                id,
                display_name,
                pin_hash,
                bugar_token_enc,
                bugar_account_label,
                b_scopes_json,
                dm_token_enc,
                dm_account_label,
                dm_default_account_id,
                dm_default_account_name,
                d_scopes_json,
                if is_default { 1 } else { 0 },
                now
            ],
        )
        .map_err(|e| format!("Gagal menyimpan bridge_profile: {e}"))?;
        drop(conn);

        self.get_bridge_profile(&id)?
            .ok_or_else(|| "Profil tidak ditemukan setelah disimpan.".to_string())
    }

    pub fn update_bridge_profile_probe(
        &self,
        id: &str,
        app_slug: &str,
        account_label: &str,
        scopes: &[String],
        dm_default_account_id_opt: Option<&str>,
        dm_default_account_name_opt: Option<&str>,
    ) -> Result<(), String> {
        let scopes_json = serde_json::to_string(scopes).unwrap_or_else(|_| "[]".to_string());
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        if app_slug == "bugar" {
            conn.execute(
                "UPDATE bridge_profiles SET bugar_account_label = ?1, bugar_scopes = ?2, updated_at = ?3 WHERE id = ?4",
                params![account_label.trim(), scopes_json, now, id.trim()],
            )
            .map_err(|e| format!("Gagal memperbarui hasil uji Bugar: {e}"))?;
        } else if app_slug == "dompetmungil" {
            if let (Some(acc_id), Some(acc_name)) = (dm_default_account_id_opt, dm_default_account_name_opt) {
                conn.execute(
                    "UPDATE bridge_profiles SET dm_account_label = ?1, dm_scopes = ?2, dm_default_account_id = ?3, dm_default_account_name = ?4, updated_at = ?5 WHERE id = ?6",
                    params![account_label.trim(), scopes_json, acc_id.trim(), acc_name.trim(), now, id.trim()],
                )
                .map_err(|e| format!("Gagal memperbarui hasil uji DompetMungil: {e}"))?;
            } else {
                conn.execute(
                    "UPDATE bridge_profiles SET dm_account_label = ?1, dm_scopes = ?2, updated_at = ?3 WHERE id = ?4",
                    params![account_label.trim(), scopes_json, now, id.trim()],
                )
                .map_err(|e| format!("Gagal memperbarui hasil uji DompetMungil: {e}"))?;
            }
        }
        Ok(())
    }

    pub fn delete_bridge_profile(&self, id: &str) -> Result<(), String> {
        let clean = id.trim().to_ascii_lowercase();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "DELETE FROM bridge_profile_sessions WHERE profile_id = ?1",
            params![clean],
        )
        .map_err(|e| format!("Gagal menghapus sesi profil: {e}"))?;
        conn.execute(
            "DELETE FROM bridge_profiles WHERE id = ?1",
            params![clean],
        )
        .map_err(|e| format!("Gagal menghapus profil bridge: {e}"))?;
        Ok(())
    }

    pub fn create_profile_session(&self, profile_id: &str) -> Result<String, String> {
        let token = crate::auth::generate_token();
        let expires_at = now_unix_i64() + 30 * 86_400;
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let _ = conn.execute(
            "DELETE FROM bridge_profile_sessions WHERE expires_at < ?1",
            params![now_unix_i64()],
        );
        conn.execute(
            "INSERT INTO bridge_profile_sessions (session_token, profile_id, expires_at) VALUES (?1, ?2, ?3)",
            params![token, profile_id.trim().to_ascii_lowercase(), expires_at],
        )
        .map_err(|e| format!("Gagal membuat sesi profil: {e}"))?;
        Ok(token)
    }

    pub fn verify_profile_session(&self, profile_id: &str, session_token: &str) -> bool {
        let tok = session_token.trim();
        let pid = profile_id.trim().to_ascii_lowercase();
        if tok.is_empty() || pid.is_empty() {
            return false;
        }
        let Ok(conn) = self.conn.lock() else {
            return false;
        };
        let now = now_unix_i64();
        let found: Option<(String, i64)> = conn
            .query_row(
                "SELECT profile_id, expires_at FROM bridge_profile_sessions WHERE session_token = ?1",
                params![tok],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .ok()
            .flatten();
        match found {
            Some((stored_pid, exp)) => stored_pid == pid && exp > now,
            None => false,
        }
    }

    pub fn create_draft(&self, draft: &PendingDraftRow) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO pending_drafts (id, target_app, draft_type, title, summary, payload_json, status, error_message, profile_id, account_label, device_session_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                draft.id,
                draft.target_app,
                draft.draft_type,
                draft.title,
                draft.summary,
                draft.payload_json,
                draft.status,
                draft.error_message,
                draft.profile_id,
                draft.account_label,
                draft.device_session_id,
                draft.created_at,
                draft.updated_at
            ],
        )
        .map_err(|e| format!("Gagal menyimpan draft: {e}"))?;
        Ok(())
    }

    pub fn get_draft(&self, id: &str) -> Result<Option<PendingDraftRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.query_row(
            "SELECT id, target_app, draft_type, title, summary, payload_json, status, error_message, profile_id, account_label, device_session_id, created_at, updated_at
             FROM pending_drafts WHERE id = ?1",
            params![id.trim()],
            |r| {
                Ok(PendingDraftRow {
                    id: r.get(0)?,
                    target_app: r.get(1)?,
                    draft_type: r.get(2)?,
                    title: r.get(3)?,
                    summary: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    error_message: r.get(7)?,
                    profile_id: r.get(8)?,
                    account_label: r.get(9)?,
                    device_session_id: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Gagal membaca draft: {e}"))
    }

    pub fn list_pending_drafts_for_profile(
        &self,
        profile_id: &str,
        max_age_secs: i64,
    ) -> Result<Vec<PendingDraftRow>, String> {
        let cutoff = now_unix_i64() - max_age_secs.max(60);
        let pid = profile_id.trim().to_ascii_lowercase();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, target_app, draft_type, title, summary, payload_json, status, error_message, profile_id, account_label, device_session_id, created_at, updated_at
                 FROM pending_drafts
                 WHERE status = 'PENDING' AND profile_id = ?1 AND created_at >= ?2
                 ORDER BY created_at ASC, id ASC",
            )
            .map_err(|e| format!("Gagal query pending drafts: {e}"))?;
        let rows = stmt
            .query_map(params![pid, cutoff], |r| {
                Ok(PendingDraftRow {
                    id: r.get(0)?,
                    target_app: r.get(1)?,
                    draft_type: r.get(2)?,
                    title: r.get(3)?,
                    summary: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    error_message: r.get(7)?,
                    profile_id: r.get(8)?,
                    account_label: r.get(9)?,
                    device_session_id: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| format!("Gagal membaca pending drafts: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode pending draft: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_pending_drafts_for_device(
        &self,
        device_session_id: &str,
        max_age_secs: i64,
    ) -> Result<Vec<PendingDraftRow>, String> {
        let cutoff = now_unix_i64() - max_age_secs.max(60);
        let dsid = device_session_id.trim();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, target_app, draft_type, title, summary, payload_json, status, error_message, profile_id, account_label, device_session_id, created_at, updated_at
                 FROM pending_drafts
                 WHERE status = 'PENDING' AND device_session_id = ?1 AND created_at >= ?2
                 ORDER BY created_at ASC, id ASC",
            )
            .map_err(|e| format!("Gagal query pending drafts perangkat: {e}"))?;
        let rows = stmt
            .query_map(params![dsid, cutoff], |r| {
                Ok(PendingDraftRow {
                    id: r.get(0)?,
                    target_app: r.get(1)?,
                    draft_type: r.get(2)?,
                    title: r.get(3)?,
                    summary: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    error_message: r.get(7)?,
                    profile_id: r.get(8)?,
                    account_label: r.get(9)?,
                    device_session_id: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| format!("Gagal membaca pending drafts perangkat: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode pending draft: {e}"))?);
        }
        Ok(out)
    }

    pub fn update_draft_account_label(&self, id: &str, account_label: &str) -> Result<(), String> {
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "UPDATE pending_drafts SET account_label = ?1, updated_at = ?2 WHERE id = ?3",
            params![account_label.trim(), now, id.trim()],
        )
        .map_err(|e| format!("Gagal memperbarui label akun draft: {e}"))?;
        Ok(())
    }

    pub fn get_bridge_master_config(
        &self,
        app_slug: &str,
    ) -> Result<Option<BridgeMasterConfigRow>, String> {
        let slug = app_slug.trim().to_ascii_lowercase();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.query_row(
            "SELECT app_slug, token_enc, last_verified_at, last_error, users_count, updated_at
             FROM bridge_master_config WHERE app_slug = ?1",
            params![slug],
            |r| {
                Ok(BridgeMasterConfigRow {
                    app_slug: r.get(0)?,
                    token_enc: r.get(1)?,
                    last_verified_at: r.get(2)?,
                    last_error: r.get(3)?,
                    users_count: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Gagal membaca bridge_master_config: {e}"))
    }

    pub fn list_bridge_master_configs(&self) -> Result<Vec<BridgeMasterConfigRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT app_slug, token_enc, last_verified_at, last_error, users_count, updated_at
                 FROM bridge_master_config ORDER BY app_slug ASC",
            )
            .map_err(|e| format!("Gagal query bridge_master_config: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(BridgeMasterConfigRow {
                    app_slug: r.get(0)?,
                    token_enc: r.get(1)?,
                    last_verified_at: r.get(2)?,
                    last_error: r.get(3)?,
                    users_count: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            })
            .map_err(|e| format!("Gagal membaca daftar bridge_master_config: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode bridge_master_config: {e}"))?);
        }
        Ok(out)
    }

    pub fn upsert_bridge_master_config(
        &self,
        app_slug: &str,
        token_raw: Option<&str>,
        clear_token: bool,
    ) -> Result<BridgeMasterConfigRow, String> {
        let slug = app_slug.trim().to_ascii_lowercase();
        if slug != "bugar" && slug != "dompetmungil" {
            return Err("Aplikasi Bridge Master hanya mendukung 'bugar' atau 'dompetmungil'.".to_string());
        }
        let now = now_unix_i64();
        let new_enc = if clear_token {
            Some(String::new())
        } else if let Some(raw) = token_raw.map(str::trim).filter(|s| !s.is_empty()) {
            if raw.contains('\u{2022}') {
                return Err("Token Master mengandung karakter sensor (•). Tempel token asli bhb_...".to_string());
            }
            Some(self.encrypt_secret(raw)?)
        } else {
            None
        };

        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        if let Some(enc) = new_enc {
            conn.execute(
                "INSERT INTO bridge_master_config (app_slug, token_enc, last_verified_at, last_error, users_count, updated_at)
                 VALUES (?1, ?2, 0, '', 0, ?3)
                 ON CONFLICT(app_slug) DO UPDATE SET token_enc = ?2, last_verified_at = 0, last_error = '', users_count = 0, updated_at = ?3",
                params![slug, enc, now],
            )
            .map_err(|e| format!("Gagal menyimpan bridge_master_config: {e}"))?;
        } else {
            conn.execute(
                "INSERT OR IGNORE INTO bridge_master_config (app_slug, token_enc, last_verified_at, last_error, users_count, updated_at)
                 VALUES (?1, '', 0, '', 0, ?2)",
                params![slug, now],
            )
            .map_err(|e| format!("Gagal inisialisasi bridge_master_config: {e}"))?;
        }
        drop(conn);
        self.get_bridge_master_config(&slug)?
            .ok_or_else(|| "Konfigurasi Bridge Master tidak ditemukan.".to_string())
    }

    pub fn update_bridge_master_probe(
        &self,
        app_slug: &str,
        ok: bool,
        err_msg: &str,
        users_count: i64,
    ) -> Result<(), String> {
        let slug = app_slug.trim().to_ascii_lowercase();
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        if ok {
            conn.execute(
                "UPDATE bridge_master_config SET last_verified_at = ?1, last_error = '', users_count = ?2, updated_at = ?1 WHERE app_slug = ?3",
                params![now, users_count.max(0), slug],
            )
            .map_err(|e| format!("Gagal memperbarui status uji Bridge Master: {e}"))?;
        } else {
            conn.execute(
                "UPDATE bridge_master_config SET last_error = ?1, updated_at = ?2 WHERE app_slug = ?3",
                params![err_msg.trim(), now, slug],
            )
            .map_err(|e| format!("Gagal mencatat error uji Bridge Master: {e}"))?;
        }
        Ok(())
    }

    pub fn has_any_master_bridge_configured(&self) -> bool {
        self.list_bridge_master_configs()
            .unwrap_or_default()
            .iter()
            .any(|c| !c.token_enc.trim().is_empty())
    }

    pub fn get_device_session_by_id(
        &self,
        session_id: &str,
    ) -> Result<Option<BridgeDeviceSessionRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.query_row(
            "SELECT id, token_hash, device_label, bugar_account_id, bugar_username, bugar_display_name,
                    dm_account_id, dm_username, dm_display_name, dm_role, dm_default_wallet_id, dm_default_wallet_name,
                    created_at, last_used_at, expires_at, revoked_at
             FROM bridge_device_sessions WHERE id = ?1",
            params![session_id.trim()],
            |r| {
                Ok(BridgeDeviceSessionRow {
                    id: r.get(0)?,
                    token_hash: r.get(1)?,
                    device_label: r.get(2)?,
                    bugar_account_id: r.get(3)?,
                    bugar_username: r.get(4)?,
                    bugar_display_name: r.get(5)?,
                    dm_account_id: r.get(6)?,
                    dm_username: r.get(7)?,
                    dm_display_name: r.get(8)?,
                    dm_role: r.get(9)?,
                    dm_default_wallet_id: r.get(10)?,
                    dm_default_wallet_name: r.get(11)?,
                    created_at: r.get(12)?,
                    last_used_at: r.get(13)?,
                    expires_at: r.get(14)?,
                    revoked_at: r.get(15)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Gagal membaca sesi perangkat: {e}"))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_or_update_device_session(
        &self,
        existing_session_id: Option<&str>,
        device_label: &str,
        app_slug: &str,
        account_id: &str,
        username: &str,
        display_name: &str,
        role: &str,
        default_wallet_id: &str,
        default_wallet_name: &str,
    ) -> Result<(Option<String>, BridgeDeviceSessionRow), String> {
        let now = now_unix_i64();
        let expires_at = now + 30 * 86_400;
        let label_clean: String = device_label.trim().chars().take(80).collect();

        if let Some(sid) = existing_session_id.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(cur) = self.get_device_session_by_id(sid)? {
                if cur.revoked_at == 0 && cur.expires_at > now {
                    let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
                    let next_label = if label_clean.is_empty() {
                        cur.device_label.as_str()
                    } else {
                        label_clean.as_str()
                    };
                    if app_slug == "bugar" {
                        conn.execute(
                            "UPDATE bridge_device_sessions
                             SET device_label = ?1, bugar_account_id = ?2, bugar_username = ?3, bugar_display_name = ?4,
                                 last_used_at = ?5, expires_at = ?6
                             WHERE id = ?7",
                            params![next_label, account_id.trim(), username.trim(), display_name.trim(), now, expires_at, sid],
                        )
                        .map_err(|e| format!("Gagal memperbarui tautan Bugar perangkat: {e}"))?;
                    } else if app_slug == "dompetmungil" {
                        conn.execute(
                            "UPDATE bridge_device_sessions
                             SET device_label = ?1, dm_account_id = ?2, dm_username = ?3, dm_display_name = ?4,
                                 dm_role = ?5, dm_default_wallet_id = ?6, dm_default_wallet_name = ?7,
                                 last_used_at = ?8, expires_at = ?9
                             WHERE id = ?10",
                            params![
                                next_label,
                                account_id.trim(),
                                username.trim(),
                                display_name.trim(),
                                role.trim(),
                                default_wallet_id.trim(),
                                default_wallet_name.trim(),
                                now,
                                expires_at,
                                sid
                            ],
                        )
                        .map_err(|e| format!("Gagal memperbarui tautan DompetMungil perangkat: {e}"))?;
                    }
                    drop(conn);
                    let updated = self
                        .get_device_session_by_id(sid)?
                        .ok_or_else(|| "Sesi perangkat tidak ditemukan setelah diperbarui.".to_string())?;
                    return Ok((None, updated));
                }
            }
        }

        let mut raw_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut raw_bytes);
        let raw_token = format!("bhd_{}", B64_URL.encode(raw_bytes));
        let token_hash = hash_device_token(&raw_token);
        let mut id_bytes = [0u8; 8];
        rand::thread_rng().fill_bytes(&mut id_bytes);
        let id = format!(
            "dev_{}",
            id_bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        let (b_id, b_user, b_name) = if app_slug == "bugar" {
            (account_id.trim(), username.trim(), display_name.trim())
        } else {
            ("", "", "")
        };
        let (d_id, d_user, d_name, d_role, d_wid, d_wname) = if app_slug == "dompetmungil" {
            (
                account_id.trim(),
                username.trim(),
                display_name.trim(),
                role.trim(),
                default_wallet_id.trim(),
                default_wallet_name.trim(),
            )
        } else {
            ("", "", "", "", "", "")
        };

        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO bridge_device_sessions
             (id, token_hash, device_label, bugar_account_id, bugar_username, bugar_display_name,
              dm_account_id, dm_username, dm_display_name, dm_role, dm_default_wallet_id, dm_default_wallet_name,
              created_at, last_used_at, expires_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13, ?14, 0)",
            params![
                id,
                token_hash,
                label_clean,
                b_id,
                b_user,
                b_name,
                d_id,
                d_user,
                d_name,
                d_role,
                d_wid,
                d_wname,
                now,
                expires_at
            ],
        )
        .map_err(|e| format!("Gagal membuat sesi perangkat: {e}"))?;
        drop(conn);

        let created = self
            .get_device_session_by_id(&id)?
            .ok_or_else(|| "Sesi perangkat tidak ditemukan setelah dibuat.".to_string())?;
        Ok((Some(raw_token), created))
    }

    pub fn verify_device_session(&self, raw_token: &str) -> Option<BridgeDeviceSessionRow> {
        let trimmed = raw_token.trim();
        if trimmed.is_empty() || !trimmed.starts_with("bhd_") {
            return None;
        }
        let target_hash = hash_device_token(trimmed);
        let now = now_unix_i64();
        let conn = self.conn.lock().ok()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, token_hash, device_label, bugar_account_id, bugar_username, bugar_display_name,
                        dm_account_id, dm_username, dm_display_name, dm_role, dm_default_wallet_id, dm_default_wallet_name,
                        created_at, last_used_at, expires_at, revoked_at
                 FROM bridge_device_sessions
                 WHERE revoked_at = 0 AND expires_at > ?1",
            )
            .ok()?;
        let rows = stmt
            .query_map(params![now], |r| {
                Ok(BridgeDeviceSessionRow {
                    id: r.get(0)?,
                    token_hash: r.get(1)?,
                    device_label: r.get(2)?,
                    bugar_account_id: r.get(3)?,
                    bugar_username: r.get(4)?,
                    bugar_display_name: r.get(5)?,
                    dm_account_id: r.get(6)?,
                    dm_username: r.get(7)?,
                    dm_display_name: r.get(8)?,
                    dm_role: r.get(9)?,
                    dm_default_wallet_id: r.get(10)?,
                    dm_default_wallet_name: r.get(11)?,
                    created_at: r.get(12)?,
                    last_used_at: r.get(13)?,
                    expires_at: r.get(14)?,
                    revoked_at: r.get(15)?,
                })
            })
            .ok()?;
        let mut matched: Option<BridgeDeviceSessionRow> = None;
        for row in rows.flatten() {
            if constant_time_eq_bytes(row.token_hash.as_bytes(), target_hash.as_bytes()) {
                matched = Some(row);
            }
        }
        drop(stmt);
        if let Some(mut m) = matched {
            let _ = conn.execute(
                "UPDATE bridge_device_sessions SET last_used_at = ?1 WHERE id = ?2",
                params![now, m.id],
            );
            m.last_used_at = now;
            return Some(m);
        }
        None
    }

    pub fn update_device_wallet(
        &self,
        session_id: &str,
        wallet_id: &str,
        wallet_name: &str,
    ) -> Result<Option<BridgeDeviceSessionRow>, String> {
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "UPDATE bridge_device_sessions
             SET dm_default_wallet_id = ?1, dm_default_wallet_name = ?2, last_used_at = ?3
             WHERE id = ?4 AND revoked_at = 0",
            params![wallet_id.trim(), wallet_name.trim(), now, session_id.trim()],
        )
        .map_err(|e| format!("Gagal menyimpan dompet default perangkat: {e}"))?;
        drop(conn);
        self.get_device_session_by_id(session_id)
    }

    pub fn unlink_device_app(
        &self,
        session_id: &str,
        app_slug: &str,
    ) -> Result<Option<BridgeDeviceSessionRow>, String> {
        let now = now_unix_i64();
        let slug = app_slug.trim().to_ascii_lowercase();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        match slug.as_str() {
            "bugar" => {
                conn.execute(
                    "UPDATE bridge_device_sessions
                     SET bugar_account_id = '', bugar_username = '', bugar_display_name = '', last_used_at = ?1
                     WHERE id = ?2",
                    params![now, session_id.trim()],
                )
                .map_err(|e| format!("Gagal memutus tautan Bugar: {e}"))?;
            }
            "dompetmungil" => {
                conn.execute(
                    "UPDATE bridge_device_sessions
                     SET dm_account_id = '', dm_username = '', dm_display_name = '', dm_role = '',
                         dm_default_wallet_id = '', dm_default_wallet_name = '', last_used_at = ?1
                     WHERE id = ?2",
                    params![now, session_id.trim()],
                )
                .map_err(|e| format!("Gagal memutus tautan DompetMungil: {e}"))?;
            }
            "all" | "" => {
                conn.execute(
                    "UPDATE bridge_device_sessions
                     SET bugar_account_id = '', bugar_username = '', bugar_display_name = '',
                         dm_account_id = '', dm_username = '', dm_display_name = '', dm_role = '',
                         dm_default_wallet_id = '', dm_default_wallet_name = '',
                         revoked_at = ?1, last_used_at = ?1
                     WHERE id = ?2",
                    params![now, session_id.trim()],
                )
                .map_err(|e| format!("Gagal memutus sesi perangkat: {e}"))?;
            }
            _ => return Err("Target aplikasi unlink tidak dikenali.".to_string()),
        }
        drop(conn);
        self.get_device_session_by_id(session_id)
    }

    pub fn list_active_device_sessions(&self) -> Result<Vec<BridgeDeviceSessionView>, String> {
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, device_label, bugar_account_id, bugar_username, bugar_display_name,
                        dm_account_id, dm_username, dm_display_name, dm_role, dm_default_wallet_id, dm_default_wallet_name,
                        created_at, last_used_at, expires_at
                 FROM bridge_device_sessions
                 WHERE revoked_at = 0 AND expires_at > ?1
                 ORDER BY last_used_at DESC, created_at DESC",
            )
            .map_err(|e| format!("Gagal query sesi perangkat aktif: {e}"))?;
        let rows = stmt
            .query_map(params![now], |r| {
                Ok(BridgeDeviceSessionView {
                    id: r.get(0)?,
                    device_label: r.get(1)?,
                    bugar_account_id: r.get(2)?,
                    bugar_username: r.get(3)?,
                    bugar_display_name: r.get(4)?,
                    dm_account_id: r.get(5)?,
                    dm_username: r.get(6)?,
                    dm_display_name: r.get(7)?,
                    dm_role: r.get(8)?,
                    dm_default_wallet_id: r.get(9)?,
                    dm_default_wallet_name: r.get(10)?,
                    created_at: r.get(11)?,
                    last_used_at: r.get(12)?,
                    expires_at: r.get(13)?,
                })
            })
            .map_err(|e| format!("Gagal membaca sesi perangkat aktif: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode sesi perangkat: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_peer_device_sessions(
        &self,
        session: &BridgeDeviceSessionRow,
    ) -> Result<Vec<BridgeDeviceSessionView>, String> {
        let all = self.list_active_device_sessions()?;
        let out = all
            .into_iter()
            .filter(|v| {
                let same_bugar = !session.bugar_account_id.is_empty()
                    && v.bugar_account_id == session.bugar_account_id;
                let same_dm = !session.dm_account_id.is_empty()
                    && v.dm_account_id == session.dm_account_id;
                same_bugar || same_dm || v.id == session.id
            })
            .collect();
        Ok(out)
    }

    pub fn revoke_device_session(&self, session_id: &str) -> Result<bool, String> {
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let changed = conn
            .execute(
                "UPDATE bridge_device_sessions SET revoked_at = ?1 WHERE id = ?2 AND revoked_at = 0",
                params![now, session_id.trim()],
            )
            .map_err(|e| format!("Gagal mencabut sesi perangkat: {e}"))?;
        Ok(changed > 0)
    }

    pub fn update_draft_status(
        &self,
        id: &str,
        status: &str,
        error_message: &str,
        payload_json: Option<&str>,
    ) -> Result<(), String> {
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        if let Some(pj) = payload_json {
            conn.execute(
                "UPDATE pending_drafts SET status = ?1, error_message = ?2, payload_json = ?3, updated_at = ?4 WHERE id = ?5",
                params![status, error_message, pj, now, id.trim()],
            )
            .map_err(|e| format!("Gagal update status draft: {e}"))?;
        } else {
            conn.execute(
                "UPDATE pending_drafts SET status = ?1, error_message = ?2, updated_at = ?3 WHERE id = ?4",
                params![status, error_message, now, id.trim()],
            )
            .map_err(|e| format!("Gagal update status draft: {e}"))?;
        }
        Ok(())
    }

    pub fn delete_draft(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "DELETE FROM pending_drafts WHERE id = ?1",
            params![id.trim()],
        )
        .map_err(|e| format!("Gagal menghapus draft: {e}"))?;
        Ok(())
    }

    pub fn search_medical_fts(&self, raw_query: &str, limit: usize) -> Result<Vec<MedicalKbRow>, String> {
        let fts_query = sanitize_fts5_query(raw_query);
        if fts_query.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT m.id, m.title, m.keywords, m.content, m.source_domain, m.is_red_flag, m.updated_at
                 FROM medical_kb_fts f
                 JOIN medical_kb m ON m.id = f.rowid
                 WHERE medical_kb_fts MATCH ?1
                 ORDER BY bm25(medical_kb_fts)
                 LIMIT ?2",
            )
            .map_err(|e| format!("Gagal query FTS5: {e}"))?;
        let rows = stmt
            .query_map(params![fts_query, limit as i64], |r| {
                Ok(MedicalKbRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    keywords: r.get(2)?,
                    content: r.get(3)?,
                    source_domain: r.get(4)?,
                    is_red_flag: r.get::<_, i64>(5)? != 0,
                    updated_at: r.get(6)?,
                })
            })
            .map_err(|e| format!("Gagal membaca FTS5: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode FTS5: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_medical_kb(&self) -> Result<Vec<MedicalKbRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, keywords, content, source_domain, is_red_flag, updated_at
                 FROM medical_kb ORDER BY id DESC",
            )
            .map_err(|e| format!("Gagal query medical_kb: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MedicalKbRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    keywords: r.get(2)?,
                    content: r.get(3)?,
                    source_domain: r.get(4)?,
                    is_red_flag: r.get::<_, i64>(5)? != 0,
                    updated_at: r.get(6)?,
                })
            })
            .map_err(|e| format!("Gagal membaca medical_kb: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode medical_kb: {e}"))?);
        }
        Ok(out)
    }

    pub fn add_medical_kb(
        &self,
        title: &str,
        keywords: &str,
        content: &str,
        source_domain: &str,
        is_red_flag: bool,
    ) -> Result<MedicalKbRow, String> {
        if title.trim().is_empty() || content.trim().is_empty() {
            return Err("Judul dan isi entri kamus kesehatan wajib diisi.".to_string());
        }
        let now = now_unix_i64();
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO medical_kb (title, keywords, content, source_domain, is_red_flag, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                title.trim(),
                keywords.trim(),
                content.trim(),
                source_domain.trim().to_ascii_lowercase(),
                if is_red_flag { 1 } else { 0 },
                now
            ],
        )
        .map_err(|e| format!("Gagal menambah entri kamus: {e}"))?;
        let id = conn.last_insert_rowid();
        Ok(MedicalKbRow {
            id,
            title: title.trim().to_string(),
            keywords: keywords.trim().to_string(),
            content: content.trim().to_string(),
            source_domain: source_domain.trim().to_ascii_lowercase(),
            is_red_flag,
            updated_at: now,
        })
    }

    pub fn delete_medical_kb(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute("DELETE FROM medical_kb WHERE id = ?1", params![id])
            .map_err(|e| format!("Gagal menghapus entri kamus: {e}"))?;
        Ok(())
    }

    pub fn list_whitelist(&self) -> Result<Vec<MedicalWhitelistRow>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        let mut stmt = conn
            .prepare("SELECT domain, label, enabled FROM medical_whitelist ORDER BY domain ASC")
            .map_err(|e| format!("Gagal query whitelist: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MedicalWhitelistRow {
                    domain: r.get(0)?,
                    label: r.get(1)?,
                    enabled: r.get::<_, i64>(2)? != 0,
                })
            })
            .map_err(|e| format!("Gagal membaca whitelist: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("Decode whitelist: {e}"))?);
        }
        Ok(out)
    }

    pub fn upsert_whitelist(&self, domain: &str, label: &str, enabled: bool) -> Result<(), String> {
        let d = domain
            .trim()
            .to_ascii_lowercase()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("")
            .to_string();
        if d.is_empty() || !d.contains('.') || d.contains(' ') {
            return Err("Nama domain whitelist tidak valid.".to_string());
        }
        let lbl = if label.trim().is_empty() { &d } else { label.trim() };
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "INSERT INTO medical_whitelist (domain, label, enabled) VALUES (?1, ?2, ?3)
             ON CONFLICT(domain) DO UPDATE SET label = excluded.label, enabled = excluded.enabled",
            params![d, lbl, if enabled { 1 } else { 0 }],
        )
        .map_err(|e| format!("Gagal menyimpan whitelist: {e}"))?;
        Ok(())
    }

    pub fn delete_whitelist(&self, domain: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock gagal".to_string())?;
        conn.execute(
            "DELETE FROM medical_whitelist WHERE domain = ?1",
            params![domain.trim().to_ascii_lowercase()],
        )
        .map_err(|e| format!("Gagal menghapus whitelist: {e}"))?;
        Ok(())
    }
}

pub fn sanitize_fts5_query(raw: &str) -> String {
    let stopwords = [
        "yang", "dan", "atau", "di", "ke", "dari", "saya", "aku", "ini", "itu", "apa", "bagaimana",
        "cara", "untuk", "dengan", "pada", "adalah", "bisa", "lagi", "tadi", "sudah", "belum",
        "tolong", "dong", "ya", "kah",
    ];
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() >= 3 && !stopwords.contains(&s.as_str()))
        .take(10)
        .map(|s| format!("\"{s}\""))
        .collect();
    tokens.join(" OR ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(tag: &str) -> (HallDb, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "bh_db_test_{}_{}_{}",
            tag,
            std::process::id(),
            now_unix_i64()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir temp");
        let path = dir.join("hall.db");
        let db = HallDb::open(path).expect("open db");
        (db, dir)
    }

    #[test]
    fn test_hard_free_only_lock_db_and_validation() {
        let (db, dir) = temp_db("free_lock");
        let paid_input = UpsertModelInput {
            id: "paid-test".to_string(),
            priority: Some(5),
            display_name: "Paid Model".to_string(),
            provider_name: "openai".to_string(),
            route_mode: "direct_openai".to_string(),
            base_url: Some("https://api.openai.com/v1".to_string()),
            model_id: "gpt-4o".to_string(),
            api_key: Some("sk-dummy".to_string()),
            clear_api_key: None,
            tier: "paid".to_string(),
            daily_token_cap: 1000,
            monthly_token_cap: 5000,
            enabled: true,
        };
        assert!(db.upsert_model(&paid_input).is_err());

        // Also ensure SQLite CHECK constraint itself rejects direct non-free inserts
        let raw_res = {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO ai_models (id, priority, display_name, provider_name, route_mode, base_url, model_id, api_key_enc, tier, daily_token_cap, monthly_token_cap, enabled, cooldown_until, last_error)
                 VALUES ('sql-paid', 9, 'SQL Paid', 'openai', '9router_go', '', 'gpt-4o', '', 'paid', 100, 1000, 1, 0, '')",
                [],
            )
        };
        assert!(raw_res.is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_secret_encryption_roundtrip() {
        let (db, dir) = temp_db("crypto");
        let secret = "gsk_example_secret_token_12345";
        let enc = db.encrypt_secret(secret).expect("encrypt");
        assert_ne!(enc, secret);
        assert!(!enc.contains("gsk_example"));
        let dec = db.decrypt_secret(&enc).expect("decrypt");
        assert_eq!(dec, secret);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_fts5_medical_search_and_sanitization() {
        let (db, dir) = temp_db("fts5");
        let hits = db
            .search_medical_fts("bagaimana cara mencegah dehidrasi: saat-olahraga?!", 3)
            .expect("fts search");
        assert!(!hits.is_empty());
        assert!(hits
            .iter()
            .any(|h| h.title.to_ascii_lowercase().contains("dehidrasi")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_bridge_apps_have_no_credential_columns() {
        let (db, dir) = temp_db("no_cred");
        let conn = db.conn.lock().unwrap();
        let mut stmt = conn.prepare("PRAGMA table_info(bridge_apps)").unwrap();
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .flatten()
            .collect();
        for forbidden in ["pin", "password", "token", "secret"] {
            assert!(!cols.iter().any(|c| c.contains(forbidden)));
        }
        drop(stmt);
        drop(conn);
        let _ = fs::remove_dir_all(&dir);
    }
}
