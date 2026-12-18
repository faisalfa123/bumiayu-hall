mod auth;
mod config;
mod discovery;
mod icons;
mod state;

use axum::{
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json,
    },
    routing::{get, post},
    Router,
};
use reqwest::Client;
use rust_embed::RustEmbed;
use serde::Deserialize;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;

use auth::{
    default_security_prompts, generate_token, hash_password, load_or_create_secrets,
    normalize_answer, save_secrets, verify_password, SecurityQA,
};
use config::{load_or_create_config, save_config, AppConfig};
use discovery::{
    control_mastermind_service, discover_all_apps, gather_system_info, gather_system_stats,
    probe_tile_health, SystemMonitor,
};
use state::{AppState, CachedTelemetry, TelemetrySample};

#[derive(RustEmbed)]
#[folder = "frontend/dist"]
struct Assets;

#[derive(Deserialize)]
struct RawYamlPayload {
    yaml: String,
}

#[derive(Deserialize)]
struct SystemInfoQuery {
    refresh: Option<u8>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn extract_admin_token(headers: &HeaderMap, body_token: Option<&str>) -> Option<String> {
    if let Some(hdr_tok) = headers
        .get("x-admin-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(hdr_tok.to_string());
    }
    body_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

async fn is_valid_admin(state: &AppState, headers: &HeaderMap, body_token: Option<&str>) -> bool {
    let Some(token) = extract_admin_token(headers, body_token) else {
        return false;
    };
    let sec = state.secrets.read().await;
    !sec.admin_session_token.is_empty() && token == sec.admin_session_token
}

async fn bind_available_port(start_port: u16) -> (TcpListener, u16) {
    let mut port = start_port;
    loop {
        let addr = SocketAddr::from(([0, 0, 0, 0], port));
        match TcpListener::bind(addr).await {
            Ok(listener) => return (listener, port),
            Err(_) => {
                tracing::warn!("Port {} already in use, trying {}...", port, port + 1);
                port = port.saturating_add(1);
            }
        }
    }
}

pub fn build_app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health_handler))
        .route("/api/system-info", get(system_info_handler))
        .route("/api/system-stats", get(system_stats_handler))
        .route("/api/v1/system/stats", get(system_stats_handler))
        .route("/api/v1/mobile/dashboard", get(mobile_dashboard_handler))
        .route("/api/v1/mobile/performance", get(mobile_performance_handler))
        .route("/api/cache/clear", post(cache_clear_handler))
        .route("/api/v1/events", get(events_sse_handler))
        .route("/api/v1/mastermind/test", post(mastermind_test_handler))
        .route("/api/apps/:slug/icon", get(app_icon_handler))
        .route("/api/apps/icons/refresh", post(refresh_icons_handler))
        .route("/api/discover", get(discover_handler))
        .route("/api/discover/sync", post(sync_discover_handler))
        .route("/api/device/register", post(register_device_handler))
        .route("/api/auth/admin", post(admin_login_handler))
        .route("/api/auth/root", post(root_verify_handler))
        .route("/api/auth/change-password", post(change_password_handler))
        .route("/api/auth/recovery-questions", get(recovery_questions_handler))
        .route("/api/auth/recovery-setup", post(recovery_setup_handler))
        .route("/api/auth/reset-admin", post(reset_admin_handler))
        .route("/api/service/toggle", post(service_toggle_handler))
        .route("/api/config", get(get_config_handler).put(update_config_handler))
        .route("/api/config/yaml", get(get_yaml_handler).put(update_yaml_handler))
        .fallback(static_handler)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let version = include_str!("../VERSION").trim().to_string();
    let config_path = "config.yaml".to_string();
    let secrets_path = "secrets.json".to_string();
    let cfg = load_or_create_config(&config_path);
    let secrets = load_or_create_secrets(&secrets_path);

    let (listener, active_port) = bind_available_port(1001).await;
    tracing::info!(
        "Bumiayu Hall v{} listening on http://0.0.0.0:{}",
        version,
        active_port
    );

    let http_client = Client::builder()
        .danger_accept_invalid_certs(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client");

    let initial_info = gather_system_info(active_port, &version);
    let mut initial_cache = CachedTelemetry::default();
    initial_cache.info = Some(initial_info);

    let state = AppState {
        config: Arc::new(RwLock::new(cfg)),
        secrets: Arc::new(RwLock::new(secrets)),
        cache: Arc::new(RwLock::new(initial_cache)),
        icon_store: Arc::new(icons::IconStore::new("icon_cache")),
        config_path,
        secrets_path,
        active_port,
        version,
        http_client,
    };

    // Background Mastermind v2 Auto-Sync, Stateful SystemMonitor & History Ring Buffer (every 10s)
    let sync_state = state.clone();
    tokio::spawn(async move {
        let mut monitor = SystemMonitor::new();
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            interval.tick().await;
            let stats = monitor.sample();
            sync_mastermind_once(&sync_state).await;

            let non_mm_tiles: Vec<(String, String)> = {
                let cache = sync_state.cache.read().await;
                let cfg = sync_state.config.read().await;
                cfg.tiles
                    .iter()
                    .filter(|t| !cache.mastermind_apps.contains_key(&t.slug))
                    .map(|t| (t.slug.clone(), t.target_url.clone()))
                    .collect()
            };

            let probe_results = futures_util::future::join_all(non_mm_tiles.into_iter().map(
                |(slug, url)| async move {
                    let ok = probe_tile_health(&url).await;
                    (slug, ok)
                },
            ))
            .await;

            let sample = TelemetrySample {
                ts_unix: now_unix(),
                cpu_percent: stats.cpu_percent,
                cpu_temp_c: stats.cpu_temp_c,
                ram_percent: stats.ram_percent,
            };

            let mut cache = sync_state.cache.write().await;
            cache.stats = Some(stats);
            cache.history.record(sample);
            for (slug, ok) in probe_results {
                cache.tile_health.insert(slug, ok);
            }
        }
    });

    let app = build_app(state);
    axum::serve(listener, app).await.expect("server error");
}

async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "version": state.version,
        "port": state.active_port
    }))
}

async fn system_info_handler(
    State(state): State<AppState>,
    Query(query): Query<SystemInfoQuery>,
) -> impl IntoResponse {
    if query.refresh == Some(1) {
        let info = gather_system_info(state.active_port, &state.version);
        let mut cache = state.cache.write().await;
        cache.info = Some(info.clone());
        return Json(info);
    }
    let cached = {
        let cache = state.cache.read().await;
        cache.info.clone()
    };
    if let Some(info) = cached {
        Json(info)
    } else {
        let info = gather_system_info(state.active_port, &state.version);
        let mut cache = state.cache.write().await;
        cache.info = Some(info.clone());
        Json(info)
    }
}

async fn system_stats_handler(State(state): State<AppState>) -> impl IntoResponse {
    let cached = {
        let cache = state.cache.read().await;
        cache.stats.clone()
    };
    Json(cached.unwrap_or_else(gather_system_stats))
}

async fn mobile_dashboard_handler(State(state): State<AppState>) -> impl IntoResponse {
    let (stats, info, mm_status, mm_last_error, mm_stale, mm_apps, tile_health) = {
        let cache = state.cache.read().await;
        (
            cache.stats.clone().unwrap_or_else(gather_system_stats),
            cache
                .info
                .clone()
                .unwrap_or_else(|| gather_system_info(state.active_port, &state.version)),
            cache.mastermind_status.clone(),
            cache.mastermind_last_error.clone(),
            cache.mastermind_stale,
            cache.mastermind_apps.clone(),
            cache.tile_health.clone(),
        )
    };
    let cfg = state.config.read().await;

    let tiles: Vec<serde_json::Value> = cfg
        .tiles
        .iter()
        .map(|t| {
            let mm_app = mm_apps.get(&t.slug);
            let (running, healthy, status_str) = if let Some(app) = mm_app {
                let s = if app.running && app.healthy {
                    "Live"
                } else if app.running {
                    "Unhealthy"
                } else {
                    "Stopped"
                };
                (app.running, app.healthy, s)
            } else if t.category == "Mastermind v2" || t.category == "Mastermind API" {
                (false, false, "Offline")
            } else {
                let live = tile_health.get(&t.slug).copied().unwrap_or(true);
                (live, live, if live { "Live" } else { "Down" })
            };
            serde_json::json!({
                "id": t.id,
                "name": t.name,
                "slug": t.slug,
                "target_url": t.target_url,
                "public_url": t.public_url,
                "icon": t.icon,
                "icon_url": t.icon_url,
                "color": t.color,
                "size": t.size,
                "category": t.category,
                "status": status_str,
                "running": running,
                "healthy": healthy,
                "mastermind_managed": mm_app.is_some()
            })
        })
        .collect();

    Json(serde_json::json!({
        "mastermind": {
            "status": if mm_status.is_empty() { "token_missing" } else { &mm_status },
            "last_error": mm_last_error,
            "stale": mm_stale,
        },
        "reverse_proxy": cfg.reverse_proxy,
        "system_capsule": {
            "cpu_percent": stats.cpu_percent,
            "cpu_temp_c": stats.cpu_temp_c,
            "cpu_cores": stats.cpu_cores,
            "ram_percent": stats.ram_percent,
            "ram_used_mb": stats.ram_used_mb,
            "ram_total_mb": stats.ram_total_mb,
            "load_avg_1": stats.load_avg_1,
            "load_avg_5": stats.load_avg_5,
            "tailscale_ip": info.tailscale_ip,
            "lan_ip": info.lan_ip,
            "interfaces": stats.interfaces,
            "uptime_hours": stats.uptime_hours,
            "hostname": stats.hostname,
            "active_port": info.active_port,
            "version": info.version,
        },
        "application_tiles": tiles
    }))
}

async fn mobile_performance_handler(State(state): State<AppState>) -> impl IntoResponse {
    let (stats, history) = {
        let cache = state.cache.read().await;
        (
            cache.stats.clone().unwrap_or_else(gather_system_stats),
            cache.history.to_json_map(),
        )
    };
    Json(serde_json::json!({
        "disks": stats.disks,
        "top_processes": stats.top_processes,
        "uptime_hours": stats.uptime_hours,
        "os_name": stats.os_name,
        "hostname": stats.hostname,
        "cpu_percent": stats.cpu_percent,
        "cpu_temp_c": stats.cpu_temp_c,
        "cpu_cores": stats.cpu_cores,
        "ram_used_mb": stats.ram_used_mb,
        "ram_total_mb": stats.ram_total_mb,
        "ram_percent": stats.ram_percent,
        "load_avg_1": stats.load_avg_1,
        "load_avg_5": stats.load_avg_5,
        "history": history
    }))
}

async fn cache_clear_handler(State(state): State<AppState>) -> impl IntoResponse {
    state.icon_store.clear_all().await;
    let info = gather_system_info(state.active_port, &state.version);
    {
        let mut cache = state.cache.write().await;
        cache.info = Some(info);
    }
    Json(serde_json::json!({
        "ok": true,
        "message": "Cache dibersihkan"
    }))
}

#[derive(Deserialize)]
struct PasswordPayload {
    password: String,
}

#[derive(Deserialize)]
struct ServiceTogglePayload {
    slug: String,
    enable: bool,
    #[serde(default)]
    admin_token: Option<String>,
}

async fn register_device_handler() -> impl IntoResponse {
    Json(serde_json::json!({ "device_token": generate_token() }))
}

async fn admin_login_handler(
    State(state): State<AppState>,
    Json(payload): Json<PasswordPayload>,
) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    if verify_password(&payload.password, &sec.admin_hash) {
        Json(serde_json::json!({ "ok": true, "admin_token": sec.admin_session_token }))
            .into_response()
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Sandi Admin salah" })),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
struct ChangePasswordPayload {
    role: String,
    current_password: String,
    new_password: String,
}

async fn change_password_handler(
    State(state): State<AppState>,
    Json(payload): Json<ChangePasswordPayload>,
) -> impl IntoResponse {
    if payload.new_password.trim().len() < 4 {
        return (StatusCode::BAD_REQUEST, "Sandi baru minimal 4 karakter").into_response();
    }
    let mut sec = state.secrets.write().await;
    let valid = match payload.role.as_str() {
        "admin" => verify_password(&payload.current_password, &sec.admin_hash),
        "root" => verify_password(&payload.current_password, &sec.root_hash),
        _ => return (StatusCode::BAD_REQUEST, "Role harus 'admin' atau 'root'").into_response(),
    };
    if !valid {
        return (StatusCode::UNAUTHORIZED, "Sandi lama salah").into_response();
    }
    let Ok(new_hash) = hash_password(payload.new_password.trim()) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Gagal mengenkripsi sandi",
        )
            .into_response();
    };
    if payload.role == "admin" {
        sec.admin_hash = new_hash;
    } else {
        sec.root_hash = new_hash;
    }
    let _ = save_secrets(&state.secrets_path, &sec);
    Json(serde_json::json!({ "ok": true, "message": format!("Sandi {} berhasil diubah", payload.role) })).into_response()
}

async fn root_verify_handler(
    State(state): State<AppState>,
    Json(payload): Json<PasswordPayload>,
) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    if verify_password(&payload.password, &sec.root_hash) {
        Json(serde_json::json!({ "ok": true })).into_response()
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Sandi Root salah" })),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
struct RecoveryQAInput {
    question: String,
    answer: String,
}

#[derive(Deserialize)]
struct RecoverySetupPayload {
    #[serde(default)]
    admin_token: Option<String>,
    items: Vec<RecoveryQAInput>,
}

#[derive(Deserialize)]
struct ResetAdminPayload {
    answers: [String; 3],
    new_password: String,
}

async fn recovery_questions_handler(State(state): State<AppState>) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    let configured = sec.security_questions.len() == 3;
    let questions: Vec<String> = if configured {
        sec.security_questions
            .iter()
            .map(|qa| qa.question.clone())
            .collect()
    } else {
        default_security_prompts()
    };
    Json(serde_json::json!({
        "configured": configured,
        "questions": questions
    }))
}

async fn recovery_setup_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<RecoverySetupPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, payload.admin_token.as_deref()).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    if payload.items.len() != 3
        || payload
            .items
            .iter()
            .any(|i| i.question.trim().is_empty() || i.answer.trim().is_empty())
    {
        return (
            StatusCode::BAD_REQUEST,
            "Harus mengisi tepat 3 pertanyaan dan 3 jawaban yang tidak kosong",
        )
            .into_response();
    }
    let mut qas = Vec::with_capacity(3);
    for item in payload.items {
        let Ok(answer_hash) = hash_password(&normalize_answer(&item.answer)) else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Gagal mengenkripsi jawaban",
            )
                .into_response();
        };
        qas.push(SecurityQA {
            question: item.question.trim().to_string(),
            answer_hash,
        });
    }
    let mut sec = state.secrets.write().await;
    sec.security_questions = qas;
    let _ = save_secrets(&state.secrets_path, &sec);
    Json(serde_json::json!({ "ok": true, "message": "3 pertanyaan verifikasi berhasil disimpan" }))
        .into_response()
}

async fn reset_admin_handler(
    State(state): State<AppState>,
    Json(payload): Json<ResetAdminPayload>,
) -> impl IntoResponse {
    let mut sec = state.secrets.write().await;
    if sec.security_questions.len() != 3 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Pertanyaan verifikasi belum diatur oleh Admin" })),
        )
            .into_response();
    }
    if payload.new_password.trim().len() < 4 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Sandi baru minimal 4 karakter" })),
        )
            .into_response();
    }
    let all_match = sec
        .security_questions
        .iter()
        .zip(payload.answers.iter())
        .all(|(qa, ans)| verify_password(&normalize_answer(ans), &qa.answer_hash));

    if !all_match {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "ok": false, "error": "Jawaban verifikasi tidak cocok" })),
        )
            .into_response();
    }
    let Ok(new_hash) = hash_password(payload.new_password.trim()) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "error": "Gagal mengenkripsi sandi" })),
        )
            .into_response();
    };
    sec.admin_hash = new_hash;
    sec.admin_session_token = generate_token();
    let _ = save_secrets(&state.secrets_path, &sec);
    Json(serde_json::json!({ "ok": true, "message": "Sandi Admin berhasil direset" }))
        .into_response()
}

async fn sync_mastermind_once(state: &AppState) {
    let (api_url, token, insecure_tls) = {
        let cfg = state.config.read().await;
        (
            cfg.mastermind_api_url.clone(),
            cfg.mastermind_bridge_token.clone(),
            cfg.mastermind_insecure_tls,
        )
    };

    let sync = discovery::fetch_mastermind_manifest(&api_url, &token, insecure_tls).await;
    if sync.connection_status == "connected" {
        let mut mm_map = std::collections::HashMap::new();
        let tiles_snapshot = {
            let mut cfg = state.config.write().await;
            let mut changed = false;
            for app in &sync.apps {
                mm_map.insert(app.slug.clone(), app.clone());
                let exists = cfg
                    .tiles
                    .iter()
                    .any(|t| t.slug == app.slug || t.target_url == app.target_url);
                if !exists {
                    cfg.tiles.push(config::TileItem {
                        id: format!("{}-auto", app.slug),
                        name: app.name.clone(),
                        slug: app.slug.clone(),
                        target_url: app.target_url.clone(),
                        public_url: None,
                        icon: app.icon.clone(),
                        icon_url: None,
                        color: "#076453".to_string(),
                        size: config::TileSize::Medium,
                        category: app.source.clone(),
                    });
                    changed = true;
                }
            }
            if changed {
                let _ = save_config(&state.config_path, &cfg);
            }
            cfg.tiles.clone()
        };
        {
            let mut cache = state.cache.write().await;
            cache.mastermind_apps = mm_map;
            cache.mastermind_status = sync.connection_status;
            cache.mastermind_last_error = None;
            cache.mastermind_stale = false;
        }
        state
            .icon_store
            .prefetch_missing(&tiles_snapshot, insecure_tls)
            .await;
    } else {
        if let Some(ref err) = sync.last_error {
            tracing::warn!("Mastermind sync warning ({}): {}", sync.connection_status, err);
        }
        let mut cache = state.cache.write().await;
        cache.mastermind_status = sync.connection_status;
        cache.mastermind_last_error = sync.last_error;
        cache.mastermind_stale = !cache.mastermind_apps.is_empty();
    }
}

async fn app_icon_handler(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    let (target_url, insecure_tls) = {
        let cfg = state.config.read().await;
        let Some(tile) = cfg.tiles.iter().find(|t| t.slug == slug) else {
            return (
                StatusCode::NOT_FOUND,
                [(header::CACHE_CONTROL, "no-cache")],
                Vec::<u8>::new(),
            )
                .into_response();
        };
        (tile.target_url.clone(), cfg.mastermind_insecure_tls)
    };

    match state
        .icon_store
        .get_or_fetch(&slug, &target_url, insecure_tls, false)
        .await
    {
        Some(icon) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, icon.content_type),
                (
                    header::CONTENT_SECURITY_POLICY,
                    "default-src 'none'; img-src data:; style-src 'unsafe-inline'".to_string(),
                ),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
                (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
            ],
            icon.bytes,
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            [(header::CACHE_CONTROL, "no-cache")],
            Vec::<u8>::new(),
        )
            .into_response(),
    }
}

async fn refresh_icons_handler(State(state): State<AppState>) -> impl IntoResponse {
    state.icon_store.clear_all().await;

    let (tiles, insecure_tls) = {
        let cfg = state.config.read().await;
        (cfg.tiles.clone(), cfg.mastermind_insecure_tls)
    };
    let total = tiles.len();
    let results = futures_util::future::join_all(tiles.into_iter().map(|t| {
        let store = state.icon_store.clone();
        async move {
            store
                .get_or_fetch(&t.slug, &t.target_url, insecure_tls, true)
                .await
                .is_some()
        }
    }))
    .await;
    let refreshed = results.into_iter().filter(|ok| *ok).count();

    Json(serde_json::json!({
        "ok": true,
        "refreshed": refreshed,
        "total": total
    }))
    .into_response()
}

async fn events_sse_handler(
    State(state): State<AppState>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let stream = futures_util::stream::unfold(state, |state| async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let payload = {
            let cache = state.cache.read().await;
            serde_json::json!({
                "status": if cache.mastermind_status.is_empty() { "token_missing" } else { &cache.mastermind_status },
                "last_error": cache.mastermind_last_error,
                "stale": cache.mastermind_stale,
                "apps": cache.mastermind_apps,
            })
        };
        let ev = Ok(Event::default().event("status").data(payload.to_string()));
        Some((ev, state))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[derive(Deserialize)]
struct MastermindTestPayload {
    #[serde(default)]
    admin_token: Option<String>,
    mastermind_api_url: Option<String>,
    mastermind_bridge_token: Option<String>,
    mastermind_insecure_tls: Option<bool>,
}

async fn mastermind_test_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<MastermindTestPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, payload.admin_token.as_deref()).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }

    let cfg = state.config.read().await.clone();
    let url = payload.mastermind_api_url.unwrap_or(cfg.mastermind_api_url);
    let token = match payload.mastermind_bridge_token {
        Some(t) if t != "***" => t,
        _ => cfg.mastermind_bridge_token,
    };
    let insecure = payload
        .mastermind_insecure_tls
        .unwrap_or(cfg.mastermind_insecure_tls);
    let res = discovery::fetch_mastermind_manifest(&url, &token, insecure).await;
    Json(res).into_response()
}

async fn service_toggle_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ServiceTogglePayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, payload.admin_token.as_deref()).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }

    let action = if payload.enable { "start" } else { "stop" };
    let (api_url, token, insecure_tls) = {
        let cfg = state.config.read().await;
        (
            cfg.mastermind_api_url.clone(),
            cfg.mastermind_bridge_token.clone(),
            cfg.mastermind_insecure_tls,
        )
    };

    match control_mastermind_service(&api_url, &token, insecure_tls, &payload.slug, action).await {
        Ok(msg) => {
            sync_mastermind_once(&state).await;
            Json(serde_json::json!({
                "ok": true,
                "slug": payload.slug,
                "enabled": payload.enable,
                "message": msg
            }))
            .into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "ok": false, "error": e })),
        )
            .into_response(),
    }
}

async fn discover_handler(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = state.config.read().await.clone();
    Json(
        discover_all_apps(
            &state.http_client,
            &cfg.mastermind_api_url,
            &cfg.mastermind_bridge_token,
            cfg.mastermind_insecure_tls,
            cfg.enable_local_port_scan,
            state.active_port,
        )
        .await,
    )
}

fn is_legacy_dummy_tile(tile: &config::TileItem) -> bool {
    matches!(
        tile.id.as_str(),
        "mastermind-core" | "portainer" | "adguard" | "jellyfin"
    ) || (tile.slug == "cockpit" && tile.category == "Local Port Scan")
}

async fn sync_discover_handler(State(state): State<AppState>) -> impl IntoResponse {
    sync_mastermind_once(&state).await;

    let cfg_snapshot = state.config.read().await.clone();
    let discovered = discover_all_apps(
        &state.http_client,
        &cfg_snapshot.mastermind_api_url,
        &cfg_snapshot.mastermind_bridge_token,
        cfg_snapshot.mastermind_insecure_tls,
        cfg_snapshot.enable_local_port_scan,
        state.active_port,
    )
    .await;

    let mm_slugs: std::collections::HashSet<String> = {
        let cache = state.cache.read().await;
        cache.mastermind_apps.keys().cloned().collect()
    };

    let mut health_map = std::collections::HashMap::new();
    let mut updated_cfg = {
        let mut cfg = state.config.write().await;

        let mut kept_tiles = Vec::with_capacity(cfg.tiles.len());
        let old_tiles = std::mem::take(&mut cfg.tiles);
        let probes = futures_util::future::join_all(old_tiles.into_iter().map(|tile| {
            let in_mm = mm_slugs.contains(&tile.slug);
            async move {
                let live = if in_mm {
                    true
                } else {
                    probe_tile_health(&tile.target_url).await
                };
                (tile, in_mm, live)
            }
        }))
        .await;

        for (tile, in_mm, live) in probes {
            if is_legacy_dummy_tile(&tile) && !in_mm && !live {
                continue;
            }
            health_map.insert(tile.slug.clone(), live);
            kept_tiles.push(tile);
        }
        cfg.tiles = kept_tiles;

        for app in discovered {
            let exists = cfg
                .tiles
                .iter()
                .any(|t| t.slug == app.slug || t.target_url == app.target_url);
            if !exists {
                health_map.insert(app.slug.clone(), app.running);
                cfg.tiles.push(config::TileItem {
                    id: format!("{}-auto", app.slug),
                    name: app.name,
                    slug: app.slug,
                    target_url: app.target_url,
                    public_url: None,
                    icon: app.icon,
                    icon_url: None,
                    color: "#076453".to_string(),
                    size: config::TileSize::Medium,
                    category: app.source,
                });
            }
        }
        let _ = save_config(&state.config_path, &cfg);
        cfg.clone()
    };

    {
        let mut cache = state.cache.write().await;
        cache.tile_health = health_map;
    }

    state
        .icon_store
        .prefetch_missing(&updated_cfg.tiles, updated_cfg.mastermind_insecure_tls)
        .await;

    if !updated_cfg.mastermind_bridge_token.is_empty() {
        updated_cfg.mastermind_bridge_token = "***".to_string();
    }

    Json(updated_cfg)
}

async fn get_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut cfg = state.config.read().await.clone();
    if !cfg.mastermind_bridge_token.is_empty() {
        cfg.mastermind_bridge_token = "***".to_string();
    }
    Json(cfg)
}

async fn update_config_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut new_cfg): Json<AppConfig>,
) -> impl IntoResponse {
    let admin_ok = is_valid_admin(&state, &headers, None).await;
    let existing = state.config.read().await.clone();

    let mm_changed = new_cfg.mastermind_api_url != existing.mastermind_api_url
        || (new_cfg.mastermind_bridge_token != "***"
            && new_cfg.mastermind_bridge_token != existing.mastermind_bridge_token)
        || new_cfg.mastermind_insecure_tls != existing.mastermind_insecure_tls
        || new_cfg.enable_local_port_scan != existing.enable_local_port_scan;

    if !admin_ok {
        new_cfg.mastermind_api_url = existing.mastermind_api_url.clone();
        new_cfg.mastermind_bridge_token = existing.mastermind_bridge_token.clone();
        new_cfg.mastermind_insecure_tls = existing.mastermind_insecure_tls;
        new_cfg.enable_local_port_scan = existing.enable_local_port_scan;
    } else if new_cfg.mastermind_bridge_token == "***" {
        new_cfg.mastermind_bridge_token = existing.mastermind_bridge_token.clone();
    }

    if let Err(e) = save_config(&state.config_path, &new_cfg) {
        return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
    }
    {
        let mut cfg = state.config.write().await;
        *cfg = new_cfg;
    }
    if admin_ok && mm_changed {
        sync_mastermind_once(&state).await;
    }
    StatusCode::OK.into_response()
}

async fn get_yaml_handler(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let mut cfg = state.config.read().await.clone();
    if !cfg.mastermind_bridge_token.is_empty() {
        cfg.mastermind_bridge_token = "***".to_string();
    }
    match serde_yaml::to_string(&cfg) {
        Ok(yaml) => (StatusCode::OK, yaml).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn update_yaml_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<RawYamlPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    match serde_yaml::from_str::<AppConfig>(&payload.yaml) {
        Ok(mut new_cfg) => {
            if new_cfg.mastermind_bridge_token == "***" {
                let existing = state.config.read().await;
                new_cfg.mastermind_bridge_token = existing.mastermind_bridge_token.clone();
            }
            if let Err(e) = save_config(&state.config_path, &new_cfg) {
                return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
            }
            let mut cfg = state.config.write().await;
            *cfg = new_cfg;
            StatusCode::OK.into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, format!("Invalid YAML: {}", e)).into_response(),
    }
}

async fn static_handler(req: Request) -> impl IntoResponse {
    let path = req.uri().path().trim_start_matches('/').to_string();
    let file_path = if path.is_empty() {
        "index.html"
    } else {
        path.as_str()
    };

    if matches!(*req.method(), Method::GET | Method::HEAD) {
        if let Some(content) = Assets::get(file_path) {
            let mime = mime_guess::from_path(file_path).first_or_octet_stream();
            return ([(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response();
        }
    }

    match Assets::get("index.html") {
        Some(content) => ([(header::CONTENT_TYPE, "text/html")], content.data).into_response(),
        None => (StatusCode::NOT_FOUND, "Frontend not built yet").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SecretsConfig;
    use crate::config::TileItem;

    async fn spawn_test_server() -> (String, String, Arc<RwLock<AppConfig>>) {
        let dir = std::env::temp_dir().join(format!("bh_test_{}", generate_token()));
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.join("config.yaml").to_string_lossy().to_string();
        let secrets_path = dir.join("secrets.json").to_string_lossy().to_string();
        let icon_dir = dir.join("icon_cache");

        let mut cfg = AppConfig::default();
        cfg.mastermind_api_url = "https://127.0.0.1:9443".to_string();
        cfg.mastermind_bridge_token = "super-secret-mm-token".to_string();
        save_config(&config_path, &cfg).unwrap();

        let admin_token = "test-admin-session-token".to_string();
        let secrets = SecretsConfig {
            admin_hash: hash_password("admin123").unwrap(),
            root_hash: hash_password("root123").unwrap(),
            admin_session_token: admin_token.clone(),
            security_questions: Vec::new(),
        };
        save_secrets(&secrets_path, &secrets).unwrap();

        let mut cache = CachedTelemetry::default();
        cache.history.record(TelemetrySample {
            ts_unix: 1_700_000_000,
            cpu_percent: 15.0,
            cpu_temp_c: Some(46.5),
            ram_percent: 42.0,
        });

        let cfg_arc = Arc::new(RwLock::new(cfg));
        let state = AppState {
            config: cfg_arc.clone(),
            secrets: Arc::new(RwLock::new(secrets)),
            cache: Arc::new(RwLock::new(cache)),
            icon_store: Arc::new(icons::IconStore::new(icon_dir)),
            config_path,
            secrets_path,
            active_port: 1001,
            version: "0.11.00".to_string(),
            http_client: Client::new(),
        };

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = build_app(state);
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{}", addr), admin_token, cfg_arc)
    }

    #[tokio::test]
    async fn test_yaml_endpoints_require_admin_and_mask_token() {
        let (base, admin_token, _) = spawn_test_server().await;
        let client = Client::new();

        // Unauthenticated YAML GET -> 401
        let unauth_get = client
            .get(format!("{}/api/config/yaml", base))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth_get.status(), reqwest::StatusCode::UNAUTHORIZED);

        // Unauthenticated YAML PUT -> 401
        let unauth_put = client
            .put(format!("{}/api/config/yaml", base))
            .json(&serde_json::json!({ "yaml": "title: Hacked\naccent_color: '#000'\ntiles: []" }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth_put.status(), reqwest::StatusCode::UNAUTHORIZED);

        // Authenticated YAML GET -> 200 with masked bridge token
        let auth_get = client
            .get(format!("{}/api/config/yaml", base))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap();
        assert_eq!(auth_get.status(), reqwest::StatusCode::OK);
        let body = auth_get.text().await.unwrap();
        assert!(!body.contains("super-secret-mm-token"));
        assert!(body.contains("***"));
    }

    #[tokio::test]
    async fn test_put_config_non_admin_protects_mastermind_fields() {
        let (base, _, cfg_arc) = spawn_test_server().await;
        let client = Client::new();

        let mut payload = cfg_arc.read().await.clone();
        payload.mastermind_api_url = "https://evil.example:9999".to_string();
        payload.mastermind_bridge_token = "stolen-override".to_string();
        payload.reverse_proxy.enabled = true;
        payload.reverse_proxy.base_domain = "home.lan".to_string();
        payload.tiles.push(TileItem {
            id: "senandung-1".to_string(),
            name: "Senandung".to_string(),
            slug: "senandung".to_string(),
            target_url: "http://127.0.0.1:4533".to_string(),
            public_url: None,
            icon: "globe".to_string(),
            icon_url: None,
            color: "#076453".to_string(),
            size: config::TileSize::Medium,
            category: "Server Home".to_string(),
        });

        let resp = client
            .put(format!("{}/api/config", base))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::OK);

        let saved = cfg_arc.read().await.clone();
        assert_eq!(saved.mastermind_api_url, "https://127.0.0.1:9443");
        assert_eq!(saved.mastermind_bridge_token, "super-secret-mm-token");
        assert!(saved.reverse_proxy.enabled);
        assert_eq!(saved.reverse_proxy.base_domain, "home.lan");
        assert_eq!(saved.tiles.len(), 1);
    }

    #[tokio::test]
    async fn test_performance_history_and_no_proxy_route() {
        let (base, _, _) = spawn_test_server().await;
        let client = Client::new();

        let perf_resp = client
            .get(format!("{}/api/v1/mobile/performance", base))
            .send()
            .await
            .unwrap();
        assert_eq!(perf_resp.status(), reqwest::StatusCode::OK);
        let perf_json: serde_json::Value = perf_resp.json().await.unwrap();
        assert!(perf_json["history"]["15m"].is_array());
        assert_eq!(perf_json["history"]["15m"].as_array().unwrap().len(), 1);
        assert!(perf_json["history"]["1j"].is_array());
        assert!(perf_json["history"]["24j"].is_array());
        assert!(perf_json["cpu_cores"].as_u64().unwrap() >= 1);
        assert!(perf_json["load_avg_1"].is_number());

        // /p/anything/ should fall through to static SPA (or 404 if frontend not built), never proxy 502
        let proxy_resp = client
            .get(format!("{}/p/senandung/", base))
            .send()
            .await
            .unwrap();
        assert_ne!(proxy_resp.status(), reqwest::StatusCode::BAD_GATEWAY);
    }
}
