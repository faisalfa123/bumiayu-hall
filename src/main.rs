mod ai_engine;
mod auth;
mod bridge;
mod catalog;
mod config;
mod db;
mod deps;
mod discovery;
mod icons;
mod manager;
mod privacy;
mod proxy_apply;
mod rag;
mod state;
mod tui;
mod v2_api;

use axum::{
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json,
    },
    routing::{delete, get, post},
    Router,
};
use reqwest::Client;
use rust_embed::RustEmbed;
use serde::Deserialize;
use std::collections::{BTreeMap, VecDeque};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, RwLock};
use tower_http::cors::CorsLayer;

use auth::{
    default_security_prompts, generate_token, hash_password, load_or_create_secrets,
    normalize_answer, save_secrets, verify_password, SecurityQA,
};
use config::{load_or_create_config, save_config, AppConfig};
use discovery::{
    discover_all_apps, gather_system_info, gather_system_stats, probe_tile_health, SystemMonitor,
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

pub(crate) async fn is_valid_admin(state: &AppState, headers: &HeaderMap, body_token: Option<&str>) -> bool {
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
        .route("/api/v2/catalog", get(v2_catalog_handler))
        .route("/api/v2/catalog/sync", post(v2_catalog_sync_handler))
        .route("/api/v2/catalog/custom", post(v2_add_custom_catalog_handler))
        .route(
            "/api/v2/catalog/custom/:slug",
            delete(v2_delete_custom_catalog_handler),
        )
        .route("/api/v2/apps/:slug/install", post(v2_install_app_handler))
        .route("/api/v2/apps/:slug/update", post(v2_update_app_handler))
        .route("/api/v2/apps/:slug/uninstall", post(v2_uninstall_app_handler))
        .route("/api/v2/apps/:slug/control", post(v2_control_app_handler))
        .route("/api/v2/apps/:slug/ensure-running", post(v2_api::ensure_app_running_handler))
        .route("/api/v2/deps/install", post(v2_install_dep_handler))
        .route("/api/v2/proxy/apply", post(v2_proxy_apply_handler))
        .route("/api/v2/system/self-update", post(v2_self_update_handler))
        // v2.2.00 Chat AI, Bridge, Zero-ID, RAG, Access & Smart Deps
        .route("/api/v2/chat/status", get(v2_api::chat_status_handler))
        .route("/api/v2/chat", post(v2_api::chat_handler))
        .route("/api/v2/bridge/drafts/:id/confirm", post(v2_api::confirm_draft_handler))
        .route("/api/v2/bridge/drafts/:id/cancel", post(v2_api::cancel_draft_handler))
        .route("/api/v2/bridge/profiles", get(v2_api::bridge_profiles_public_handler))
        .route(
            "/api/v2/bridge/profiles/:id/unlock",
            post(v2_api::bridge_profile_unlock_handler),
        )
        .route(
            "/api/v2/bridge/profiles/:id/meta",
            get(v2_api::bridge_profile_meta_handler),
        )
        .route("/api/v2/admin/ai/overview", get(v2_api::admin_ai_overview_handler))
        .route(
            "/api/v2/admin/ai/settings",
            axum::routing::put(v2_api::admin_update_ai_settings_handler),
        )
        .route(
            "/api/v2/admin/ai/test-connection",
            post(v2_api::admin_test_connection_handler),
        )
        .route(
            "/api/v2/admin/ai/apply-bind",
            post(v2_api::admin_apply_bind_handler),
        )
        .route(
            "/api/v2/admin/ai/models",
            post(v2_api::admin_upsert_model_handler),
        )
        .route(
            "/api/v2/admin/ai/models/:id",
            axum::routing::put(v2_api::admin_upsert_model_handler)
                .delete(v2_api::admin_delete_model_handler),
        )
        .route(
            "/api/v2/admin/ai/models/reorder",
            post(v2_api::admin_reorder_models_handler),
        )
        .route(
            "/api/v2/admin/ai/models/reset-cooldown",
            post(v2_api::admin_reset_cooldowns_handler),
        )
        .route(
            "/api/v2/admin/bridge/apps/:slug",
            axum::routing::put(v2_api::admin_update_bridge_app_handler),
        )
        .route(
            "/api/v2/admin/bridge/profiles",
            post(v2_api::admin_upsert_bridge_profile_handler),
        )
        .route(
            "/api/v2/admin/bridge/profiles/:id",
            axum::routing::put(v2_api::admin_update_bridge_profile_handler)
                .delete(v2_api::admin_delete_bridge_profile_handler),
        )
        .route(
            "/api/v2/admin/bridge/profiles/:id/test",
            post(v2_api::admin_test_bridge_profile_handler),
        )
        // v2.2.04 Master Bridge Token & Device Session routes
        .route(
            "/api/v2/bridge/device/status",
            get(v2_api::bridge_device_status_handler),
        )
        .route(
            "/api/v2/bridge/device/directory",
            get(v2_api::bridge_device_directory_handler),
        )
        .route(
            "/api/v2/bridge/device/link",
            post(v2_api::bridge_device_link_handler),
        )
        .route(
            "/api/v2/bridge/device/wallet",
            axum::routing::put(v2_api::bridge_device_wallet_handler),
        )
        .route(
            "/api/v2/bridge/device/unlink",
            post(v2_api::bridge_device_unlink_handler),
        )
        .route(
            "/api/v2/bridge/device/sessions/:id",
            axum::routing::delete(v2_api::bridge_device_revoke_peer_handler),
        )
        .route(
            "/api/v2/admin/bridge/master",
            axum::routing::put(v2_api::admin_upsert_bridge_master_handler),
        )
        .route(
            "/api/v2/admin/bridge/master/:app/test",
            post(v2_api::admin_test_bridge_master_handler),
        )
        .route(
            "/api/v2/admin/bridge/devices",
            get(v2_api::admin_list_bridge_devices_handler),
        )
        .route(
            "/api/v2/admin/bridge/devices/:id",
            axum::routing::delete(v2_api::admin_revoke_bridge_device_handler),
        )
        .route(
            "/api/v2/admin/privacy/test-mask",
            post(v2_api::admin_test_mask_handler),
        )
        .route(
            "/api/v2/admin/rag/kb",
            get(v2_api::admin_list_kb_handler).post(v2_api::admin_add_kb_handler),
        )
        .route(
            "/api/v2/admin/rag/kb/:id",
            delete(v2_api::admin_delete_kb_handler),
        )
        .route(
            "/api/v2/admin/rag/whitelist",
            get(v2_api::admin_list_whitelist_handler).post(v2_api::admin_upsert_whitelist_handler),
        )
        .route(
            "/api/v2/admin/rag/whitelist/:domain",
            delete(v2_api::admin_delete_whitelist_handler),
        )
        .route(
            "/api/v2/admin/access/status",
            get(v2_api::admin_access_status_handler),
        )
        .route("/api/v2/admin/deps/scan", get(v2_api::admin_deps_scan_handler))
        .route(
            "/api/v2/admin/deps/install-batch",
            post(v2_api::admin_deps_install_batch_handler),
        )
        .route(
            "/api/v2/admin/9router/control",
            post(v2_api::admin_9router_control_handler),
        )
        .fallback(static_handler)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

fn parse_db_arg(args: &[String]) -> Option<std::path::PathBuf> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--db" && i + 1 < args.len() {
            return Some(std::path::PathBuf::from(&args[i + 1]));
        }
        if let Some(rest) = args[i].strip_prefix("--db=") {
            return Some(std::path::PathBuf::from(rest));
        }
        i += 1;
    }
    None
}

fn handle_cli_subcommand(args: &[String]) -> Option<Result<(), String>> {
    let cmd = args.first()?.as_str();
    match cmd {
        "tui" => {
            let db_opt = parse_db_arg(&args[1..]);
            Some(tui::run_tui(db_opt))
        }
        "deps" => {
            let env = manager::ManagerEnvironment::detect();
            let report = deps::scan_system_dependencies(&env);
            let as_json = args.iter().any(|a| a == "--json");
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!("Pemindaian Dependensi Bumiayu Hall ({})", report.arch);
                for item in &report.items {
                    let st = if item.installed { "OK   " } else { "KURANG" };
                    println!(
                        "  [{st}] {:<12} {:>5.1} MB  {}",
                        item.name, item.estimated_size_mb, item.purpose
                    );
                }
                println!(
                    "Ringkasan: {} terpasang, {} kurang (~{:.1} MB estimasi unduhan).",
                    report.installed_count, report.missing_count, report.total_missing_mb
                );
            }
            Some(Ok(()))
        }
        "status" => {
            let db_path = db::resolve_db_path(parse_db_arg(&args[1..]));
            let hall_db = match db::HallDb::open(db_path.clone()) {
                Ok(d) => d,
                Err(e) => return Some(Err(e)),
            };
            let settings = match hall_db.get_ai_settings() {
                Ok(s) => s,
                Err(e) => return Some(Err(e)),
            };
            let models = hall_db.list_models_with_usage().unwrap_or_default();
            let usage = hall_db.get_token_usage_summary().ok();
            let bridge_apps = hall_db.list_bridge_apps().unwrap_or_default();
            let as_json = args.iter().any(|a| a == "--json");
            if as_json {
                let out = serde_json::json!({
                    "db_path": db_path.display().to_string(),
                    "settings": db::AiSettingsView::from(&settings),
                    "models": models,
                    "usage_summary": usage,
                    "bridge_apps": bridge_apps
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!("Status Bumiayu Hall DB: {}", db_path.display());
                println!("  9router-go URL : {}", settings.router_base_url);
                println!("  Hybrid Fallback: {}", settings.hybrid_direct_fallback);
                println!("  Ambang Kuota   : {}%", settings.auto_switch_threshold_pct);
                println!("  Zero-ID PII    : {}", settings.zero_id_enabled);
                println!("  Mode Akses     : {}", settings.server_access_mode);
                println!("  Model Gratis   : {}", models.len());
                if let Some(u) = usage {
                    println!(
                        "  Token Hari Ini : {} ({} req, {} blokir guardrail, Rp0)",
                        u.today_total_tokens, u.today_requests, u.blocked_events_today
                    );
                }
            }
            Some(Ok(()))
        }
        "init-ai" => {
            Some(run_init_ai_cli(&args[1..]))
        }
        _ => None,
    }
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    let prefix = format!("{flag}=");
    while i < args.len() {
        if args[i] == flag && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        if let Some(rest) = args[i].strip_prefix(&prefix) {
            return Some(rest.to_string());
        }
        i += 1;
    }
    None
}

fn run_init_ai_cli(args: &[String]) -> Result<(), String> {
    let db_path = db::resolve_db_path(parse_db_arg(args));
    let hall_db = db::HallDb::open(db_path.clone())?;
    let current = hall_db.get_ai_settings()?;

    let enabled = match parse_flag_value(args, "--enabled") {
        Some(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "ya" | "on"
        ),
        None => current.chat_ai_enabled,
    };
    let engine = parse_flag_value(args, "--engine").unwrap_or_else(|| {
        if enabled {
            current.ai_engine_kind.clone()
        } else {
            "none".to_string()
        }
    });
    let bind_mode =
        parse_flag_value(args, "--bind-mode").unwrap_or_else(|| current.ai_bind_mode.clone());
    let bind_host =
        parse_flag_value(args, "--bind-host").unwrap_or_else(|| current.ai_bind_host.clone());

    let after_opt = hall_db.save_ai_options(enabled, &engine, &bind_mode, &bind_host)?;

    let router_url = parse_flag_value(args, "--router-url")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| match after_opt.ai_engine_kind.as_str() {
            "9routerx" => "http://127.0.0.1:20128/v1".to_string(),
            "ollama" => "http://127.0.0.1:11434/v1".to_string(),
            _ => current.router_base_url.clone(),
        });
    let publish_domain = parse_flag_value(args, "--publish-domain")
        .unwrap_or_else(|| current.publish_domain.clone());
    let access_mode = match after_opt.ai_bind_mode.as_str() {
        "publish" => "publish".to_string(),
        _ => current.server_access_mode.clone(),
    };

    let final_settings = hall_db.save_ai_settings(
        &router_url,
        None,
        false,
        current.hybrid_direct_fallback,
        current.auto_switch_threshold_pct,
        current.per_user_rpm_limit,
        current.zero_id_enabled,
        current.medical_web_search_enabled,
        &access_mode,
        &publish_domain,
    )?;

    if !publish_domain.trim().is_empty() {
        let explicit_cfg = parse_flag_value(args, "--config");
        let cfg_path = explicit_cfg
            .clone()
            .unwrap_or_else(|| "config.yaml".to_string());
        if explicit_cfg.is_some() || std::path::Path::new(&cfg_path).exists() {
            let mut cfg = load_or_create_config(&cfg_path);
            if after_opt.ai_bind_mode == "publish" {
                cfg.reverse_proxy.enabled = true;
            }
            cfg.reverse_proxy.base_domain = publish_domain.trim().to_string();
            let _ = save_config(&cfg_path, &cfg);
        }
    }

    println!(
        "init-ai selesai di {}: enabled={}, engine={}, bind_mode={}, bind_host={}, router_url={}",
        db_path.display(),
        final_settings.chat_ai_enabled,
        final_settings.ai_engine_kind,
        final_settings.ai_bind_mode,
        final_settings.ai_bind_host,
        final_settings.router_base_url
    );
    Ok(())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(res) = handle_cli_subcommand(&args) {
        if let Err(err) = res {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
        return;
    }

    tracing_subscriber::fmt::init();

    let version = include_str!("../VERSION").trim().to_string();
    let config_path = "config.yaml".to_string();
    let secrets_path = "secrets.json".to_string();
    let cfg = load_or_create_config(&config_path);
    let secrets = load_or_create_secrets(&secrets_path);
    let manager_env = manager::ManagerEnvironment::detect();
    let db_path = db::resolve_db_path(parse_db_arg(&args));
    let hall_db = Arc::new(db::HallDb::open(db_path.clone()).expect("init hall.db"));
    tracing::info!("SQLite terpusat aktif di {}", db_path.display());

    let (listener, active_port) = bind_available_port(1001).await;
    tracing::info!(
        "Bumiayu Hall v{} listening on http://0.0.0.0:{} (mode={}, arch={})",
        version,
        active_port,
        manager_env.mode,
        manager_env.arch
    );

    let http_client = Client::builder()
        .danger_accept_invalid_certs(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client");

    let initial_info = gather_system_info(active_port, &version);
    let mut initial_cache = CachedTelemetry::default();
    initial_cache.info = Some(initial_info);
    let (job_tx, _) = broadcast::channel(64);

    let state = AppState {
        config: Arc::new(RwLock::new(cfg)),
        secrets: Arc::new(RwLock::new(secrets)),
        cache: Arc::new(RwLock::new(initial_cache)),
        icon_store: Arc::new(icons::IconStore::new("icon_cache")),
        manager_env,
        catalog_cache: Arc::new(RwLock::new(catalog::CatalogCache::default())),
        job_tx,
        recent_jobs: Arc::new(RwLock::new(VecDeque::new())),
        config_path,
        secrets_path,
        active_port,
        version,
        http_client,
        hall_db,
        rate_limiter: Arc::new(ai_engine::RateLimiter::new()),
    };

    // Background telemetry, optional legacy Mastermind sync, and health probes (every 10s)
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
    let catalog_apps = state.current_catalog().await;
    let detected_map = manager::detect_all_apps_state(&catalog_apps, &state.manager_env);
    let cfg = state.config.read().await;

    let tiles: Vec<serde_json::Value> = cfg
        .tiles
        .iter()
        .map(|t| {
            let mm_app = mm_apps.get(&t.slug);
            let det = detected_map.get(&t.slug).filter(|d| d.installed);
            let (running, healthy, status_str) = if let Some(d) = det {
                let s = if d.running { "Live" } else { "Stopped" };
                (d.running, d.healthy, s)
            } else if let Some(app) = mm_app {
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
            let managed_by = t
                .managed_by
                .clone()
                .or_else(|| det.and_then(|d| d.managed_by.clone()))
                .or_else(|| mm_app.map(|_| "mastermind".to_string()));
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
                "open_mode": t.open_mode,
                "managed_by": managed_by,
                "status": status_str,
                "running": running,
                "healthy": healthy,
                "mastermind_managed": mm_app.is_some()
            })
        })
        .collect();

    let ai_cfg = state.hall_db.get_ai_settings().ok();
    let server_access_mode = ai_cfg
        .as_ref()
        .map(|s| s.server_access_mode.clone())
        .unwrap_or_else(|| "private".to_string());
    let chat_ai_enabled = ai_cfg
        .as_ref()
        .map(|s| s.chat_ai_enabled && s.ai_engine_kind != "none")
        .unwrap_or(true);
    let ai_bind_mode = ai_cfg
        .as_ref()
        .map(|s| s.ai_bind_mode.clone())
        .unwrap_or_else(|| "local".to_string());

    Json(serde_json::json!({
        "mastermind": {
            "status": if mm_status.is_empty() { "token_missing" } else { &mm_status },
            "last_error": mm_last_error,
            "stale": mm_stale,
        },
        "reverse_proxy": cfg.reverse_proxy,
        "server_access_mode": server_access_mode,
        "chat_ai_enabled": chat_ai_enabled,
        "ai_bind_mode": ai_bind_mode,
        "office": cfg.office,
        "manager_env": state.manager_env,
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
                        open_mode: None,
                        managed_by: Some("mastermind".to_string()),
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

fn build_monogram_svg(slug: &str) -> Vec<u8> {
    let clean_slug: String = slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let initials: String = clean_slug
        .split(['-', '_'])
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    let label = if initials.is_empty() {
        "BH".to_string()
    } else if initials.len() == 1 {
        let second = clean_slug
            .chars()
            .nth(1)
            .map(|c| c.to_ascii_uppercase())
            .unwrap_or(' ');
        format!("{}{}", initials, second).trim().to_string()
    } else {
        initials
    };
    const PALETTE: [&str; 3] = ["#076453", "#056687", "#874800"];
    let sum: usize = clean_slug.bytes().map(|b| b as usize).sum();
    let bg = PALETTE[sum % PALETTE.len()];
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" width=\"64\" height=\"64\"><rect width=\"64\" height=\"64\" rx=\"16\" fill=\"{bg}\"/><text x=\"32\" y=\"39\" text-anchor=\"middle\" font-family=\"system-ui,-apple-system,sans-serif\" font-size=\"24\" font-weight=\"700\" fill=\"#ffffff\">{label}</text></svg>"
    )
    .into_bytes()
}

fn monogram_icon_response(slug: &str) -> axum::response::Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/svg+xml".to_string()),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'".to_string(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ],
        build_monogram_svg(slug),
    )
        .into_response()
}

async fn app_icon_handler(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    let (target_url, insecure_tls) = {
        let cfg = state.config.read().await;
        let Some(tile) = cfg.tiles.iter().find(|t| t.slug == slug) else {
            return monogram_icon_response(&slug);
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
        None => monogram_icon_response(&slug),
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
    let rx = state.job_tx.subscribe();
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(3));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let stream = futures_util::stream::unfold((state, rx, interval), |(state, mut rx, mut interval)| async move {
        tokio::select! {
            _ = interval.tick() => {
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
                Some((ev, (state, rx, interval)))
            }
            job_res = rx.recv() => {
                match job_res {
                    Ok(job) => {
                        let data = serde_json::to_string(&job).unwrap_or_else(|_| "{}".to_string());
                        let ev = Ok(Event::default().event("job").data(data));
                        Some((ev, (state, rx, interval)))
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let ev = Ok(Event::default().event("status").data("{\"lagged\":true}"));
                        Some((ev, (state, rx, interval)))
                    }
                    Err(broadcast::error::RecvError::Closed) => None,
                }
            }
        }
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
    match manager::control_app_service(&state, &payload.slug, action).await {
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
                    open_mode: None,
                    managed_by: None,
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
        new_cfg.catalog_sync_url = existing.catalog_sync_url.clone();
        new_cfg.custom_catalog = existing.custom_catalog.clone();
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

async fn build_catalog_response(state: &AppState) -> serde_json::Value {
    let apps_defs = state.current_catalog().await;
    let detected = manager::detect_all_apps_state(&apps_defs, &state.manager_env);
    let (releases, hall_update, last_synced_unix, last_sync_error) = {
        let cc = state.catalog_cache.read().await;
        (
            cc.releases.clone(),
            cc.hall_update.clone(),
            cc.last_synced_unix,
            cc.last_sync_error.clone(),
        )
    };
    let cfg = state.config.read().await;

    let mut apps_json = Vec::with_capacity(apps_defs.len());
    let mut updates_count = 0usize;
    for app in &apps_defs {
        let det = detected.get(&app.slug);
        let rel = releases.get(&app.slug);
        let arch_compatible = catalog::is_arch_compatible(app, &state.manager_env.arch);
        let installed = det.map(|d| d.installed).unwrap_or(false);
        let installed_version = det.and_then(|d| d.version.clone());
        let latest_version = rel.map(|r| r.version.clone());
        let update_available = match (installed, installed_version.as_deref(), latest_version.as_deref()) {
            (true, Some(cur), Some(lat)) => catalog::is_newer_version(cur, lat),
            _ => false,
        };
        if update_available {
            updates_count += 1;
        }
        let deps = manager::check_dependencies(&app.optional_deps, &state.manager_env);
        apps_json.push(serde_json::json!({
            "slug": app.slug,
            "name": app.name,
            "repo": app.repo,
            "description": app.description,
            "category": app.category,
            "default_port": app.default_port,
            "color": app.color,
            "embeddable": app.embeddable,
            "is_custom": app.is_custom,
            "arch_compatible": arch_compatible,
            "installed": installed,
            "running": det.map(|d| d.running).unwrap_or(false),
            "healthy": det.map(|d| d.healthy).unwrap_or(false),
            "legacy_detected": det.map(|d| d.legacy_detected).unwrap_or(false),
            "installed_version": installed_version,
            "latest_version": latest_version,
            "update_available": update_available,
            "release_url": rel.and_then(|r| r.html_url.clone()),
            "asset_name": rel.and_then(|r| r.asset_name.clone()),
            "asset_available": rel.map(|r| r.asset_available).unwrap_or(arch_compatible),
            "checksum_available": rel.map(|r| r.checksum_url.is_some()).unwrap_or(false),
            "port": det.and_then(|d| d.port).unwrap_or(app.default_port),
            "unit_name": det.and_then(|d| d.unit_name.clone()),
            "data_dir": det.map(|d| d.data_dir.clone()).unwrap_or_else(|| format!("/var/lib/{}", app.slug)),
            "data_exists": det.map(|d| d.data_exists).unwrap_or(false),
            "hdd_dir": det.map(|d| d.hdd_dir.clone()).unwrap_or_else(|| format!("/mnt/hdd1/{}", app.slug)),
            "hdd_exists": det.map(|d| d.hdd_exists).unwrap_or(false),
            "managed_by": det.and_then(|d| d.managed_by.clone()),
            "dependencies": deps,
        }));
    }

    let hall_status = hall_update.unwrap_or(catalog::HallUpdateStatus {
        current_version: state.version.clone(),
        latest_version: None,
        update_available: false,
        release_url: None,
        asset_name: None,
        download_url: None,
        checksum_url: None,
        last_error: None,
    });
    if hall_status.update_available {
        updates_count += 1;
    }
    let recent_jobs: Vec<manager::JobEvent> = {
        let jobs = state.recent_jobs.read().await;
        jobs.iter().cloned().collect()
    };

    serde_json::json!({
        "environment": state.manager_env,
        "catalog_sync_url": cfg.catalog_sync_url,
        "last_synced_unix": last_synced_unix,
        "last_sync_error": last_sync_error,
        "updates_count": updates_count,
        "hall_update": hall_status,
        "apps": apps_json,
        "recent_jobs": recent_jobs,
    })
}

async fn v2_catalog_handler(State(state): State<AppState>) -> impl IntoResponse {
    Json(build_catalog_response(&state).await)
}

async fn v2_catalog_sync_handler(State(state): State<AppState>) -> impl IntoResponse {
    let sync_url = {
        let cfg = state.config.read().await;
        cfg.catalog_sync_url.clone()
    };

    let mut sync_err: Option<String> = None;
    let remote_manifest = match catalog::fetch_remote_catalog(&sync_url).await {
        Ok(m) => Some(m),
        Err(e) => {
            sync_err = Some(e);
            None
        }
    };

    let embedded = catalog::load_embedded_catalog();
    let custom = {
        let cfg = state.config.read().await;
        cfg.custom_catalog.clone()
    };
    let merged = catalog::merge_catalogs(&embedded, remote_manifest.as_ref(), &custom);
    let arch = state.manager_env.arch.clone();

    let rel_results = futures_util::future::join_all(merged.iter().map(|app| {
        let app = app.clone();
        let arch = arch.clone();
        async move {
            let candidates = catalog::asset_candidates_for_arch(&app, &arch);
            let res = catalog::fetch_github_latest_release(
                &app.repo,
                candidates,
                app.checksum_asset.as_deref(),
            )
            .await;
            (app.slug, res)
        }
    }))
    .await;

    let hall_update = catalog::fetch_hall_update_status(&state.version, &arch).await;

    {
        let mut cc = state.catalog_cache.write().await;
        if remote_manifest.is_some() {
            cc.remote_manifest = remote_manifest;
        }
        for (slug, res) in rel_results {
            if let Ok(snap) = res {
                cc.releases.insert(slug, snap);
            }
        }
        cc.hall_update = Some(hall_update);
        cc.last_synced_unix = Some(now_unix());
        cc.last_sync_error = sync_err;
    }

    Json(build_catalog_response(&state).await)
}

#[derive(Deserialize)]
struct CustomCatalogPayload {
    slug: String,
    name: String,
    repo: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    default_port: u16,
    #[serde(default)]
    arm64_asset: String,
    #[serde(default)]
    amd64_asset: String,
    #[serde(default = "default_true_val")]
    embeddable: bool,
}

fn default_true_val() -> bool {
    true
}

async fn v2_add_custom_catalog_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CustomCatalogPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    let clean_slug = match manager::validate_slug(&payload.slug) {
        Ok(s) => s,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "ok": false, "error": e }))).into_response(),
    };
    if payload.name.trim().is_empty() || !payload.repo.trim().contains('/') {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Nama dan repo (owner/nama) wajib diisi." })),
        )
            .into_response();
    }
    if payload.default_port < 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": "Port default minimal 1024." })),
        )
            .into_response();
    }

    let def = catalog::CatalogAppDef {
        slug: clean_slug.clone(),
        name: payload.name.trim().to_string(),
        repo: payload.repo.trim().trim_matches('/').to_string(),
        description: payload.description.trim().to_string(),
        category: if payload.category.trim().is_empty() {
            "Custom".to_string()
        } else {
            payload.category.trim().to_string()
        },
        default_port: payload.default_port,
        color: "#076453".to_string(),
        checksum_asset: Some("checksums.txt".to_string()),
        archive_binary: None,
        assets: catalog::CatalogAssets {
            linux_arm64: if payload.arm64_asset.trim().is_empty() {
                Vec::new()
            } else {
                vec![payload.arm64_asset.trim().to_string()]
            },
            linux_amd64: if payload.amd64_asset.trim().is_empty() {
                Vec::new()
            } else {
                vec![payload.amd64_asset.trim().to_string()]
            },
            windows_amd64: Vec::new(),
        },
        args: Vec::new(),
        env: BTreeMap::from([
            ("PORT".to_string(), "{PORT}".to_string()),
            ("DATA_DIR".to_string(), "{DATA_DIR}".to_string()),
        ]),
        legacy_units: vec![format!("{}.service", clean_slug)],
        optional_deps: Vec::new(),
        embeddable: payload.embeddable,
        is_custom: true,
    };

    let mut cfg = state.config.write().await;
    if let Some(existing) = cfg.custom_catalog.iter_mut().find(|a| a.slug == clean_slug) {
        *existing = def;
    } else {
        cfg.custom_catalog.push(def);
    }
    if let Err(e) = save_config(&state.config_path, &cfg) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "ok": false, "error": e }))).into_response();
    }
    Json(serde_json::json!({ "ok": true, "slug": clean_slug })).into_response()
}

async fn v2_delete_custom_catalog_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    let clean_slug = match manager::validate_slug(&slug) {
        Ok(s) => s,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "ok": false, "error": e }))).into_response(),
    };
    let mut cfg = state.config.write().await;
    let before = cfg.custom_catalog.len();
    cfg.custom_catalog.retain(|a| a.slug != clean_slug);
    if cfg.custom_catalog.len() == before {
        return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "ok": false, "error": "Aplikasi custom tidak ditemukan" }))).into_response();
    }
    if let Err(e) = save_config(&state.config_path, &cfg) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "ok": false, "error": e }))).into_response();
    }
    Json(serde_json::json!({ "ok": true, "slug": clean_slug })).into_response()
}

async fn v2_install_app_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    let bg_state = state.clone();
    let slug_copy = slug.clone();
    tokio::spawn(async move {
        manager::run_install_or_update_job(bg_state, slug_copy, false).await;
    });
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "ok": true, "slug": slug, "action": "install", "message": "Proses pemasangan dimulai. Pantau log progres secara langsung." })),
    )
        .into_response()
}

async fn v2_update_app_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    let bg_state = state.clone();
    let slug_copy = slug.clone();
    tokio::spawn(async move {
        manager::run_install_or_update_job(bg_state, slug_copy, true).await;
    });
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "ok": true, "slug": slug, "action": "update", "message": "Proses pembaruan dimulai. Pantau log progres secara langsung." })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct UninstallPayload {
    #[serde(default)]
    purge_data: bool,
    #[serde(default)]
    confirm_slug: Option<String>,
}

async fn v2_uninstall_app_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(payload): Json<UninstallPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    match manager::uninstall_app(
        &state,
        &slug,
        payload.purge_data,
        payload.confirm_slug.as_deref(),
    )
    .await
    {
        Ok((message, purged)) => Json(serde_json::json!({
            "ok": true,
            "slug": slug,
            "purged": purged,
            "message": message
        }))
        .into_response(),
        Err((code, err)) => {
            let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
            (status, Json(serde_json::json!({ "ok": false, "error": err }))).into_response()
        }
    }
}

#[derive(Deserialize)]
struct ControlAppPayload {
    action: String,
}

async fn v2_control_app_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(payload): Json<ControlAppPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    match manager::control_app_service(&state, &slug, &payload.action).await {
        Ok(msg) => Json(serde_json::json!({ "ok": true, "slug": slug, "message": msg })).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct InstallDepPayload {
    package: String,
}

async fn v2_install_dep_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<InstallDepPayload>,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    match manager::install_optional_dependency(&payload.package, &state.manager_env) {
        Ok(msg) => Json(serde_json::json!({ "ok": true, "message": msg })).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e })),
        )
            .into_response(),
    }
}

async fn v2_proxy_apply_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    let cfg = state.config.read().await.clone();
    let ai_router_upstream = state.hall_db.get_ai_settings().ok().and_then(|s| {
        if !s.chat_ai_enabled || (s.ai_bind_mode != "publish" && s.server_access_mode != "publish") {
            return None;
        }
        match s.ai_engine_kind.as_str() {
            "9router_go" => Some(("9router", 20130u16)),
            "9routerx" => Some(("9router", 20128u16)),
            _ => None,
        }
    });
    let res = proxy_apply::apply_and_reload_proxy_with_ai(
        &cfg,
        state.active_port,
        state.manager_env.has_systemd,
        state.manager_env.is_root,
        ai_router_upstream,
    );
    let status = if res.ok {
        StatusCode::OK
    } else {
        StatusCode::BAD_GATEWAY
    };
    (status, Json(res)).into_response()
}

async fn v2_self_update_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !is_valid_admin(&state, &headers, None).await {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "ok": false, "error": "Unauthorized" }))).into_response();
    }
    let bg_state = state.clone();
    tokio::spawn(async move {
        manager::run_self_update_job(bg_state).await;
    });
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "ok": true, "action": "self-update", "message": "Pemeriksaan dan pembaruan Bumiayu Hall dimulai." })),
    )
        .into_response()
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

    async fn spawn_test_server_full() -> (String, String, Arc<RwLock<AppConfig>>, Arc<db::HallDb>) {
        let dir = std::env::temp_dir().join(format!("bh_test_{}", generate_token()));
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.join("config.yaml").to_string_lossy().to_string();
        let secrets_path = dir.join("secrets.json").to_string_lossy().to_string();
        let icon_dir = dir.join("icon_cache");
        let hall_db = Arc::new(db::HallDb::open(dir.join("hall.db")).unwrap());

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
        let (job_tx, _) = broadcast::channel(32);

        let cfg_arc = Arc::new(RwLock::new(cfg));
        let state = AppState {
            config: cfg_arc.clone(),
            secrets: Arc::new(RwLock::new(secrets)),
            cache: Arc::new(RwLock::new(cache)),
            icon_store: Arc::new(icons::IconStore::new(icon_dir)),
            manager_env: manager::ManagerEnvironment::safe_mock("linux-amd64"),
            catalog_cache: Arc::new(RwLock::new(catalog::CatalogCache::default())),
            job_tx,
            recent_jobs: Arc::new(RwLock::new(VecDeque::new())),
            config_path,
            secrets_path,
            active_port: 1001,
            version: "2.2.00".to_string(),
            http_client: Client::new(),
            hall_db: hall_db.clone(),
            rate_limiter: Arc::new(ai_engine::RateLimiter::new()),
        };

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = build_app(state);
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{}", addr), admin_token, cfg_arc, hall_db)
    }

    async fn spawn_test_server() -> (String, String, Arc<RwLock<AppConfig>>) {
        let (base, admin_token, cfg_arc, _) = spawn_test_server_full().await;
        (base, admin_token, cfg_arc)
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
            open_mode: None,
            managed_by: None,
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

        let proxy_resp = client
            .get(format!("{}/p/senandung/", base))
            .send()
            .await
            .unwrap();
        assert_ne!(proxy_resp.status(), reqwest::StatusCode::BAD_GATEWAY);
    }

    #[tokio::test]
    async fn test_v2_catalog_and_admin_guards() {
        let (base, admin_token, cfg_arc) = spawn_test_server().await;
        let client = Client::new();

        // Public GET /api/v2/catalog returns embedded apps
        let cat_resp = client
            .get(format!("{}/api/v2/catalog", base))
            .send()
            .await
            .unwrap();
        assert_eq!(cat_resp.status(), reqwest::StatusCode::OK);
        let cat_json: serde_json::Value = cat_resp.json().await.unwrap();
        assert_eq!(cat_json["environment"]["mode"], "safe_readonly");
        let apps = cat_json["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 11);
        let bugar = apps.iter().find(|a| a["slug"] == "bugar").unwrap();
        assert_eq!(bugar["arch_compatible"], false);

        // Unauthenticated mutation endpoints -> 401
        for (method, path, body) in [
            ("POST", "/api/v2/apps/senandung/install", serde_json::json!({})),
            ("POST", "/api/v2/apps/senandung/update", serde_json::json!({})),
            ("POST", "/api/v2/apps/senandung/uninstall", serde_json::json!({ "purge_data": false })),
            ("POST", "/api/v2/apps/senandung/control", serde_json::json!({ "action": "start" })),
            ("POST", "/api/v2/deps/install", serde_json::json!({ "package": "yt-dlp" })),
            ("POST", "/api/v2/proxy/apply", serde_json::json!({})),
            ("POST", "/api/v2/system/self-update", serde_json::json!({})),
            ("POST", "/api/v2/catalog/custom", serde_json::json!({ "slug": "x", "name": "X", "repo": "a/b", "default_port": 9001 })),
        ] {
            let req = match method {
                "POST" => client.post(format!("{}{}", base, path)).json(&body),
                _ => unreachable!(),
            };
            let res = req.send().await.unwrap();
            assert_eq!(res.status(), reqwest::StatusCode::UNAUTHORIZED, "path {}", path);
        }

        // Purge without matching confirm_slug -> 400
        let bad_purge = client
            .post(format!("{}/api/v2/apps/senandung/uninstall", base))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({ "purge_data": true, "confirm_slug": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_purge.status(), reqwest::StatusCode::BAD_REQUEST);

        // Custom catalog add & delete persisted
        let add_res = client
            .post(format!("{}/api/v2/catalog/custom", base))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "slug": "catatan-uji",
                "name": "Catatan Uji",
                "repo": "faisalfa123/catatan-uji",
                "default_port": 9091,
                "category": "Utilitas",
                "amd64_asset": "catatan-linux-amd64"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(add_res.status(), reqwest::StatusCode::OK);
        assert_eq!(cfg_arc.read().await.custom_catalog.len(), 1);

        let del_res = client
            .delete(format!("{}/api/v2/catalog/custom/catatan-uji", base))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap();
        assert_eq!(del_res.status(), reqwest::StatusCode::OK);
        assert!(cfg_arc.read().await.custom_catalog.is_empty());

        // Proxy apply returns dry-run preview with frame-ancestors
        {
            let mut cfg = cfg_arc.write().await;
            cfg.reverse_proxy.enabled = true;
            cfg.reverse_proxy.base_domain = "home.lan".to_string();
            cfg.tiles.push(TileItem {
                id: "s-1".to_string(),
                name: "Senandung".to_string(),
                slug: "senandung".to_string(),
                target_url: "http://127.0.0.1:8989".to_string(),
                public_url: None,
                icon: "music".to_string(),
                icon_url: None,
                color: "#076453".to_string(),
                size: config::TileSize::Medium,
                category: "Hiburan".to_string(),
                open_mode: None,
                managed_by: Some("hall".to_string()),
            });
        }
        let proxy_apply_res = client
            .post(format!("{}/api/v2/proxy/apply", base))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap();
        assert_eq!(proxy_apply_res.status(), reqwest::StatusCode::OK);
        let pj: serde_json::Value = proxy_apply_res.json().await.unwrap();
        assert_eq!(pj["dry_run"], true);
        assert!(pj["preview"].as_str().unwrap().contains("frame-ancestors"));
    }

    #[tokio::test]
    async fn test_v22_chat_whitelabel_launcher_and_admin_sync() {
        let (base, admin_token, _, hall_db) = spawn_test_server_full().await;
        let client = Client::new();

        // 1. Admin routes strictly require X-Admin-Token -> 401
        for path in [
            "/api/v2/admin/ai/overview",
            "/api/v2/admin/rag/kb",
            "/api/v2/admin/rag/whitelist",
            "/api/v2/admin/access/status",
            "/api/v2/admin/deps/scan",
        ] {
            let res = client.get(format!("{base}{path}")).send().await.unwrap();
            assert_eq!(res.status(), reqwest::StatusCode::UNAUTHORIZED, "GET {path}");
        }
        for (path, body) in [
            ("/api/v2/admin/ai/test-connection", serde_json::json!({})),
            ("/api/v2/admin/ai/apply-bind", serde_json::json!({ "ai_bind_mode": "local" })),
        ] {
            let res = client
                .post(format!("{base}{path}"))
                .json(&body)
                .send()
                .await
                .unwrap();
            assert_eq!(res.status(), reqwest::StatusCode::UNAUTHORIZED, "POST {path}");
        }

        // 2. White-label status never exposes provider/model/router identifiers
        let st_text = client
            .get(format!("{base}/api/v2/chat/status"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let st_low = st_text.to_ascii_lowercase();
        for forbidden in ["9router", "groq", "openrouter", "llama", "openai", "model_id"] {
            assert!(!st_low.contains(forbidden), "leaked {forbidden} in status");
        }

        // 3. Instant app launch = 0 tokens, no AI call
        let launch_res: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({ "message": "senandung" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(launch_res["ai_called"], false);
        assert_eq!(launch_res["tokens_used"], 0);
        assert_eq!(launch_res["app_card"]["slug"], "senandung");

        // 4. Reject paid model configuration via API
        let paid_res = client
            .post(format!("{base}/api/v2/admin/ai/models"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "id": "evil-paid",
                "display_name": "Paid",
                "provider_name": "openai",
                "route_mode": "direct_openai",
                "base_url": "https://api.openai.com/v1",
                "model_id": "gpt-4o",
                "tier": "paid",
                "daily_token_cap": 1000,
                "monthly_token_cap": 5000,
                "enabled": true
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(paid_res.status(), reqwest::StatusCode::BAD_REQUEST);

        // 5. Web UI <-> TUI DB sync: update via HTTP Admin API, verify via HallDb directly
        let upd_res = client
            .put(format!("{base}/api/v2/admin/ai/settings"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "router_base_url": "http://127.0.0.1:20130/v1",
                "hybrid_direct_fallback": false,
                "auto_switch_threshold_pct": 85,
                "per_user_rpm_limit": 12,
                "zero_id_enabled": true,
                "medical_web_search_enabled": false,
                "server_access_mode": "private",
                "publish_domain": "hall.contoh.id"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(upd_res.status(), reqwest::StatusCode::OK);
        let synced = hall_db.get_ai_settings().unwrap();
        assert_eq!(synced.auto_switch_threshold_pct, 85);
        assert_eq!(synced.per_user_rpm_limit, 12);
        assert!(!synced.hybrid_direct_fallback);
        assert_eq!(synced.publish_domain, "hall.contoh.id");

        // 6. Health red-flag emergency alert & disclaimer
        let rf_res: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({ "message": "Saya nyeri dada dan sesak napas berat" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(rf_res["red_flag"]["severity"], "critical");
        assert!(rf_res["disclaimer"].as_str().unwrap().contains("bukan diagnosis"));
    }

    #[tokio::test]
    async fn test_v2201_ai_off_icon_fallback_and_proxy_block() {
        let (base, admin_token, cfg_arc, hall_db) = spawn_test_server_full().await;
        let client = Client::new();

        // 1. Icon handler returns 200 image/svg+xml monogram for unregistered slug
        let icon_resp = client
            .get(format!("{base}/api/apps/senandung/icon"))
            .send()
            .await
            .unwrap();
        assert_eq!(icon_resp.status(), reqwest::StatusCode::OK);
        assert_eq!(
            icon_resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok()),
            Some("image/svg+xml")
        );
        let svg_body = icon_resp.text().await.unwrap();
        assert!(svg_body.contains("<svg") && svg_body.contains("SE"));

        // 2. Disable Chat AI -> status Nonaktif, chat returns ai_called=false, dashboard reflects false
        hall_db
            .save_ai_options(false, "none", "local", "127.0.0.1")
            .unwrap();
        let st_json: serde_json::Value = client
            .get(format!("{base}/api/v2/chat/status"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(st_json["status"], "Nonaktif");
        assert_eq!(st_json["chat_ai_enabled"], false);

        let chat_json: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({ "message": "halo" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(chat_json["ai_called"], false);
        assert_eq!(chat_json["status_label"], "Nonaktif");

        let dash_json: serde_json::Value = client
            .get(format!("{base}/api/v1/mobile/dashboard"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(dash_json["chat_ai_enabled"], false);
        assert_eq!(dash_json["ai_bind_mode"], "local");

        // 3. Re-enable with 9router_go + publish -> proxy apply preview emits 9router.<domain>
        hall_db
            .save_ai_options(true, "9router_go", "publish", "127.0.0.1")
            .unwrap();
        {
            let mut cfg = cfg_arc.write().await;
            cfg.reverse_proxy.enabled = true;
            cfg.reverse_proxy.base_domain = "rumah.id".to_string();
        }
        let apply_j: serde_json::Value = client
            .post(format!("{base}/api/v2/proxy/apply"))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(apply_j["preview"].as_str().unwrap().contains("9router.rumah.id"));
        assert!(apply_j["preview"].as_str().unwrap().contains("127.0.0.1:20130"));

        // 4. Direct unit check: duplicate 9router tile is skipped in both Caddy and Nginx
        let mut cfg_dup = cfg_arc.read().await.clone();
        cfg_dup.tiles.push(TileItem {
            id: "r1".to_string(),
            name: "9Router".to_string(),
            slug: "9router-go".to_string(),
            target_url: "http://127.0.0.1:20130".to_string(),
            public_url: None,
            icon: "app".to_string(),
            icon_url: None,
            color: "#076453".to_string(),
            size: config::TileSize::Medium,
            category: "Asisten AI".to_string(),
            open_mode: None,
            managed_by: Some("hall".to_string()),
        });
        let caddy_dup = proxy_apply::generate_caddyfile_with_ai(&cfg_dup, 1001, Some(("9router", 20130)));
        assert!(!caddy_dup.contains("9router.rumah.id"));
        let nginx_ai = proxy_apply::generate_nginx_config_with_ai(
            &*cfg_arc.read().await,
            1001,
            Some(("9router", 20128)),
        );
        assert!(nginx_ai.contains("server_name 9router.rumah.id;"));
        assert!(nginx_ai.contains("http://127.0.0.1:20128"));
    }

    #[tokio::test]
    async fn test_v22_bridge_ephemeral_confirm_mock_servers() {
        let (base, _admin_token, _, hall_db) = spawn_test_server_full().await;
        let client = Client::new();

        // Start mock Bugar (PIN protected) & mock DompetMungil servers
        let mock_bugar = Router::new()
            .route(
                "/api/health",
                get(|| async { Json(serde_json::json!({ "status": "healthy", "pin_protected": true })) }),
            )
            .route(
                "/api/auth/verify",
                post(|| async { Json(serde_json::json!({ "success": true, "token": "mock-bugar-tok" })) }),
            )
            .route(
                "/api/sync",
                post(|headers: HeaderMap| async move {
                    let ok = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s == "Bearer mock-bugar-tok")
                        .unwrap_or(false);
                    if ok {
                        (StatusCode::OK, Json(serde_json::json!({ "success": true, "applied_count": 1 })))
                    } else {
                        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": "pin" })))
                    }
                }),
            );
        let bl = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b_addr = bl.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(bl, mock_bugar).await;
        });

        let mock_dm = Router::new()
            .route(
                "/api/v1/auth/login",
                post(|| async { Json(serde_json::json!({ "token": "mock-dm-tok" })) }),
            )
            .route(
                "/api/v1/auth/logout",
                post(|| async { Json(serde_json::json!({ "ok": true })) }),
            )
            .route(
                "/api/v1/accounts",
                get(|| async { Json(serde_json::json!([{ "id": "acc_cash", "name": "Tunai" }])) }),
            )
            .route(
                "/api/v1/categories",
                get(|| async { Json(serde_json::json!([{ "id": "cat_makan", "name": "Makan" }])) }),
            )
            .route(
                "/api/v1/transactions",
                post(|headers: HeaderMap| async move {
                    let ok = headers
                        .get("x-auth-token")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s == "mock-dm-tok")
                        .unwrap_or(false);
                    if ok {
                        (StatusCode::CREATED, Json(serde_json::json!({ "id": "tx_1" })))
                    } else {
                        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": "auth" })))
                    }
                }),
            );
        let dl = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let d_addr = dl.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(dl, mock_dm).await;
        });

        hall_db
            .upsert_bridge_app(&db::BridgeAppRow {
                slug: "bugar".to_string(),
                display_name: "Bugar".to_string(),
                app_type: "bugar".to_string(),
                local_url: format!("http://{b_addr}"),
                enabled: true,
                aliases: "bugar,olahraga".to_string(),
            })
            .unwrap();
        hall_db
            .upsert_bridge_app(&db::BridgeAppRow {
                slug: "dompetmungil".to_string(),
                display_name: "DompetMungil".to_string(),
                app_type: "dompetmungil".to_string(),
                local_url: format!("http://{d_addr}"),
                enabled: true,
                aliases: "dompetmungil".to_string(),
            })
            .unwrap();

        let chat_res: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({ "message": "Tadi lari pagi 5 km 30 menit lalu beli sarapan bubur 18rb" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let drafts = chat_res["drafts"].as_array().unwrap();
        assert_eq!(drafts.len(), 2);

        let bugar_id = drafts
            .iter()
            .find(|d| d["target_app"] == "bugar")
            .unwrap()["id"]
            .as_str()
            .unwrap();
        let dm_id = drafts
            .iter()
            .find(|d| d["target_app"] == "dompetmungil")
            .unwrap()["id"]
            .as_str()
            .unwrap();

        // Confirm without credentials -> 401 with needs_auth prompt
        let b_no_pin = client
            .post(format!("{base}/api/v2/bridge/drafts/{bugar_id}/confirm"))
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(b_no_pin.status(), reqwest::StatusCode::UNAUTHORIZED);
        let b_no_pin_j: serde_json::Value = b_no_pin.json().await.unwrap();
        assert_eq!(b_no_pin_j["needs_auth"], "bugar_pin");

        let d_no_auth = client
            .post(format!("{base}/api/v2/bridge/drafts/{dm_id}/confirm"))
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(d_no_auth.status(), reqwest::StatusCode::UNAUTHORIZED);
        let d_no_auth_j: serde_json::Value = d_no_auth.json().await.unwrap();
        assert_eq!(d_no_auth_j["needs_auth"], "dompetmungil_login");

        // Confirm with ephemeral credentials -> 200 CONFIRMED
        let b_ok = client
            .post(format!("{base}/api/v2/bridge/drafts/{bugar_id}/confirm"))
            .json(&serde_json::json!({ "bugar_pin": "1234" }))
            .send()
            .await
            .unwrap();
        assert_eq!(b_ok.status(), reqwest::StatusCode::OK);

        let d_ok = client
            .post(format!("{base}/api/v2/bridge/drafts/{dm_id}/confirm"))
            .json(&serde_json::json!({ "dm_username": "ibu", "dm_password": "secret" }))
            .send()
            .await
            .unwrap();
        assert_eq!(d_ok.status(), reqwest::StatusCode::OK);

        assert_eq!(hall_db.get_draft(bugar_id).unwrap().unwrap().status, "CONFIRMED");
        assert_eq!(hall_db.get_draft(dm_id).unwrap().unwrap().status, "CONFIRMED");
    }

    #[tokio::test]
    async fn test_v2202_9router_auto_model_probe_and_reset_cooldown() {
        use axum::extract::State as AxState;
        use std::sync::{Arc as StdArc, Mutex as StdMutex};

        #[derive(Clone)]
        struct MockRouterState {
            mode: StdArc<StdMutex<u8>>, // 0 = ok with model, 1 = empty data[], 2 = 401
            last_chat_body: StdArc<StdMutex<Option<serde_json::Value>>>,
        }

        let mstate = MockRouterState {
            mode: StdArc::new(StdMutex::new(0)),
            last_chat_body: StdArc::new(StdMutex::new(None)),
        };

        let mock_router = Router::new()
            .route(
                "/v1/models",
                get(|AxState(st): AxState<MockRouterState>, headers: axum::http::HeaderMap| async move {
                    let mode = *st.mode.lock().unwrap();
                    let auth = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    if mode == 2 || auth != "Bearer test-9r-key" {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(serde_json::json!({ "error": "unauthorized" })),
                        );
                    }
                    if mode == 1 {
                        return (StatusCode::OK, Json(serde_json::json!({ "data": [] })));
                    }
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "data": [{ "id": "groq/llama-3.1-8b-instant", "owned_by": "groq" }]
                        })),
                    )
                }),
            )
            .route(
                "/v1/chat/completions",
                post(|AxState(st): AxState<MockRouterState>, Json(payload): Json<serde_json::Value>| async move {
                    *st.last_chat_body.lock().unwrap() = Some(payload.clone());
                    let model_ok = payload["model"] == "groq/llama-3.1-8b-instant";
                    let stream_ok = payload["stream"] == false;
                    if model_ok && stream_ok {
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "choices": [{ "message": { "content": "Halo dari mock 9router!" } }],
                                "usage": { "prompt_tokens": 6, "completion_tokens": 5, "total_tokens": 11 }
                            })),
                        )
                    } else {
                        (
                            StatusCode::BAD_REQUEST,
                            Json(serde_json::json!({ "error": { "message": "model or stream mismatch" } })),
                        )
                    }
                }),
            )
            .with_state(mstate.clone());

        let rlistener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let raddr = rlistener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(rlistener, mock_router).await;
        });

        let (base, admin_token, _cfg, hall_db) = spawn_test_server_full().await;
        let client = Client::new();

        // Point to mock router WITHOUT /v1 suffix to verify normalization
        let save_res = client
            .put(format!("{base}/api/v2/admin/ai/settings"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "router_base_url": format!("http://{raddr}"),
                "router_api_key": "test-9r-key",
                "hybrid_direct_fallback": false,
                "auto_switch_threshold_pct": 90,
                "per_user_rpm_limit": 20,
                "zero_id_enabled": true,
                "medical_web_search_enabled": false,
                "server_access_mode": "private",
                "publish_domain": ""
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(save_res.status(), reqwest::StatusCode::OK);
        assert_eq!(
            hall_db.get_ai_settings().unwrap().router_base_url,
            format!("http://{raddr}/v1")
        );

        // Scenario A: free/auto resolves groq/llama-3.1-8b-instant with stream:false
        let st_ok: serde_json::Value = client
            .get(format!("{base}/api/v2/chat/status"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(st_ok["status"], "Siap");
        assert_eq!(st_ok["ready"], true);

        let chat_ok: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({ "message": "halo" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(chat_ok["status_label"], "Siap");
        assert_eq!(chat_ok["quota_exhausted"], false);
        assert_eq!(chat_ok["reply"], "Halo dari mock 9router!");
        let sent_payload = mstate.last_chat_body.lock().unwrap().clone().unwrap();
        assert_eq!(sent_payload["model"], "groq/llama-3.1-8b-instant");
        assert_eq!(sent_payload["stream"], false);

        // Scenario B: empty /v1/models -> ok=false, auth_ok=true, models_count=0, status="Belum Terhubung"
        *mstate.mode.lock().unwrap() = 1;
        let tc_empty: serde_json::Value = client
            .post(format!("{base}/api/v2/admin/ai/test-connection"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({ "endpoint": format!("http://{raddr}") }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(tc_empty["ok"], false);
        assert_eq!(tc_empty["auth_ok"], true);
        assert_eq!(tc_empty["models_count"], 0);

        let st_empty_text = client
            .get(format!("{base}/api/v2/chat/status"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let st_empty: serde_json::Value = serde_json::from_str(&st_empty_text).unwrap();
        assert_eq!(st_empty["status"], "Belum Terhubung");
        assert_eq!(st_empty["ready"], false);
        assert!(!st_empty_text.to_ascii_lowercase().contains("9router"));

        // Scenario C: 401 unauthorized -> ok=false, reachable=true, auth_ok=false, status_code=401
        *mstate.mode.lock().unwrap() = 2;
        let tc_401: serde_json::Value = client
            .post(format!("{base}/api/v2/admin/ai/test-connection"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({ "endpoint": format!("http://{raddr}/v1"), "api_key": "wrong-key" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(tc_401["ok"], false);
        assert_eq!(tc_401["reachable"], true);
        assert_eq!(tc_401["auth_ok"], false);
        assert_eq!(tc_401["status_code"], 401);

        // Scenario D: reset-cooldown requires token (401) and clears cooldown with token (200); settings save also clears
        hall_db
            .set_model_cooldown("9router-free-primary", db::now_unix_i64() + 600, "HTTP 400: test")
            .unwrap();
        let rc_unauth = client
            .post(format!("{base}/api/v2/admin/ai/models/reset-cooldown"))
            .send()
            .await
            .unwrap();
        assert_eq!(rc_unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

        let rc_ok = client
            .post(format!("{base}/api/v2/admin/ai/models/reset-cooldown"))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap();
        assert_eq!(rc_ok.status(), reqwest::StatusCode::OK);
        let m_after = hall_db
            .list_models()
            .unwrap()
            .into_iter()
            .find(|m| m.id == "9router-free-primary")
            .unwrap();
        assert_eq!(m_after.cooldown_until, 0);
        assert_eq!(m_after.last_error, "");

        hall_db
            .set_model_cooldown("9router-free-primary", db::now_unix_i64() + 600, "HTTP 500: test")
            .unwrap();
        let save_clear = client
            .put(format!("{base}/api/v2/admin/ai/settings"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "router_base_url": format!("http://{raddr}/v1"),
                "hybrid_direct_fallback": false,
                "auto_switch_threshold_pct": 90,
                "per_user_rpm_limit": 20,
                "zero_id_enabled": true,
                "medical_web_search_enabled": false,
                "server_access_mode": "private",
                "publish_domain": ""
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(save_clear.status(), reqwest::StatusCode::OK);
        let m_after_save = hall_db
            .list_models()
            .unwrap()
            .into_iter()
            .find(|m| m.id == "9router-free-primary")
            .unwrap();
        assert_eq!(m_after_save.cooldown_until, 0);
        assert_eq!(m_after_save.last_error, "");
    }

    #[tokio::test]
    async fn test_v2203_bridge_v1_multiprofile_food_hybrid_and_antihallucination() {
        use axum::extract::State as AxState;
        use std::sync::{Arc as StdArc, Mutex as StdMutex};

        #[derive(Clone, Default)]
        struct MockState {
            ai_turn: StdArc<StdMutex<u8>>,
            last_ai_user_msg: StdArc<StdMutex<String>>,
            bugar_logs_calls: StdArc<StdMutex<Vec<(String, String, serde_json::Value)>>>,
            dm_tx_calls: StdArc<StdMutex<Vec<(String, String, serde_json::Value)>>>,
        }

        let mst = MockState::default();

        // Mock AI router (returns false claim + <bh_drafts> on Turn 1 & Turn 3)
        let mock_ai = Router::new()
            .route(
                "/v1/models",
                get(|headers: axum::http::HeaderMap| async move {
                    let auth = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    if auth != "Bearer real-router-key" {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(serde_json::json!({
                                "error": { "message": "Invalid gateway key from mock 9router" }
                            })),
                        );
                    }
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "data": [{ "id": "groq/llama-3.1-8b-instant" }]
                        })),
                    )
                }),
            )
            .route(
                "/v1/chat/completions",
                post(|AxState(st): AxState<MockState>, Json(payload): Json<serde_json::Value>| async move {
                    let user_content = payload["messages"]
                        .as_array()
                        .and_then(|arr| arr.last())
                        .and_then(|m| m["content"].as_str())
                        .unwrap_or("")
                        .to_string();
                    *st.last_ai_user_msg.lock().unwrap() = user_content;
                    let mut turn = st.ai_turn.lock().unwrap();
                    *turn += 1;
                    let reply = if *turn == 1 {
                        "Catatan sudah tersimpan di Bugar ya!\n<bh_drafts>[{\"target_app\":\"bugar\",\"draft_type\":\"food\",\"food_name\":\"Mie Chili Oil\",\"meal_type\":\"breakfast\",\"serving_count\":1,\"serving_unit\":\"porsi\",\"calories\":520,\"protein_g\":14,\"carbs_g\":62,\"fat_g\":24,\"estimated_by_ai\":true},{\"target_app\":\"bugar\",\"draft_type\":\"habit\",\"water_ml\":250}]</bh_drafts>"
                    } else {
                        "Catatan sudah saya masukkan ke Bugar!\n<bh_drafts>[{\"target_app\":\"bugar\",\"draft_type\":\"food\",\"food_name\":\"Nasi Uduk\",\"meal_type\":\"breakfast\",\"serving_count\":1,\"serving_unit\":\"porsi\",\"calories\":450,\"protein_g\":12,\"carbs_g\":58,\"fat_g\":18,\"estimated_by_ai\":true}]</bh_drafts>"
                    };
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "choices": [{ "message": { "content": reply } }],
                            "usage": { "prompt_tokens": 12, "completion_tokens": 20, "total_tokens": 32 }
                        })),
                    )
                }),
            )
            .with_state(mst.clone());

        // Mock Bugar Bridge API v1
        let mock_bugar = Router::new()
            .route(
                "/api/bridge/v1/health",
                get(|headers: axum::http::HeaderMap| async move {
                    let tok = headers
                        .get("x-bridge-token")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    if tok != "bhb_bugar_a" && tok != "bhb_bugar_b" {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(serde_json::json!({ "ok": false, "message": "Invalid token" })),
                        );
                    }
                    let acct = if tok == "bhb_bugar_a" { "Faisal" } else { "Istri" };
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "app": "bugar",
                            "api_version": "1",
                            "scopes": ["read", "write"],
                            "account_name": acct
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/summary",
                get(|| async {
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "nutrition": { "total_calories": 0, "total_protein_g": 0, "count": 0 },
                            "profile": { "target_calories": 2000 },
                            "daily_habit": { "water_ml": 0 },
                            "cardio_logs": [],
                            "workout_logs": []
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/logs",
                post(|AxState(st): AxState<MockState>, headers: axum::http::HeaderMap, Json(body): Json<serde_json::Value>| async move {
                    let tok = headers
                        .get("x-bridge-token")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    let idem = headers
                        .get("idempotency-key")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    st.bugar_logs_calls.lock().unwrap().push((tok, idem, body));
                    (
                        StatusCode::CREATED,
                        Json(serde_json::json!({ "ok": true, "idempotent_replay": false, "applied_count": 1 })),
                    )
                }),
            )
            .with_state(mst.clone());

        // Mock DompetMungil Bridge API v1
        let mock_dm = Router::new()
            .route(
                "/api/bridge/v1/health",
                get(|headers: axum::http::HeaderMap| async move {
                    let tok = headers
                        .get("x-bridge-token")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    if tok != "bhb_dm_a" {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(serde_json::json!({ "ok": false, "message": "Invalid token" })),
                        );
                    }
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "app": "dompetmungil",
                            "api_version": "1",
                            "scopes": ["read", "write"],
                            "owner_username": "faisal"
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/accounts",
                get(|| async {
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "accounts": [{ "id": "acc_cash", "name": "Dompet Utama", "type": "cash", "balance": 250000 }]
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/categories",
                get(|| async {
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "categories": [{ "id": "cat_food", "name": "Makan", "type": "expense" }]
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/summary",
                get(|| async {
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "overview": { "total_balance": 250000, "month_income": 0, "month_expense": 0 }
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/transactions",
                post(|AxState(st): AxState<MockState>, headers: axum::http::HeaderMap, Json(body): Json<serde_json::Value>| async move {
                    let tok = headers
                        .get("x-bridge-token")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    let idem = headers
                        .get("idempotency-key")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    st.dm_tx_calls.lock().unwrap().push((tok, idem, body));
                    (
                        StatusCode::CREATED,
                        Json(serde_json::json!({ "ok": true, "id": "tx_1", "idempotent_replay": false })),
                    )
                }),
            )
            .with_state(mst.clone());

        let ai_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ai_addr = ai_listener.local_addr().unwrap();
        tokio::spawn(async move { let _ = axum::serve(ai_listener, mock_ai).await; });

        let b_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b_addr = b_listener.local_addr().unwrap();
        tokio::spawn(async move { let _ = axum::serve(b_listener, mock_bugar).await; });

        let d_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let d_addr = d_listener.local_addr().unwrap();
        tokio::spawn(async move { let _ = axum::serve(d_listener, mock_dm).await; });

        let (base, admin_token, _cfg, hall_db) = spawn_test_server_full().await;
        let client = Client::new();

        // Configure AI settings and bridge app URLs
        client
            .put(format!("{base}/api/v2/admin/ai/settings"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "router_base_url": format!("http://{ai_addr}/v1"),
                "router_api_key": "real-router-key",
                "hybrid_direct_fallback": false,
                "auto_switch_threshold_pct": 90,
                "per_user_rpm_limit": 30,
                "zero_id_enabled": true,
                "medical_web_search_enabled": false,
                "server_access_mode": "private",
                "publish_domain": ""
            }))
            .send()
            .await
            .unwrap();
        hall_db
            .upsert_bridge_app(&db::BridgeAppRow {
                slug: "bugar".to_string(),
                display_name: "Bugar".to_string(),
                app_type: "bugar".to_string(),
                local_url: format!("http://{b_addr}"),
                enabled: true,
                aliases: "bugar".to_string(),
            })
            .unwrap();
        hall_db
            .upsert_bridge_app(&db::BridgeAppRow {
                slug: "dompetmungil".to_string(),
                display_name: "DompetMungil".to_string(),
                app_type: "dompetmungil".to_string(),
                local_url: format!("http://{d_addr}"),
                enabled: true,
                aliases: "dompetmungil".to_string(),
            })
            .unwrap();

        // 1. Unauthenticated admin profile mutation -> 401
        let unauth = client
            .post(format!("{base}/api/v2/admin/bridge/profiles"))
            .json(&serde_json::json!({ "id": "x", "display_name": "X" }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

        // 2. Create 2 profiles (profile-a default no PIN, profile-b with Argon2 PIN)
        let pa = client
            .post(format!("{base}/api/v2/admin/bridge/profiles"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "id": "profile-a",
                "display_name": "Faisal",
                "bugar_token": "bhb_bugar_a",
                "dm_token": "bhb_dm_a",
                "is_default": true
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(pa.status(), reqwest::StatusCode::OK);

        let pb = client
            .post(format!("{base}/api/v2/admin/bridge/profiles"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({
                "id": "profile-b",
                "display_name": "Istri",
                "pin": "4321",
                "bugar_token": "bhb_bugar_b",
                "is_default": false
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(pb.status(), reqwest::StatusCode::OK);

        // Probe profile-a -> populates account_label & default DompetMungil wallet
        let probe_a: serde_json::Value = client
            .post(format!("{base}/api/v2/admin/bridge/profiles/profile-a/test"))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(probe_a["bugar"]["ok"], true);
        assert_eq!(probe_a["bugar"]["account_label"], "Faisal");
        assert_eq!(probe_a["dompetmungil"]["ok"], true);
        assert_eq!(probe_a["profile"]["dm_default_account_id"], "acc_cash");

        // Verify PIN enforcement on profile-b
        let locked_chat = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({ "message": "halo", "profile_id": "profile-b" }))
            .send()
            .await
            .unwrap();
        assert_eq!(locked_chat.status(), reqwest::StatusCode::UNAUTHORIZED);
        let locked_j: serde_json::Value = locked_chat.json().await.unwrap();
        assert_eq!(locked_j["needs_profile_unlock"], true);

        let wrong_pin = client
            .post(format!("{base}/api/v2/bridge/profiles/profile-b/unlock"))
            .json(&serde_json::json!({ "pin": "0000" }))
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_pin.status(), reqwest::StatusCode::UNAUTHORIZED);

        let unlock_ok: serde_json::Value = client
            .post(format!("{base}/api/v2/bridge/profiles/profile-b/unlock"))
            .json(&serde_json::json!({ "pin": "4321" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(unlock_ok["ok"], true);
        let pb_token = unlock_ok["profile_token"].as_str().unwrap().to_string();
        assert!(!pb_token.is_empty());

        // 3. Turn 1: Breakfast story with profile name -> Zero-ID masked to [USER], anti-hallucination rewrites reply, creates PENDING food + water 250ml
        let t1: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({
                "message": "Halo saya Faisal, pagi ini sarapan mie chili oil 1 porsi dan minum air putih",
                "profile_id": "profile-a"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(t1["confirmed_now"], false);
        let sent_to_ai = mst.last_ai_user_msg.lock().unwrap().clone();
        assert!(!sent_to_ai.contains("Faisal"), "Zero-ID must mask profile name: {sent_to_ai}");
        assert!(sent_to_ai.contains("[USER]"), "Zero-ID must replace name with [USER]: {sent_to_ai}");

        let reply1 = t1["reply"].as_str().unwrap().to_ascii_lowercase();
        assert!(!reply1.contains("catatan sudah tersimpan"), "Anti-hallucination must block false claim: {reply1}");
        assert!(reply1.contains("belum disimpan"), "Anti-hallucination must state draft is pending: {reply1}");

        let t1_drafts = t1["drafts"].as_array().unwrap();
        assert!(t1_drafts.iter().any(|d| d["draft_type"] == "food" && d["status"] == "PENDING"));
        assert!(t1_drafts.iter().any(|d| d["draft_type"] == "habit" && d["status"] == "PENDING"));
        assert_eq!(mst.bugar_logs_calls.lock().unwrap().len(), 0);

        // 4. Profile isolation: cannot confirm profile-a draft using profile-b
        let food_draft_id = t1_drafts
            .iter()
            .find(|d| d["draft_type"] == "food")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let mismatch = client
            .post(format!("{base}/api/v2/bridge/drafts/{food_draft_id}/confirm"))
            .header("X-Profile-Token", &pb_token)
            .json(&serde_json::json!({ "profile_id": "profile-b" }))
            .send()
            .await
            .unwrap();
        assert_eq!(mismatch.status(), reqwest::StatusCode::CONFLICT);

        // 5. Turn 2: Hybrid confirmation executes real HTTP POST /api/bridge/v1/logs with X-Bridge-Token & Idempotency-Key (0 AI tokens)
        let t2: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({
                "message": "okey masukkan ya ke bugar yah",
                "profile_id": "profile-a"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(t2["ai_called"], false);
        assert_eq!(t2["tokens_used"], 0);
        assert_eq!(t2["confirmed_now"], true);
        let t2_drafts = t2["drafts"].as_array().unwrap();
        assert!(t2_drafts.iter().all(|d| d["status"] == "CONFIRMED"));

        let calls = mst.bugar_logs_calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2);
        let food_call = calls.iter().find(|(_, _, b)| b["food_logs"].as_array().map(|a| !a.is_empty()).unwrap_or(false)).unwrap();
        assert_eq!(food_call.0, "bhb_bugar_a");
        assert_eq!(food_call.1, food_draft_id);
        assert_eq!(food_call.2["food_logs"][0]["meal_type"], "breakfast");
        let habit_call = calls.iter().find(|(_, _, b)| b["daily_habit_logs"].as_array().map(|a| !a.is_empty()).unwrap_or(false)).unwrap();
        assert_eq!(habit_call.0, "bhb_bugar_a");
        assert_eq!(habit_call.2["daily_habit_logs"][0]["water_ml"], 250.0);

        // 6. Turn 3: Confirmation phrase with NO pending drafts must NOT auto-save
        let t3: serde_json::Value = client
            .post(format!("{base}/api/v2/chat"))
            .json(&serde_json::json!({
                "message": "masukkan ke bugar",
                "profile_id": "profile-a"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(t3["confirmed_now"], false);
        let t3_drafts = t3["drafts"].as_array().unwrap();
        assert_eq!(t3_drafts.len(), 1);
        assert_eq!(t3_drafts[0]["status"], "PENDING");
        assert_eq!(mst.bugar_logs_calls.lock().unwrap().len(), 2);

        // 7. probe_router_models detects bullet char (400) & surfaces raw HTTP 401 message
        let probe_bullet = ai_engine::probe_router_models(
            &client,
            &format!("http://{ai_addr}/v1"),
            Some("sk-••••1234"),
            2000,
        )
        .await;
        assert_eq!(probe_bullet.reachable, true);
        assert_eq!(probe_bullet.auth_ok, false);
        assert_eq!(probe_bullet.status_code, 400);

        let probe_401 = ai_engine::probe_router_models(
            &client,
            &format!("http://{ai_addr}/v1"),
            Some("wrong-token"),
            2000,
        )
        .await;
        assert_eq!(probe_401.reachable, true);
        assert_eq!(probe_401.auth_ok, false);
        assert_eq!(probe_401.status_code, 401);
        assert!(probe_401.message.contains("Invalid gateway key from mock 9router"), "Expected raw 401 message, got: {}", probe_401.message);
    }

    #[tokio::test]
    async fn test_v2204_master_bridge_lazy_login_multidevice_and_admin_revoke() {
        use axum::extract::State as AxState;
        use std::sync::{Arc, Mutex};
        use tokio::net::TcpListener;

        #[derive(Clone, Default)]
        struct MasterMockState {
            bugar_writes: Arc<Mutex<Vec<(String, String, String, serde_json::Value)>>>,
        }
        let mstate = MasterMockState::default();

        let mock_bugar = Router::new()
            .route(
                "/api/bridge/v1/health",
                get(|headers: axum::http::HeaderMap| async move {
                    let tok = headers
                        .get("x-bridge-token")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    if tok == "bhb_master_bugar" {
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "ok": true,
                                "app": "bugar",
                                "api_version": "1",
                                "is_master": true,
                                "scopes": ["read", "write", "admin"],
                                "users_count": 2
                            })),
                        )
                    } else if tok == "bhb_non_master" {
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "ok": true,
                                "app": "bugar",
                                "api_version": "1",
                                "is_master": false,
                                "scopes": ["read", "write"],
                                "users_count": 0
                            })),
                        )
                    } else {
                        (
                            StatusCode::UNAUTHORIZED,
                            Json(serde_json::json!({ "ok": false, "message": "Invalid token" })),
                        )
                    }
                }),
            )
            .route(
                "/api/bridge/v1/users",
                get(|headers: axum::http::HeaderMap| async move {
                    let tok = headers
                        .get("x-bridge-token")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    if tok != "bhb_master_bugar" {
                        return (
                            StatusCode::FORBIDDEN,
                            Json(serde_json::json!({ "ok": false, "message": "Master only" })),
                        );
                    }
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({
                            "ok": true,
                            "users": [
                                { "id": "u_faisal", "username": "faisal", "display_name": "Faisal", "is_app_admin": true },
                                { "id": "u_rina", "username": "rina", "display_name": "Rina", "is_app_admin": false }
                            ]
                        })),
                    )
                }),
            )
            .route(
                "/api/bridge/v1/users/verify",
                post(|Json(body): Json<serde_json::Value>| async move {
                    let u = body["username"].as_str().unwrap_or("");
                    let p = body["password"].as_str().unwrap_or("");
                    if u == "faisal" && p == "pass-faisal" {
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "ok": true,
                                "user": { "id": "u_faisal", "username": "faisal", "display_name": "Faisal" }
                            })),
                        )
                    } else if u == "rina" && p == "pass-rina" {
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "ok": true,
                                "user": { "id": "u_rina", "username": "rina", "display_name": "Rina" }
                            })),
                        )
                    } else {
                        (
                            StatusCode::UNAUTHORIZED,
                            Json(serde_json::json!({ "ok": false, "message": "Username atau password salah" })),
                        )
                    }
                }),
            )
            .route(
                "/api/bridge/v1/logs",
                post(
                    |AxState(st): AxState<MasterMockState>,
                     headers: axum::http::HeaderMap,
                     Json(body): Json<serde_json::Value>| async move {
                        let tok = headers
                            .get("x-bridge-token")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        let acct = headers
                            .get("x-bridge-account-id")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        let idem = headers
                            .get("idempotency-key")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        st.bugar_writes.lock().unwrap().push((tok, acct, idem, body));
                        (
                            StatusCode::CREATED,
                            Json(serde_json::json!({ "ok": true, "idempotent_replay": false })),
                        )
                    },
                ),
            )
            .with_state(mstate.clone());

        let b_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b_addr = b_listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(b_listener, mock_bugar).await;
        });

        let (base, admin_token, _cfg, hall_db) = spawn_test_server_full().await;
        let client = Client::new();
        hall_db
            .upsert_bridge_app(&db::BridgeAppRow {
                slug: "bugar".to_string(),
                display_name: "Bugar".to_string(),
                app_type: "bugar".to_string(),
                local_url: format!("http://{b_addr}"),
                enabled: true,
                aliases: "bugar".to_string(),
            })
            .unwrap();

        // 1. Admin rejects non-master token on probe, then accepts Master token
        let unauth_admin = client
            .put(format!("{base}/api/v2/admin/bridge/master"))
            .json(&serde_json::json!({ "app_slug": "bugar", "token": "bhb_non_master" }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth_admin.status(), reqwest::StatusCode::UNAUTHORIZED);

        client
            .put(format!("{base}/api/v2/admin/bridge/master"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({ "app_slug": "bugar", "token": "bhb_non_master" }))
            .send()
            .await
            .unwrap();
        let bad_probe: serde_json::Value = client
            .post(format!("{base}/api/v2/admin/bridge/master/bugar/test"))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(bad_probe["ok"], false);

        client
            .put(format!("{base}/api/v2/admin/bridge/master"))
            .header("X-Admin-Token", &admin_token)
            .json(&serde_json::json!({ "app_slug": "bugar", "token": "bhb_master_bugar" }))
            .send()
            .await
            .unwrap();
        let good_probe: serde_json::Value = client
            .post(format!("{base}/api/v2/admin/bridge/master/bugar/test"))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(good_probe["ok"], true);
        assert_eq!(good_probe["probe"]["users_count"], 2);

        // 2. Unlinked draft creation & confirm returns 401 NEEDS_APP_LOGIN with zero upstream writes
        let drafts = bridge::parse_and_store_local_drafts_for_profile(
            &hall_db,
            "Tadi lari pagi 5 km 30 menit",
            "",
            "",
            "Belum login Bugar (belum tersimpan)",
            "",
            "",
            "",
        );
        assert_eq!(drafts.len(), 1);
        let did = drafts[0].id.clone();

        let confirm_unlinked = client
            .post(format!("{base}/api/v2/bridge/drafts/{did}/confirm"))
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(confirm_unlinked.status(), reqwest::StatusCode::UNAUTHORIZED);
        let cu_json: serde_json::Value = confirm_unlinked.json().await.unwrap();
        assert_eq!(cu_json["status"], "NEEDS_APP_LOGIN");
        assert_eq!(cu_json["needs_app_login"], true);
        assert_eq!(cu_json["login_app"], "bugar");
        assert_eq!(mstate.bugar_writes.lock().unwrap().len(), 0);
        assert_eq!(hall_db.get_draft(&did).unwrap().unwrap().status, "PENDING");

        // 3. Lazy 1-step login: directory + link + immediate confirm sends Master + Account ID + Idempotency-Key
        let dir_json: serde_json::Value = client
            .get(format!("{base}/api/v2/bridge/device/directory?app=bugar"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(dir_json["users"].as_array().unwrap().len(), 2);

        let link1: serde_json::Value = client
            .post(format!("{base}/api/v2/bridge/device/link"))
            .json(&serde_json::json!({
                "app": "bugar",
                "username": "faisal",
                "password": "pass-faisal",
                "device_label": "HP Faisal"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(link1["ok"], true);
        let dev1_tok = link1["device_token"].as_str().unwrap().to_string();
        assert!(dev1_tok.starts_with("bhd_"));
        let dev1_id = link1["session"]["id"].as_str().unwrap().to_string();

        let confirm_ok: serde_json::Value = client
            .post(format!("{base}/api/v2/bridge/drafts/{did}/confirm"))
            .header("X-Device-Token", &dev1_tok)
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(confirm_ok["ok"], true);
        assert_eq!(confirm_ok["status"], "CONFIRMED");
        let writes = mstate.bugar_writes.lock().unwrap().clone();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].0, "bhb_master_bugar");
        assert_eq!(writes[0].1, "u_faisal");
        assert_eq!(writes[0].2, format!("hall-draft-{did}"));

        // 4. Multi-device peer count == 2, cross-user revoke -> 403, self-service peer revoke -> 200
        let link2: serde_json::Value = client
            .post(format!("{base}/api/v2/bridge/device/link"))
            .json(&serde_json::json!({
                "app": "bugar",
                "username": "faisal",
                "password": "pass-faisal",
                "device_label": "Laptop Faisal"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(link2["peer_count"], 2);
        let dev2_id = link2["session"]["id"].as_str().unwrap().to_string();

        let link_rina: serde_json::Value = client
            .post(format!("{base}/api/v2/bridge/device/link"))
            .json(&serde_json::json!({
                "app": "bugar",
                "username": "rina",
                "password": "pass-rina",
                "device_label": "HP Rina"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let rina_tok = link_rina["device_token"].as_str().unwrap().to_string();

        let cross_revoke = client
            .delete(format!("{base}/api/v2/bridge/device/sessions/{dev2_id}"))
            .header("X-Device-Token", &rina_tok)
            .send()
            .await
            .unwrap();
        assert_eq!(cross_revoke.status(), reqwest::StatusCode::FORBIDDEN);

        let peer_revoke: serde_json::Value = client
            .delete(format!("{base}/api/v2/bridge/device/sessions/{dev2_id}"))
            .header("X-Device-Token", &dev1_tok)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(peer_revoke["ok"], true);
        assert_eq!(peer_revoke["peer_count"], 1);

        // 5. Admin revokes dev1 -> status returns session: null, new draft confirm returns 401 NEEDS_APP_LOGIN
        let admin_revoke: serde_json::Value = client
            .delete(format!("{base}/api/v2/admin/bridge/devices/{dev1_id}"))
            .header("X-Admin-Token", &admin_token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(admin_revoke["ok"], true);
        assert_eq!(admin_revoke["revoked"], true);

        let after_status: serde_json::Value = client
            .get(format!("{base}/api/v2/bridge/device/status"))
            .header("X-Device-Token", &dev1_tok)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(after_status["session"].is_null());

        let drafts2 = bridge::parse_and_store_local_drafts_for_profile(
            &hall_db,
            "Lari 3 km 20 menit",
            "",
            "",
            "",
            "",
            "",
            "",
        );
        let confirm_after = client
            .post(format!("{base}/api/v2/bridge/drafts/{}/confirm", drafts2[0].id))
            .header("X-Device-Token", &dev1_tok)
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(confirm_after.status(), reqwest::StatusCode::UNAUTHORIZED);
    }
}
