mod auth;
mod config;
mod discovery;
mod icons;
mod proxy;

use axum::{
    extract::{Path, Request, State},
    http::{header, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json,
    },
    routing::{any, get, post},
    Router,
};
use reqwest::Client;
use rust_embed::RustEmbed;
use serde::Deserialize;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;

use auth::{
    default_security_prompts, generate_token, hash_password, load_or_create_secrets,
    normalize_answer, verify_password, SecurityQA,
};
use config::{load_or_create_config, save_config, AppConfig};
use discovery::{
    control_mastermind_service, discover_all_apps, fetch_mastermind_manifest, gather_system_info,
    gather_system_stats,
};
use proxy::{proxy_handler, proxy_root_handler, AppState, CachedTelemetry};

#[derive(RustEmbed)]
#[folder = "frontend/dist"]
struct Assets;

#[derive(Deserialize)]
struct RawYamlPayload {
    yaml: String,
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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let version = include_str!("../VERSION").trim().to_string();
    let config_path = "config.yaml".to_string();
    let secrets_path = "secrets.json".to_string();
    let cfg = load_or_create_config(&config_path);
    let secrets = load_or_create_secrets(&secrets_path);

    let (listener, active_port) = bind_available_port(1001).await;
    tracing::info!("Bumiayu Hall v{} listening on http://0.0.0.0:{}", version, active_port);

    let http_client = Client::builder()
        .danger_accept_invalid_certs(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client");

    let state = AppState {
        config: Arc::new(RwLock::new(cfg)),
        secrets: Arc::new(RwLock::new(secrets)),
        cache: Arc::new(RwLock::new(CachedTelemetry::default())),
        icon_store: Arc::new(icons::IconStore::new("icon_cache")),
        config_path,
        active_port,
        version,
        http_client,
    };

    // Background Mastermind v2 Auto-Sync & Telemetry Cache (every 10s)
    let sync_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            interval.tick().await;
            let stats = gather_system_stats();
            let info = gather_system_info(sync_state.active_port, &sync_state.version);
            sync_mastermind_once(&sync_state).await;
            let mut cache = sync_state.cache.write().await;
            cache.stats = Some(stats);
            cache.info = Some(info);
        }
    });

    let app = Router::new()
        .route("/api/health", get(health_handler))
        .route("/api/system-info", get(system_info_handler))
        .route("/api/system-stats", get(system_stats_handler))
        .route("/api/v1/system/stats", get(system_stats_handler))
        .route("/api/v1/mobile/dashboard", get(mobile_dashboard_handler))
        .route("/api/v1/mobile/performance", get(mobile_performance_handler))
        .route("/api/v1/mobile/action", post(mobile_action_handler))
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
        .route("/api/server/action", post(server_action_handler))
        .route("/api/config", get(get_config_handler).put(update_config_handler))
        .route("/api/config/yaml", get(get_yaml_handler).put(update_yaml_handler))
        .route("/p/:slug", any(proxy_root_handler))
        .route("/p/:slug/", any(proxy_root_handler))
        .route("/p/:slug/*rest", any(proxy_handler))
        .fallback(static_handler)
        .layer(CorsLayer::permissive())
        .with_state(state);

    axum::serve(listener, app).await.expect("server error");
}

async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "version": state.version,
        "port": state.active_port
    }))
}

async fn system_info_handler(State(state): State<AppState>) -> impl IntoResponse {
    Json(gather_system_info(state.active_port, &state.version))
}

// TODO(mastermind-telemetry): Saat Mastermind v2 menyediakan endpoint telemetri sistem,
// migrasikan pembacaan CPU/RAM/suhu ke Mastermind API agar Bumiayu Hall tidak membaca host langsung.
async fn system_stats_handler() -> impl IntoResponse {
    Json(gather_system_stats())
}

async fn mobile_dashboard_handler(State(state): State<AppState>) -> impl IntoResponse {
    let cache = state.cache.read().await;
    let stats = cache.stats.clone().unwrap_or_else(gather_system_stats);
    let info = cache
        .info
        .clone()
        .unwrap_or_else(|| gather_system_info(state.active_port, &state.version));
    let cfg = state.config.read().await;

    let tiles: Vec<serde_json::Value> = cfg
        .tiles
        .iter()
        .map(|t| {
            let mm_app = cache.mastermind_apps.get(&t.slug);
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
                let live = cache.tile_health.get(&t.slug).copied().unwrap_or(true);
                (live, live, if live { "Live" } else { "Down" })
            };
            serde_json::json!({
                "id": t.id,
                "name": t.name,
                "slug": t.slug,
                "target_url": t.target_url,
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
            "status": if cache.mastermind_status.is_empty() { "token_missing" } else { &cache.mastermind_status },
            "last_error": cache.mastermind_last_error,
            "stale": cache.mastermind_stale,
        },
        "system_capsule": {
            "cpu_percent": stats.cpu_percent,
            "cpu_temp_c": stats.cpu_temp_c,
            "ram_percent": stats.ram_percent,
            "ram_used_mb": stats.ram_used_mb,
            "ram_total_mb": stats.ram_total_mb,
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
    let cache = state.cache.read().await;
    let stats = cache.stats.clone().unwrap_or_else(gather_system_stats);
    Json(serde_json::json!({
        "disks": stats.disks,
        "top_processes": stats.top_processes,
        "uptime_hours": stats.uptime_hours,
        "os_name": stats.os_name,
        "hostname": stats.hostname
    }))
}

#[derive(Deserialize)]
struct MobileActionPayload {
    action: String,
}

async fn mobile_action_handler(Json(payload): Json<MobileActionPayload>) -> impl IntoResponse {
    Json(serde_json::json!({
        "ok": true,
        "action": payload.action,
        "message": format!("Aksi '{}' dieksekusi", payload.action)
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
    admin_token: String,
}

#[derive(Deserialize)]
struct ServerActionPayload {
    action: String,
    root_password: String,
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
        Json(serde_json::json!({ "ok": true, "admin_token": sec.admin_session_token })).into_response()
    } else {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Sandi Admin salah" }))).into_response()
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
    let mut sec = state.secrets.write().await;
    let valid = match payload.role.as_str() {
        "admin" => verify_password(&payload.current_password, &sec.admin_hash),
        "root" => verify_password(&payload.current_password, &sec.root_hash),
        _ => return (StatusCode::BAD_REQUEST, "Role harus 'admin' atau 'root'").into_response(),
    };
    if !valid {
        return (StatusCode::UNAUTHORIZED, "Sandi lama salah").into_response();
    }
    let Ok(new_hash) = auth::hash_password(&payload.new_password) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Gagal mengenkripsi sandi").into_response();
    };
    if payload.role == "admin" {
        sec.admin_hash = new_hash;
    } else {
        sec.root_hash = new_hash;
    }
    if let Ok(json) = serde_json::to_string_pretty(&*sec) {
        let _ = std::fs::write("secrets.json", json);
    }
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
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Sandi Root salah" }))).into_response()
    }
}

#[derive(Deserialize)]
struct RecoveryQAInput {
    question: String,
    answer: String,
}

#[derive(Deserialize)]
struct RecoverySetupPayload {
    admin_token: String,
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
    Json(payload): Json<RecoverySetupPayload>,
) -> impl IntoResponse {
    let mut sec = state.secrets.write().await;
    if payload.admin_token != sec.admin_session_token {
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
            return (StatusCode::INTERNAL_SERVER_ERROR, "Gagal mengenkripsi jawaban")
                .into_response();
        };
        qas.push(SecurityQA {
            question: item.question.trim().to_string(),
            answer_hash,
        });
    }
    sec.security_questions = qas;
    if let Ok(json) = serde_json::to_string_pretty(&*sec) {
        let _ = std::fs::write("secrets.json", json);
    }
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
    if let Ok(json) = serde_json::to_string_pretty(&*sec) {
        let _ = std::fs::write("secrets.json", json);
    }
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

    let sync = fetch_mastermind_manifest(&api_url, &token, insecure_tls).await;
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
                        icon: app.icon.clone(),
                        icon_url: None,
                        color: "#0078D7".to_string(),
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

#[derive(Deserialize)]
struct RefreshIconsPayload {
    admin_token: String,
}

async fn refresh_icons_handler(
    State(state): State<AppState>,
    Json(payload): Json<RefreshIconsPayload>,
) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    if payload.admin_token != sec.admin_session_token {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    drop(sec);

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
    admin_token: String,
    mastermind_api_url: Option<String>,
    mastermind_bridge_token: Option<String>,
    mastermind_insecure_tls: Option<bool>,
}

async fn mastermind_test_handler(
    State(state): State<AppState>,
    Json(payload): Json<MastermindTestPayload>,
) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    if payload.admin_token != sec.admin_session_token {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    drop(sec);

    let cfg = state.config.read().await.clone();
    let url = payload.mastermind_api_url.unwrap_or(cfg.mastermind_api_url);
    let token = match payload.mastermind_bridge_token {
        Some(t) if t != "***" => t,
        _ => cfg.mastermind_bridge_token,
    };
    let insecure = payload.mastermind_insecure_tls.unwrap_or(cfg.mastermind_insecure_tls);
    let res = fetch_mastermind_manifest(&url, &token, insecure).await;
    Json(res).into_response()
}

async fn service_toggle_handler(
    State(state): State<AppState>,
    Json(payload): Json<ServiceTogglePayload>,
) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    if payload.admin_token != sec.admin_session_token {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    drop(sec);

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

async fn server_action_handler(
    State(state): State<AppState>,
    Json(payload): Json<ServerActionPayload>,
) -> impl IntoResponse {
    let sec = state.secrets.read().await;
    if !verify_password(&payload.root_password, &sec.root_hash) {
        return (StatusCode::UNAUTHORIZED, "Sandi Root salah").into_response();
    }
    Json(serde_json::json!({ "ok": true, "action": payload.action, "message": format!("Aksi '{}' diterima", payload.action) })).into_response()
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
        for tile in cfg.tiles.drain(..) {
            let live = if mm_slugs.contains(&tile.slug) {
                true
            } else {
                state
                    .http_client
                    .head(&tile.target_url)
                    .timeout(std::time::Duration::from_millis(400))
                    .send()
                    .await
                    .is_ok()
            };
            if is_legacy_dummy_tile(&tile) && !mm_slugs.contains(&tile.slug) && !live {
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
                    icon: app.icon,
                    icon_url: None,
                    color: "#0ea5e9".to_string(),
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
    Json(mut new_cfg): Json<AppConfig>,
) -> impl IntoResponse {
    {
        let existing = state.config.read().await;
        if new_cfg.mastermind_bridge_token == "***" {
            new_cfg.mastermind_bridge_token = existing.mastermind_bridge_token.clone();
        }
    }
    if let Err(e) = save_config(&state.config_path, &new_cfg) {
        return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
    }
    {
        let mut cfg = state.config.write().await;
        *cfg = new_cfg;
    }
    sync_mastermind_once(&state).await;
    StatusCode::OK.into_response()
}

async fn get_yaml_handler(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = state.config.read().await;
    match serde_yaml::to_string(&*cfg) {
        Ok(yaml) => (StatusCode::OK, yaml).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn update_yaml_handler(
    State(state): State<AppState>,
    Json(payload): Json<RawYamlPayload>,
) -> impl IntoResponse {
    match serde_yaml::from_str::<AppConfig>(&payload.yaml) {
        Ok(new_cfg) => {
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

async fn static_handler(State(state): State<AppState>, req: Request) -> impl IntoResponse {
    let path = req.uri().path().trim_start_matches('/').to_string();
    let file_path = if path.is_empty() { "index.html" } else { path.as_str() };

    if matches!(*req.method(), Method::GET | Method::HEAD) {
        if let Some(content) = Assets::get(file_path) {
            let mime = mime_guess::from_path(file_path).first_or_octet_stream();
            return ([(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response();
        }
    }

    if let Some(resp) = proxy::proxy_referer_fallback(state, req).await {
        return resp;
    }

    match Assets::get("index.html") {
        Some(content) => ([(header::CONTENT_TYPE, "text/html")], content.data).into_response(),
        None => (StatusCode::NOT_FOUND, "Frontend not built yet").into_response(),
    }
}
