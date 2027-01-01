use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::config::AppConfig;

#[derive(Debug, Clone, Serialize)]
pub struct ProxyApplyResult {
    pub ok: bool,
    pub engine: String,
    pub config_path: String,
    pub applied: bool,
    pub reloaded: bool,
    pub dry_run: bool,
    pub message: String,
    pub preview: String,
}

pub fn sanitize_subdomain_slug(slug: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in slug.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "app".to_string()
    } else {
        out
    }
}

fn clean_domain(raw: &str) -> String {
    let cleaned = raw.trim().trim_matches('.');
    if cleaned.is_empty() {
        "home.bumiayu.lan".to_string()
    } else {
        cleaned.to_string()
    }
}

fn clean_upstream(target_url: &str) -> String {
    let trimmed = target_url.trim();
    if trimmed.is_empty() {
        return "http://127.0.0.1:8080".to_string();
    }
    let normalized = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.starts_with(':') {
        format!("http://127.0.0.1{}", trimmed)
    } else {
        format!("http://{}", trimmed)
    };
    if let Ok(u) = reqwest::Url::parse(&normalized) {
        if let Some(host) = u.host_str() {
            return match u.port() {
                Some(port) => format!("{}://{}:{}", u.scheme(), host, port),
                None => format!("{}://{}", u.scheme(), host),
            };
        }
    }
    normalized
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn generate_caddyfile(cfg: &AppConfig, hall_port: u16) -> String {
    generate_caddyfile_with_ai(cfg, hall_port, None)
}

pub fn generate_caddyfile_with_ai(
    cfg: &AppConfig,
    hall_port: u16,
    ai_router_upstream: Option<(&str, u16)>,
) -> String {
    let domain = clean_domain(&cfg.reverse_proxy.base_domain);
    let scheme = if cfg.reverse_proxy.scheme == "http" {
        "http"
    } else {
        "https"
    };
    let prefix = if scheme == "http" { "http://" } else { "" };
    let hall_origin = format!("{}://hall.{}", scheme, domain);

    let mut blocks = vec![
        "# Caddyfile untuk Bumiayu Hall v2 dan WebApps".to_string(),
        "# Simpan ke /etc/caddy/Caddyfile lalu jalankan: sudo systemctl reload caddy".to_string(),
        String::new(),
        format!("{}hall.{} {{", prefix, domain),
        format!("    reverse_proxy 127.0.0.1:{}", hall_port),
        "}".to_string(),
    ];

    let mut has_router_tile = false;
    for tile in &cfg.tiles {
        let sub = sanitize_subdomain_slug(&tile.slug);
        if sub == "9router" || sub == "9router-go" || sub == "9routerx" {
            has_router_tile = true;
        }
        let upstream = clean_upstream(&tile.target_url);
        blocks.push(String::new());
        blocks.push(format!("# {} ({})", tile.name, tile.category));
        blocks.push(format!("{}{}.{} {{", prefix, sub, domain));
        blocks.push(format!("    reverse_proxy {}", upstream));
        blocks.push("    header {".to_string());
        blocks.push("        -X-Frame-Options".to_string());
        blocks.push(format!(
            "        Content-Security-Policy \"frame-ancestors 'self' {}\"",
            hall_origin
        ));
        blocks.push("    }".to_string());
        blocks.push("}".to_string());
    }

    if let Some((sub, port)) = ai_router_upstream {
        if !has_router_tile {
            let safe_sub = sanitize_subdomain_slug(sub);
            blocks.push(String::new());
            blocks.push(format!("# AI Router Gateway ({})", safe_sub));
            blocks.push(format!("{}{}.{} {{", prefix, safe_sub, domain));
            blocks.push(format!("    reverse_proxy 127.0.0.1:{}", port));
            blocks.push("    header {".to_string());
            blocks.push("        -X-Frame-Options".to_string());
            blocks.push(format!(
                "        Content-Security-Policy \"frame-ancestors 'self' {}\"",
                hall_origin
            ));
            blocks.push("    }".to_string());
            blocks.push("}".to_string());
        }
    }

    blocks.join("\n")
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn generate_nginx_config(cfg: &AppConfig, hall_port: u16) -> String {
    generate_nginx_config_with_ai(cfg, hall_port, None)
}

pub fn generate_nginx_config_with_ai(
    cfg: &AppConfig,
    hall_port: u16,
    ai_router_upstream: Option<(&str, u16)>,
) -> String {
    let domain = clean_domain(&cfg.reverse_proxy.base_domain);
    let scheme = if cfg.reverse_proxy.scheme == "http" {
        "http"
    } else {
        "https"
    };
    let hall_origin = format!("{}://hall.{}", scheme, domain);
    let listen_line = if scheme == "https" {
        "    listen 443 ssl http2;"
    } else {
        "    listen 80;"
    };
    let ssl_comment = if scheme == "https" {
        format!(
            "    # Sesuaikan path sertifikat TLS Anda:\n    # ssl_certificate /etc/ssl/certs/{}.crt;\n    # ssl_certificate_key /etc/ssl/private/{}.key;",
            domain, domain
        )
    } else {
        String::new()
    };

    let build_block = |server_name: &str, upstream: &str, label: &str, allow_embed: bool| {
        let mut lines = vec![
            format!("# {}", label),
            "server {".to_string(),
            listen_line.to_string(),
            format!("    server_name {};", server_name),
        ];
        if !ssl_comment.is_empty() {
            lines.push(ssl_comment.clone());
        }
        lines.push("    client_max_body_size 0;".to_string());
        lines.push("    location / {".to_string());
        lines.push(format!("        proxy_pass {};", upstream));
        lines.push("        proxy_http_version 1.1;".to_string());
        lines.push("        proxy_set_header Upgrade $http_upgrade;".to_string());
        lines.push("        proxy_set_header Connection \"upgrade\";".to_string());
        lines.push("        proxy_set_header Host $host;".to_string());
        lines.push("        proxy_set_header X-Real-IP $remote_addr;".to_string());
        lines.push("        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;".to_string());
        lines.push("        proxy_set_header X-Forwarded-Proto $scheme;".to_string());
        lines.push("        proxy_buffering off;".to_string());
        lines.push("        proxy_read_timeout 86400s;".to_string());
        if allow_embed {
            lines.push("        proxy_hide_header X-Frame-Options;".to_string());
            lines.push(format!(
                "        add_header Content-Security-Policy \"frame-ancestors 'self' {}\" always;",
                hall_origin
            ));
        }
        lines.push("    }".to_string());
        lines.push("}".to_string());
        lines.join("\n")
    };

    let mut sections = vec![
        "# Konfigurasi Nginx Reverse Proxy Bumiayu Hall v2 (WebSocket, streaming, dan embed Kantor)"
            .to_string(),
        "# Simpan ke /etc/nginx/sites-available/bumiayu-hall lalu aktifkan dan reload nginx"
            .to_string(),
        String::new(),
        build_block(
            &format!("hall.{}", domain),
            &format!("http://127.0.0.1:{}", hall_port),
            "Bumiayu Hall",
            false,
        ),
    ];

    let mut has_router_tile = false;
    for tile in &cfg.tiles {
        let sub = sanitize_subdomain_slug(&tile.slug);
        if sub == "9router" || sub == "9router-go" || sub == "9routerx" {
            has_router_tile = true;
        }
        let upstream = clean_upstream(&tile.target_url);
        sections.push(String::new());
        sections.push(build_block(
            &format!("{}.{}", sub, domain),
            &upstream,
            &format!("{} ({})", tile.name, tile.category),
            true,
        ));
    }

    if let Some((sub, port)) = ai_router_upstream {
        if !has_router_tile {
            let safe_sub = sanitize_subdomain_slug(sub);
            sections.push(String::new());
            sections.push(build_block(
                &format!("{}.{}", safe_sub, domain),
                &format!("http://127.0.0.1:{}", port),
                "AI Router Gateway",
                true,
            ));
        }
    }

    sections.join("\n")
}

pub fn default_proxy_path(engine: &str) -> &'static str {
    if engine.eq_ignore_ascii_case("nginx") {
        "/etc/nginx/sites-available/bumiayu-hall"
    } else {
        "/etc/caddy/Caddyfile"
    }
}

pub fn apply_and_reload_proxy(
    cfg: &AppConfig,
    hall_port: u16,
    has_systemd: bool,
    is_root: bool,
) -> ProxyApplyResult {
    apply_and_reload_proxy_with_ai(cfg, hall_port, has_systemd, is_root, None)
}

pub fn apply_and_reload_proxy_with_ai(
    cfg: &AppConfig,
    hall_port: u16,
    has_systemd: bool,
    is_root: bool,
    ai_router_upstream: Option<(&str, u16)>,
) -> ProxyApplyResult {
    let engine = if cfg.reverse_proxy.engine.eq_ignore_ascii_case("nginx") {
        "nginx"
    } else {
        "caddy"
    };
    let preview = if engine == "nginx" {
        generate_nginx_config_with_ai(cfg, hall_port, ai_router_upstream)
    } else {
        generate_caddyfile_with_ai(cfg, hall_port, ai_router_upstream)
    };
    let target_path = if cfg.reverse_proxy.config_path.trim().is_empty() {
        default_proxy_path(engine).to_string()
    } else {
        cfg.reverse_proxy.config_path.trim().to_string()
    };

    if !cfg.reverse_proxy.enabled || cfg.reverse_proxy.base_domain.trim().is_empty() {
        return ProxyApplyResult {
            ok: true,
            engine: engine.to_string(),
            config_path: target_path,
            applied: false,
            reloaded: false,
            dry_run: true,
            message: "Reverse Proxy belum diaktifkan atau domain dasar masih kosong. Preview konfigurasi tersedia.".to_string(),
            preview,
        };
    }

    if !has_systemd || !is_root {
        return ProxyApplyResult {
            ok: true,
            engine: engine.to_string(),
            config_path: target_path.clone(),
            applied: false,
            reloaded: false,
            dry_run: true,
            message: format!(
                "Mode aman aktif (non-systemd atau non-root). Salin preview ke {} lalu jalankan sudo systemctl reload {}.",
                target_path, engine
            ),
            preview,
        };
    }

    let path_obj = Path::new(&target_path);
    if let Some(parent) = path_obj.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return ProxyApplyResult {
                ok: false,
                engine: engine.to_string(),
                config_path: target_path,
                applied: false,
                reloaded: false,
                dry_run: false,
                message: format!("Gagal membuat direktori konfigurasi proxy: {}", e),
                preview,
            };
        }
    }

    let backup_path = format!("{}.bak", target_path);
    let had_backup = if path_obj.exists() {
        fs::copy(path_obj, &backup_path).is_ok()
    } else {
        false
    };

    if let Err(e) = fs::write(path_obj, &preview) {
        return ProxyApplyResult {
            ok: false,
            engine: engine.to_string(),
            config_path: target_path,
            applied: false,
            reloaded: false,
            dry_run: false,
            message: format!("Gagal menulis file konfigurasi proxy: {}", e),
            preview,
        };
    }

    if engine == "nginx" {
        let enabled_link = Path::new("/etc/nginx/sites-enabled/bumiayu-hall");
        if Path::new("/etc/nginx/sites-enabled").exists() && !enabled_link.exists() {
            #[cfg(unix)]
            {
                let _ = std::os::unix::fs::symlink(path_obj, enabled_link);
            }
        }
    }

    let validate = if engine == "nginx" {
        Command::new("nginx").arg("-t").output()
    } else {
        Command::new("caddy")
            .args(["validate", "--config", &target_path])
            .output()
    };

    if let Ok(out) = validate {
        if !out.status.success() {
            if had_backup {
                let _ = fs::copy(&backup_path, path_obj);
            }
            let err_txt = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return ProxyApplyResult {
                ok: false,
                engine: engine.to_string(),
                config_path: target_path,
                applied: false,
                reloaded: false,
                dry_run: false,
                message: format!(
                    "Validasi {} gagal, konfigurasi lama dipulihkan: {}",
                    engine, err_txt
                ),
                preview,
            };
        }
    }

    let reload = Command::new("systemctl")
        .args(["reload", engine])
        .output();
    match reload {
        Ok(out) if out.status.success() => ProxyApplyResult {
            ok: true,
            engine: engine.to_string(),
            config_path: target_path.clone(),
            applied: true,
            reloaded: true,
            dry_run: false,
            message: format!(
                "Konfigurasi {} berhasil ditulis ke {} dan di-reload.",
                engine, target_path
            ),
            preview,
        },
        Ok(out) => {
            let err_txt = String::from_utf8_lossy(&out.stderr).trim().to_string();
            ProxyApplyResult {
                ok: false,
                engine: engine.to_string(),
                config_path: target_path.clone(),
                applied: true,
                reloaded: false,
                dry_run: false,
                message: format!(
                    "Konfigurasi ditulis ke {}, namun reload {} gagal: {}",
                    target_path, engine, err_txt
                ),
                preview,
            }
        }
        Err(e) => ProxyApplyResult {
            ok: false,
            engine: engine.to_string(),
            config_path: target_path,
            applied: true,
            reloaded: false,
            dry_run: false,
            message: format!("Gagal menjalankan systemctl reload {}: {}", engine, e),
            preview,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{TileItem, TileSize};

    fn sample_cfg() -> AppConfig {
        let mut cfg = AppConfig::default();
        cfg.reverse_proxy.enabled = true;
        cfg.reverse_proxy.base_domain = "100-64-0-1.sslip.io".to_string();
        cfg.reverse_proxy.scheme = "https".to_string();
        cfg.tiles.push(TileItem {
            id: "senandung-1".to_string(),
            name: "Senandung".to_string(),
            slug: "Senandung Room!".to_string(),
            target_url: "http://127.0.0.1:8989".to_string(),
            public_url: None,
            icon: "music".to_string(),
            icon_url: None,
            color: "#076453".to_string(),
            size: TileSize::Medium,
            category: "Hiburan".to_string(),
            open_mode: None,
            managed_by: Some("hall".to_string()),
        });
        cfg
    }

    #[test]
    fn test_caddyfile_includes_frame_ancestors_and_sanitized_slug() {
        let out = generate_caddyfile(&sample_cfg(), 1001);
        assert!(out.contains("hall.100-64-0-1.sslip.io"));
        assert!(out.contains("senandung-room.100-64-0-1.sslip.io"));
        assert!(out.contains("-X-Frame-Options"));
        assert!(out.contains("frame-ancestors 'self' https://hall.100-64-0-1.sslip.io"));
    }

    #[test]
    fn test_nginx_config_includes_websocket_and_frame_ancestors() {
        let mut cfg = sample_cfg();
        cfg.reverse_proxy.engine = "nginx".to_string();
        let out = generate_nginx_config(&cfg, 1001);
        assert!(out.contains("proxy_set_header Upgrade $http_upgrade;"));
        assert!(out.contains("proxy_hide_header X-Frame-Options;"));
        assert!(out.contains("frame-ancestors 'self' https://hall.100-64-0-1.sslip.io"));
    }

    #[test]
    fn test_apply_dry_run_without_systemd() {
        let cfg = sample_cfg();
        let res = apply_and_reload_proxy(&cfg, 1001, false, false);
        assert!(res.ok);
        assert!(res.dry_run);
        assert!(!res.applied);
        assert!(res.preview.contains("frame-ancestors"));
    }
}
