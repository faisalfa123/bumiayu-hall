use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::catalog::{
    asset_candidates_for_arch, compute_file_sha256, detect_host_arch, fetch_github_latest_release,
    hall_asset_candidates, is_arch_compatible, is_newer_version, parse_sha256_for_asset,
    CatalogAppDef, DependencyStatus, ReleaseSnapshot, HALL_REPO,
};
use crate::config::{save_config, TileItem, TileSize};
use crate::proxy_apply;
use crate::state::AppState;

const APPS_ROOT: &str = "/opt/bumiayu-apps";
const ENV_ROOT: &str = "/etc/bumiayu-apps";
const DATA_ROOT: &str = "/var/lib";
const HDD_ROOT: &str = "/mnt/hdd1";
const SYSTEMD_ROOT: &str = "/etc/systemd/system";
const ALLOWED_DEPS: &[&str] = &["yt-dlp", "ffmpeg"];
const BIN_ROOT: &str = "/usr/local/bin";
const CLI_WRAPPER_MARKER: &str = "# bumiayu-hall-cli-wrapper";

pub fn canonical_unit_name(slug: &str) -> String {
    if slug == "9router-go" {
        "bumiayu-9router.service".to_string()
    } else {
        format!("bumiayu-{}.service", slug)
    }
}

pub fn render_cli_wrapper(
    slug: &str,
    bin_path: &str,
    env_path: &str,
    data_dir: &str,
    hdd_dir: &str,
) -> String {
    let extra_exports = match slug {
        "bugar" => format!(
            "export BUGAR_DB_PATH=\"${{BUGAR_DB_PATH:-{}/bugar.db}}\"\nexport BUGAR_HDD_DIR=\"${{BUGAR_HDD_DIR:-{}}}\"\n",
            data_dir, hdd_dir
        ),
        "dompetmungil" => format!("export DATA_DIR=\"${{DATA_DIR:-{}}}\"\n", data_dir),
        _ => String::new(),
    };
    format!(
        "#!/usr/bin/env bash\n{marker}\nset -a\nif [ -f \"{env_path}\" ]; then\n  . \"{env_path}\"\nfi\nset +a\n{extra_exports}exec \"{bin_path}\" \"$@\"\n",
        marker = CLI_WRAPPER_MARKER,
        env_path = env_path,
        extra_exports = extra_exports,
        bin_path = bin_path,
    )
}

fn install_cli_wrapper(
    slug: &str,
    bin_path: &Path,
    env_path: &str,
    data_dir: &str,
    hdd_dir: &str,
) {
    if slug.is_empty() || slug == "9router-go" {
        return;
    }
    let _ = fs::create_dir_all(BIN_ROOT);
    let wrapper_path = Path::new(BIN_ROOT).join(slug);
    if let Ok(meta) = fs::symlink_metadata(&wrapper_path) {
        let is_managed = !meta.file_type().is_symlink()
            && fs::read_to_string(&wrapper_path)
                .map(|c| c.contains(CLI_WRAPPER_MARKER))
                .unwrap_or(false);
        if !is_managed {
            let bak_path = Path::new(BIN_ROOT).join(format!("{}.pre-hall.bak", slug));
            if !bak_path.exists() && !meta.file_type().is_symlink() {
                let _ = fs::copy(&wrapper_path, &bak_path);
            }
        }
        if meta.file_type().is_symlink() {
            let _ = fs::remove_file(&wrapper_path);
        }
    }
    let content = render_cli_wrapper(slug, &bin_path.to_string_lossy(), env_path, data_dir, hdd_dir);
    if fs::write(&wrapper_path, content).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&wrapper_path, fs::Permissions::from_mode(0o755));
        }
    }
}

fn remove_managed_cli_wrapper(slug: &str) {
    if slug.is_empty() || slug == "9router-go" {
        return;
    }
    let wrapper_path = Path::new(BIN_ROOT).join(slug);
    if let Ok(meta) = fs::symlink_metadata(&wrapper_path) {
        if meta.is_file() && !meta.file_type().is_symlink() {
            let is_managed = fs::read_to_string(&wrapper_path)
                .map(|c| c.contains(CLI_WRAPPER_MARKER))
                .unwrap_or(false);
            if is_managed {
                let _ = fs::remove_file(&wrapper_path);
            }
        }
    }
}

fn sync_9router_go_binary(bin_path: &Path) {
    let stale_unit_name = "bumiayu-9router-go.service";
    let stale_unit_path = Path::new(SYSTEMD_ROOT).join(stale_unit_name);
    if stale_unit_path.exists() {
        let _ = Command::new("systemctl")
            .args(["stop", stale_unit_name])
            .output();
        let _ = Command::new("systemctl")
            .args(["disable", stale_unit_name])
            .output();
        let _ = fs::remove_file(&stale_unit_path);
        let _ = Command::new("systemctl").arg("daemon-reload").output();
    }

    let _ = fs::create_dir_all(BIN_ROOT);
    let target = Path::new(BIN_ROOT).join("9router-go");
    if let Ok(meta) = fs::symlink_metadata(&target) {
        if !meta.file_type().is_symlink() {
            let bak_path = Path::new(BIN_ROOT).join("9router-go.pre-hall.bak");
            if !bak_path.exists() {
                let _ = fs::copy(&target, &bak_path);
            }
        }
        let _ = fs::remove_file(&target);
    }

    #[cfg(unix)]
    {
        if std::os::unix::fs::symlink(bin_path, &target).is_err() {
            if fs::copy(bin_path, &target).is_ok() {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o755));
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = fs::copy(bin_path, &target);
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagerEnvironment {
    pub os: String,
    pub arch: String,
    pub has_systemd: bool,
    pub is_root: bool,
    pub mode: String,
}

impl ManagerEnvironment {
    pub fn detect() -> Self {
        let os = std::env::consts::OS.to_string();
        let arch = detect_host_arch();
        let has_systemd = os == "linux"
            && Path::new("/run/systemd/system").exists()
            && Command::new("which")
                .arg("systemctl")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
        let is_root = check_is_root();
        let mode = if has_systemd && is_root {
            "systemd_live".to_string()
        } else {
            "safe_readonly".to_string()
        };
        Self {
            os,
            arch,
            has_systemd,
            is_root,
            mode,
        }
    }

    pub fn can_mutate(&self) -> bool {
        self.has_systemd && self.is_root
    }

    #[cfg(test)]
    pub fn safe_mock(arch: &str) -> Self {
        Self {
            os: "linux".to_string(),
            arch: arch.to_string(),
            has_systemd: false,
            is_root: false,
            mode: "safe_readonly".to_string(),
        }
    }
}

fn check_is_root() -> bool {
    #[cfg(unix)]
    {
        if let Ok(out) = Command::new("id").arg("-u").output() {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout).trim() == "0";
            }
        }
        false
    }
    #[cfg(not(unix))]
    {
        false
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct JobEvent {
    pub job_id: String,
    pub slug: String,
    pub action: String,
    pub stage: String,
    pub progress_pct: u8,
    pub level: String,
    pub message: String,
    pub done: bool,
    pub success: Option<bool>,
    pub ts_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAppMeta {
    pub slug: String,
    pub name: String,
    pub version: String,
    pub port: u16,
    pub unit_name: String,
    pub binary_path: String,
    pub data_dir: String,
    pub hdd_dir: Option<String>,
    pub sha256: Option<String>,
    pub installed_at: u64,
    #[serde(default)]
    pub legacy_detected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectedAppState {
    pub installed: bool,
    pub running: bool,
    pub healthy: bool,
    pub legacy_detected: bool,
    pub version: Option<String>,
    pub port: Option<u16>,
    pub unit_name: Option<String>,
    pub data_dir: String,
    pub data_exists: bool,
    pub hdd_dir: String,
    pub hdd_exists: bool,
    pub managed_by: Option<String>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn validate_slug(slug: &str) -> Result<String, String> {
    let s = slug.trim().to_ascii_lowercase();
    if s.is_empty() || s.len() > 48 {
        return Err("Slug harus berisi 1 hingga 48 karakter".to_string());
    }
    if s.starts_with('-') || s.ends_with('-') {
        return Err("Slug tidak boleh diawali atau diakhiri tanda hubung".to_string());
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err("Slug hanya boleh berisi huruf kecil a-z, angka 0-9, dan '-'".to_string());
    }
    Ok(s)
}

pub fn is_allowed_dependency(dep: &str) -> bool {
    ALLOWED_DEPS.contains(&dep.trim())
}

pub fn pick_smart_port(preferred: u16, reserved: &HashSet<u16>) -> u16 {
    let mut port = preferred.max(1024);
    for _ in 0..500 {
        if !reserved.contains(&port) && TcpListener::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
        port = port.saturating_add(1);
    }
    preferred
}

fn parse_port_from_text(text: &str) -> Option<u16> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    for i in 0..tokens.len() {
        let tok = tokens[i];
        if (tok == "--port" || tok == "-p") && i + 1 < tokens.len() {
            if let Ok(p) = tokens[i + 1].trim_matches('"').parse::<u16>() {
                return Some(p);
            }
        }
        if let Some(rest) = tok.strip_prefix("--port=") {
            if let Ok(p) = rest.trim_matches('"').parse::<u16>() {
                return Some(p);
            }
        }
    }
    for line in text.lines() {
        let l = line.trim();
        for key in ["PORT=", "SENANDUNG_PORT="] {
            if let Some(val) = l.strip_prefix(key) {
                if let Ok(p) = val.trim().trim_matches('"').parse::<u16>() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn unit_is_active(unit_name: &str) -> bool {
    Command::new("systemctl")
        .args(["is-active", "--quiet", unit_name])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn read_metadata(slug: &str) -> Option<InstalledAppMeta> {
    let meta_path = Path::new(APPS_ROOT).join(slug).join("metadata.json");
    let raw = fs::read_to_string(meta_path).ok()?;
    serde_json::from_str::<InstalledAppMeta>(&raw).ok()
}

pub fn detect_app_state(app: &CatalogAppDef, env: &ManagerEnvironment) -> DetectedAppState {
    let data_dir = format!("{}/{}", DATA_ROOT, app.slug);
    let hdd_dir = format!("{}/{}", HDD_ROOT, app.slug);
    let data_exists = Path::new(&data_dir).exists();
    let hdd_exists = Path::new(&hdd_dir).exists();

    if let Some(meta) = read_metadata(&app.slug) {
        let running = if env.has_systemd {
            unit_is_active(&meta.unit_name)
        } else {
            false
        };
        return DetectedAppState {
            installed: true,
            running,
            healthy: running,
            legacy_detected: meta.legacy_detected,
            version: Some(meta.version),
            port: Some(meta.port),
            unit_name: Some(meta.unit_name),
            data_dir: meta.data_dir,
            data_exists,
            hdd_dir: meta.hdd_dir.unwrap_or(hdd_dir),
            hdd_exists,
            managed_by: Some("hall".to_string()),
        };
    }

    if env.has_systemd {
        let canonical_unit = canonical_unit_name(&app.slug);
        let mut candidates = vec![canonical_unit.clone()];
        let hall_unit = format!("bumiayu-{}.service", app.slug);
        if !candidates.contains(&hall_unit) {
            candidates.push(hall_unit);
        }
        for u in &app.legacy_units {
            if !candidates.contains(u) {
                candidates.push(u.clone());
            }
        }
        let default_unit = format!("{}.service", app.slug);
        if !candidates.contains(&default_unit) {
            candidates.push(default_unit);
        }

        for unit in candidates {
            let unit_path = Path::new(SYSTEMD_ROOT).join(&unit);
            if unit_path.exists() {
                let contents = fs::read_to_string(&unit_path).unwrap_or_default();
                let port = parse_port_from_text(&contents).or_else(|| {
                    let env_file = format!("/etc/{}/{}.env", app.slug, app.slug);
                    fs::read_to_string(env_file)
                        .ok()
                        .and_then(|s| parse_port_from_text(&s))
                });
                let running = unit_is_active(&unit);
                let is_legacy = unit != canonical_unit;
                return DetectedAppState {
                    installed: true,
                    running,
                    healthy: running,
                    legacy_detected: is_legacy,
                    version: None,
                    port: Some(port.unwrap_or(app.default_port)),
                    unit_name: Some(unit),
                    data_dir,
                    data_exists,
                    hdd_dir,
                    hdd_exists,
                    managed_by: Some(if is_legacy {
                        "legacy_systemd".to_string()
                    } else {
                        "hall".to_string()
                    }),
                };
            }
        }
    }

    DetectedAppState {
        installed: false,
        running: false,
        healthy: false,
        legacy_detected: false,
        version: None,
        port: Some(app.default_port),
        unit_name: None,
        data_dir,
        data_exists,
        hdd_dir,
        hdd_exists,
        managed_by: None,
    }
}

pub fn detect_all_apps_state(
    catalog: &[CatalogAppDef],
    env: &ManagerEnvironment,
) -> HashMap<String, DetectedAppState> {
    let mut map = HashMap::new();
    for app in catalog {
        map.insert(app.slug.clone(), detect_app_state(app, env));
    }
    map
}

pub fn check_dependencies(deps: &[String], env: &ManagerEnvironment) -> Vec<DependencyStatus> {
    deps.iter()
        .map(|dep| {
            let clean = dep.trim().to_string();
            let which_ok = Command::new("which")
                .arg(&clean)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            let version = if which_ok {
                let flag = if clean == "ffmpeg" {
                    "-version"
                } else {
                    "--version"
                };
                Command::new(&clean)
                    .arg(flag)
                    .output()
                    .ok()
                    .and_then(|o| {
                        let out = String::from_utf8_lossy(&o.stdout);
                        out.lines().next().map(|l| l.trim().chars().take(48).collect())
                    })
            } else {
                None
            };
            DependencyStatus {
                name: clean.clone(),
                installed: which_ok,
                version,
                can_install: env.can_mutate() && is_allowed_dependency(&clean),
            }
        })
        .collect()
}

pub fn install_optional_dependency(dep: &str, env: &ManagerEnvironment) -> Result<String, String> {
    let clean = dep.trim();
    if !is_allowed_dependency(clean) {
        return Err(format!(
            "Paket '{}' tidak ada dalam allowlist dependensi (izinkan: yt-dlp, ffmpeg)",
            clean
        ));
    }
    if !env.can_mutate() {
        return Err(format!(
            "Mode aman aktif (non-systemd atau non-root). Jalankan manual di server: sudo apt-get update && sudo apt-get install -y {}",
            clean
        ));
    }
    let _ = Command::new("apt-get").arg("update").output();
    let out = Command::new("apt-get")
        .args(["install", "-y", clean])
        .output()
        .map_err(|e| format!("Gagal menjalankan apt-get: {}", e))?;
    if out.status.success() {
        Ok(format!("Dependensi '{}' berhasil dipasang.", clean))
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(format!("Instalasi '{}' gagal: {}", clean, stderr))
    }
}

fn expand_template_with_host(
    raw: &str,
    port: u16,
    data_dir: &str,
    hdd_dir: &str,
    bind_host: &str,
) -> String {
    let host = if bind_host.trim().is_empty() {
        "0.0.0.0"
    } else {
        bind_host.trim()
    };
    raw.replace("{PORT}", &port.to_string())
        .replace("{DATA_DIR}", data_dir)
        .replace("{HDD_DIR}", hdd_dir)
        .replace("{MEDIA_DIR}", hdd_dir)
        .replace("{BIND_HOST}", host)
}

pub fn render_env_file_with_host(
    app: &CatalogAppDef,
    port: u16,
    data_dir: &str,
    hdd_dir: &str,
    bind_host: &str,
) -> String {
    let mut lines = vec![format!("# Environment file untuk {} (dikelola Bumiayu Hall v2)", app.name)];
    for (k, v) in &app.env {
        lines.push(format!(
            "{}={}",
            k,
            expand_template_with_host(v, port, data_dir, hdd_dir, bind_host)
        ));
    }
    lines.join("\n") + "\n"
}

#[allow(dead_code)]
pub fn render_env_file(app: &CatalogAppDef, port: u16, data_dir: &str, hdd_dir: &str) -> String {
    render_env_file_with_host(app, port, data_dir, hdd_dir, "0.0.0.0")
}

pub fn render_systemd_unit_with_host(
    app: &CatalogAppDef,
    bin_path: &str,
    env_path: &str,
    port: u16,
    data_dir: &str,
    hdd_dir: &str,
    bind_host: &str,
) -> String {
    let mut exec = vec![bin_path.to_string()];
    for arg in &app.args {
        exec.push(expand_template_with_host(arg, port, data_dir, hdd_dir, bind_host));
    }
    let exec_start = exec.join(" ");
    format!(
        "[Unit]\nDescription={} (dikelola Bumiayu Hall v2)\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nEnvironmentFile=-{}\nExecStart={}\nWorkingDirectory={}\nRestart=always\nRestartSec=5s\nLimitNOFILE=65536\nStandardOutput=journal\nStandardError=journal\nProtectSystem=full\nNoNewPrivileges=true\n\n[Install]\nWantedBy=multi-user.target\n",
        app.name, env_path, exec_start, data_dir
    )
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn render_systemd_unit(
    app: &CatalogAppDef,
    bin_path: &str,
    env_path: &str,
    port: u16,
    data_dir: &str,
    hdd_dir: &str,
) -> String {
    render_systemd_unit_with_host(app, bin_path, env_path, port, data_dir, hdd_dir, "0.0.0.0")
}

fn find_matching_file_recursive(dir: &Path, pattern: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_matching_file_recursive(&p, pattern) {
                return Some(found);
            }
        } else if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if crate::catalog::wildcard_match(pattern, name) {
                return Some(p);
            }
        }
    }
    None
}

pub fn stage_downloaded_binary(
    downloaded: &Path,
    asset_name: &str,
    archive_binary: Option<&str>,
    dest_bin: &Path,
) -> Result<(), String> {
    let lower = asset_name.to_ascii_lowercase();
    let is_tar_gz = lower.ends_with(".tar.gz") || lower.ends_with(".tgz");
    let is_zip = lower.ends_with(".zip");

    if !is_tar_gz && !is_zip {
        fs::rename(downloaded, dest_bin)
            .or_else(|_| fs::copy(downloaded, dest_bin).map(|_| ()))
            .map_err(|e| format!("Gagal memasang binary baru: {}", e))?;
        let _ = fs::remove_file(downloaded);
        return Ok(());
    }

    let extract_dir = dest_bin.with_extension(format!("extract_{}", now_unix()));
    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Gagal membuat folder ekstraksi: {}", e))?;

    let extract_ok = if is_tar_gz {
        Command::new("tar")
            .args([
                "-xzf",
                &downloaded.to_string_lossy(),
                "-C",
                &extract_dir.to_string_lossy(),
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        let unzip_ok = Command::new("unzip")
            .args([
                "-o",
                &downloaded.to_string_lossy(),
                "-d",
                &extract_dir.to_string_lossy(),
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if unzip_ok {
            true
        } else {
            Command::new("python3")
                .args([
                    "-m",
                    "zipfile",
                    "-e",
                    &downloaded.to_string_lossy(),
                    &extract_dir.to_string_lossy(),
                ])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
    };

    if !extract_ok {
        let _ = fs::remove_dir_all(&extract_dir);
        let _ = fs::remove_file(downloaded);
        return Err(format!("Gagal mengekstrak arsip {}", asset_name));
    }

    let target_pattern = archive_binary
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("*");
    let matched_file = find_matching_file_recursive(&extract_dir, target_pattern);
    let Some(src_bin) = matched_file else {
        let _ = fs::remove_dir_all(&extract_dir);
        let _ = fs::remove_file(downloaded);
        return Err(format!(
            "Binary '{}' tidak ditemukan di dalam arsip {}.",
            target_pattern, asset_name
        ));
    };

    let copy_res = fs::copy(&src_bin, dest_bin)
        .map_err(|e| format!("Gagal menyalin binary hasil ekstraksi: {}", e));
    let _ = fs::remove_dir_all(&extract_dir);
    let _ = fs::remove_file(downloaded);
    copy_res.map(|_| ())
}

fn make_event(
    job_id: &str,
    slug: &str,
    action: &str,
    stage: &str,
    progress_pct: u8,
    level: &str,
    message: impl Into<String>,
    done: bool,
    success: Option<bool>,
) -> JobEvent {
    JobEvent {
        job_id: job_id.to_string(),
        slug: slug.to_string(),
        action: action.to_string(),
        stage: stage.to_string(),
        progress_pct,
        level: level.to_string(),
        message: message.into(),
        done,
        success,
        ts_unix: now_unix(),
    }
}

async fn download_to_file(client: &Client, url: &str, dest: &Path) -> Result<u64, String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Gagal mengunduh {}: {}", url, e))?;
    if !resp.status().is_success() {
        return Err(format!("Unduhan merespons HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Gagal membaca data unduhan: {}", e))?;
    fs::write(dest, &bytes).map_err(|e| format!("Gagal menyimpan file sementara: {}", e))?;
    Ok(bytes.len() as u64)
}

async fn verify_optional_checksum(
    client: &Client,
    checksum_url: Option<&str>,
    asset_name: &str,
    file_path: &Path,
) -> Result<(Option<String>, Option<String>), String> {
    let actual_hash = compute_file_sha256(file_path)?;
    let Some(c_url) = checksum_url else {
        return Ok((
            Some(actual_hash),
            Some("checksums.txt tidak tersedia pada rilis ini; lanjutkan tanpa verifikasi hash.".to_string()),
        ));
    };
    let resp = match client.get(c_url).send().await {
        Ok(r) if r.status().is_success() => r,
        _ => {
            return Ok((
                Some(actual_hash),
                Some("checksums.txt gagal diunduh; lanjutkan tanpa verifikasi hash.".to_string()),
            ));
        }
    };
    let text = resp.text().await.unwrap_or_default();
    let Some(expected) = parse_sha256_for_asset(&text, asset_name) else {
        return Ok((
            Some(actual_hash),
            Some(format!(
                "Entri SHA-256 untuk '{}' tidak ditemukan di checksums.txt; lanjutkan dengan peringatan.",
                asset_name
            )),
        ));
    };
    if actual_hash != expected {
        return Err(format!(
            "Verifikasi SHA-256 gagal untuk '{}' (diharapkan {}, aktual {}).",
            asset_name, expected, actual_hash
        ));
    }
    Ok((Some(actual_hash), None))
}

async fn wait_for_health(port: u16, timeout_secs: u64) -> bool {
    let client = Client::builder()
        .timeout(Duration::from_millis(900))
        .build()
        .unwrap_or_else(|_| Client::new());
    let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
    let url = format!("http://127.0.0.1:{}", port);

    while tokio::time::Instant::now() < deadline {
        if client.get(&url).send().await.is_ok() {
            return true;
        }
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

pub async fn run_install_or_update_job(state: AppState, slug: String, is_update: bool) {
    let action = if is_update { "update" } else { "install" };
    let job_id = format!("{}-{}-{}", action, slug, now_unix());

    let Ok(clean_slug) = validate_slug(&slug) else {
        state
            .emit_job_event(make_event(
                &job_id,
                &slug,
                action,
                "validate",
                100,
                "error",
                "Slug aplikasi tidak valid.",
                true,
                Some(false),
            ))
            .await;
        return;
    };

    let catalog = state.current_catalog().await;
    let Some(app_def) = catalog.into_iter().find(|a| a.slug == clean_slug) else {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "validate",
                100,
                "error",
                format!("Aplikasi '{}' tidak ditemukan di katalog.", clean_slug),
                true,
                Some(false),
            ))
            .await;
        return;
    };

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "validate",
            8,
            "info",
            format!("Memulai {} untuk {}...", action, app_def.name),
            false,
            None,
        ))
        .await;

    if !state.manager_env.can_mutate() {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "safe_mode",
                100,
                "warn",
                "Mode aman aktif (Windows atau Linux non-systemd / non-root). Pemasangan binary tidak dijalankan di lingkungan ini.",
                true,
                Some(false),
            ))
            .await;
        return;
    }

    if !is_arch_compatible(&app_def, &state.manager_env.arch) {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "arch_check",
                100,
                "error",
                format!(
                    "{} belum menyediakan binary untuk arsitektur {}.",
                    app_def.name, state.manager_env.arch
                ),
                true,
                Some(false),
            ))
            .await;
        return;
    }

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "resolve_release",
            18,
            "info",
            format!("Memeriksa rilis terbaru {}...", app_def.repo),
            false,
            None,
        ))
        .await;

    let candidates = asset_candidates_for_arch(&app_def, &state.manager_env.arch);
    let release: ReleaseSnapshot = match fetch_github_latest_release(
        &app_def.repo,
        candidates,
        app_def.checksum_asset.as_deref(),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            state
                .emit_job_event(make_event(
                    &job_id,
                    &clean_slug,
                    action,
                    "resolve_release",
                    100,
                    "error",
                    e,
                    true,
                    Some(false),
                ))
                .await;
            return;
        }
    };

    let (Some(asset_name), Some(download_url)) = (release.asset_name.clone(), release.download_url.clone()) else {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "resolve_release",
                100,
                "error",
                format!(
                    "Asset rilis untuk {} tidak tersedia pada tag {}.",
                    state.manager_env.arch, release.tag_name
                ),
                true,
                Some(false),
            ))
            .await;
        return;
    };

    let existing_state = detect_app_state(&app_def, &state.manager_env);
    let mut reserved = HashSet::new();
    reserved.insert(state.active_port);
    {
        let cfg = state.config.read().await;
        for tile in &cfg.tiles {
            if tile.slug != clean_slug {
                if let Ok(u) = reqwest::Url::parse(&tile.target_url) {
                    if let Some(p) = u.port() {
                        reserved.insert(p);
                    }
                }
            }
        }
    }

    let target_port = if existing_state.installed && existing_state.port.is_some() {
        existing_state.port.unwrap()
    } else {
        pick_smart_port(app_def.default_port, &reserved)
    };

    let app_dir = Path::new(APPS_ROOT).join(&clean_slug);
    let bin_path = app_dir.join(&clean_slug);
    let tmp_path = app_dir.join(format!("{}.tmp", clean_slug));
    let bak_path = app_dir.join(format!("{}.bak", clean_slug));
    let data_dir = format!("{}/{}", DATA_ROOT, clean_slug);
    let hdd_dir = format!("{}/{}", HDD_ROOT, clean_slug);
    let env_path = format!("{}/{}.env", ENV_ROOT, clean_slug);
    let unit_name = canonical_unit_name(&clean_slug);
    let unit_path = Path::new(SYSTEMD_ROOT).join(&unit_name);

    if let Err(e) = fs::create_dir_all(&app_dir) {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "prepare",
                100,
                "error",
                format!("Gagal membuat direktori {}: {}", app_dir.display(), e),
                true,
                Some(false),
            ))
            .await;
        return;
    }

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "download",
            36,
            "info",
            format!("Mengunduh {} ({})...", asset_name, release.tag_name),
            false,
            None,
        ))
        .await;

    let dl_client = Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent(concat!("bumiayu-hall/", env!("CARGO_PKG_VERSION")))
        .build()
        .unwrap_or_else(|_| Client::new());

    if let Err(e) = download_to_file(&dl_client, &download_url, &tmp_path).await {
        let _ = fs::remove_file(&tmp_path);
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "download",
                100,
                "error",
                e,
                true,
                Some(false),
            ))
            .await;
        return;
    }

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "checksum",
            52,
            "info",
            "Memeriksa SHA-256 (opsional bila checksums.txt tersedia)...",
            false,
            None,
        ))
        .await;

    let sha256_hex = match verify_optional_checksum(
        &dl_client,
        release.checksum_url.as_deref(),
        &asset_name,
        &tmp_path,
    )
    .await
    {
        Ok((hash, Some(warn))) => {
            state
                .emit_job_event(make_event(
                    &job_id,
                    &clean_slug,
                    action,
                    "checksum",
                    58,
                    "warn",
                    warn,
                    false,
                    None,
                ))
                .await;
            hash
        }
        Ok((hash, None)) => {
            state
                .emit_job_event(make_event(
                    &job_id,
                    &clean_slug,
                    action,
                    "checksum",
                    58,
                    "info",
                    "Verifikasi SHA-256 cocok.",
                    false,
                    None,
                ))
                .await;
            hash
        }
        Err(err) => {
            let _ = fs::remove_file(&tmp_path);
            state
                .emit_job_event(make_event(
                    &job_id,
                    &clean_slug,
                    action,
                    "checksum",
                    100,
                    "error",
                    err,
                    true,
                    Some(false),
                ))
                .await;
            return;
        }
    };

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "backup",
            66,
            "info",
            "Menyimpan cadangan binary lama dan menghentikan layanan sementara...",
            false,
            None,
        ))
        .await;

    let prev_unit = existing_state.unit_name.clone();
    if let Some(ref old_u) = prev_unit {
        let _ = Command::new("systemctl").args(["stop", old_u]).output();
    }
    if clean_slug == "9router-go"
        && Path::new(SYSTEMD_ROOT)
            .join("bumiayu-9router-go.service")
            .exists()
    {
        let _ = Command::new("systemctl")
            .args(["stop", "bumiayu-9router-go.service"])
            .output();
    }
    let _ = Command::new("systemctl").args(["stop", &unit_name]).output();

    let had_backup = if bin_path.exists() {
        fs::copy(&bin_path, &bak_path).is_ok()
    } else {
        false
    };

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "install",
            74,
            "info",
            format!("Memasang binary ke {} dan menyiapkan direktori data...", bin_path.display()),
            false,
            None,
        ))
        .await;

    if let Err(e) = stage_downloaded_binary(
        &tmp_path,
        &asset_name,
        app_def.archive_binary.as_deref(),
        &bin_path,
    ) {
        let _ = fs::remove_file(&tmp_path);
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "install",
                100,
                "error",
                e,
                true,
                Some(false),
            ))
            .await;
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&bin_path, fs::Permissions::from_mode(0o755));
    }

    let _ = fs::create_dir_all(&data_dir);
    let _ = fs::create_dir_all(ENV_ROOT);
    let active_hdd_dir = if Path::new(HDD_ROOT).exists() {
        let _ = fs::create_dir_all(&hdd_dir);
        hdd_dir.clone()
    } else {
        format!("{}/media", data_dir)
    };
    let _ = fs::create_dir_all(&active_hdd_dir);

    let effective_bind_host = state
        .hall_db
        .get_ai_settings()
        .map(|s| {
            if s.ai_bind_mode == "tailscale" && !s.ai_bind_host.trim().is_empty() {
                s.ai_bind_host
            } else if s.ai_bind_mode == "local" || s.ai_bind_mode == "publish" {
                "127.0.0.1".to_string()
            } else {
                "0.0.0.0".to_string()
            }
        })
        .unwrap_or_else(|_| "0.0.0.0".to_string());

    let env_content = render_env_file_with_host(
        &app_def,
        target_port,
        &data_dir,
        &active_hdd_dir,
        &effective_bind_host,
    );
    let _ = fs::write(&env_path, env_content);

    let unit_content = render_systemd_unit_with_host(
        &app_def,
        &bin_path.to_string_lossy(),
        &env_path,
        target_port,
        &data_dir,
        &active_hdd_dir,
        &effective_bind_host,
    );
    if let Err(e) = fs::write(&unit_path, unit_content) {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "systemd",
                100,
                "error",
                format!("Gagal menulis unit systemd: {}", e),
                true,
                Some(false),
            ))
            .await;
        return;
    }

    if let Some(ref old_u) = prev_unit {
        if old_u != &unit_name {
            let _ = Command::new("systemctl").args(["disable", old_u]).output();
        }
    }

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "systemd",
            82,
            "info",
            format!("Menjalankan {} pada port {}...", unit_name, target_port),
            false,
            None,
        ))
        .await;

    let _ = Command::new("systemctl").arg("daemon-reload").output();
    let _ = Command::new("systemctl")
        .args(["enable", "--now", &unit_name])
        .output();

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "health_check",
            88,
            "info",
            format!("Memeriksa health-check port {} (maks 15 detik)...", target_port),
            false,
            None,
        ))
        .await;

    if !wait_for_health(target_port, 15).await {
        let _ = Command::new("systemctl").args(["stop", &unit_name]).output();
        if had_backup {
            let _ = fs::copy(&bak_path, &bin_path);
            let _ = Command::new("systemctl").args(["start", &unit_name]).output();
        } else if let Some(ref old_u) = prev_unit {
            if old_u != &unit_name {
                let _ = Command::new("systemctl")
                    .args(["enable", "--now", old_u])
                    .output();
            }
        }
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "rollback",
                100,
                "error",
                format!(
                    "Health-check port {} gagal dalam 15 detik. Rollback otomatis telah dijalankan.",
                    target_port
                ),
                true,
                Some(false),
            ))
            .await;
        return;
    }

    let meta = InstalledAppMeta {
        slug: clean_slug.clone(),
        name: app_def.name.clone(),
        version: release.version.clone(),
        port: target_port,
        unit_name: unit_name.clone(),
        binary_path: bin_path.to_string_lossy().to_string(),
        data_dir: data_dir.clone(),
        hdd_dir: Some(active_hdd_dir.clone()),
        sha256: sha256_hex,
        installed_at: now_unix(),
        legacy_detected: false,
    };
    if let Ok(json) = serde_json::to_string_pretty(&meta) {
        let _ = fs::write(app_dir.join("metadata.json"), json);
    }

    if clean_slug == "9router-go" {
        sync_9router_go_binary(&bin_path);
    } else {
        install_cli_wrapper(&clean_slug, &bin_path, &env_path, &data_dir, &active_hdd_dir);
    }

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "register_tile",
            94,
            "info",
            "Mendaftarkan aplikasi ke config.yaml dan menyiapkan ikon...",
            false,
            None,
        ))
        .await;

    let target_url = format!("http://127.0.0.1:{}", target_port);
    let cfg_snapshot = {
        let mut cfg = state.config.write().await;
        if let Some(existing) = cfg.tiles.iter_mut().find(|t| t.slug == clean_slug) {
            existing.target_url = target_url.clone();
            existing.managed_by = Some("hall".to_string());
        } else {
            cfg.tiles.push(TileItem {
                id: format!("{}-hall", clean_slug),
                name: app_def.name.clone(),
                slug: clean_slug.clone(),
                target_url: target_url.clone(),
                public_url: None,
                icon: "app".to_string(),
                icon_url: None,
                color: app_def.color.clone(),
                size: TileSize::Medium,
                category: app_def.category.clone(),
                open_mode: Some(if app_def.embeddable {
                    "office".to_string()
                } else {
                    "new_tab".to_string()
                }),
                managed_by: Some("hall".to_string()),
            });
        }
        let _ = save_config(&state.config_path, &cfg);
        cfg.clone()
    };

    let _ = state
        .icon_store
        .get_or_fetch(&clean_slug, &target_url, cfg_snapshot.mastermind_insecure_tls, true)
        .await;

    if cfg_snapshot.reverse_proxy.enabled && cfg_snapshot.reverse_proxy.auto_reload {
        state
            .emit_job_event(make_event(
                &job_id,
                &clean_slug,
                action,
                "proxy_reload",
                97,
                "info",
                "Menyegarkan konfigurasi Reverse Proxy...",
                false,
                None,
            ))
            .await;
        let p_res = proxy_apply::apply_and_reload_proxy(
            &cfg_snapshot,
            state.active_port,
            state.manager_env.has_systemd,
            state.manager_env.is_root,
        );
        if !p_res.ok {
            state
                .emit_job_event(make_event(
                    &job_id,
                    &clean_slug,
                    action,
                    "proxy_reload",
                    98,
                    "warn",
                    p_res.message,
                    false,
                    None,
                ))
                .await;
        }
    }

    state
        .emit_job_event(make_event(
            &job_id,
            &clean_slug,
            action,
            "complete",
            100,
            "info",
            format!(
                "{} v{} aktif di port {} dan terdaftar di Home.",
                app_def.name, release.version, target_port
            ),
            true,
            Some(true),
        ))
        .await;
}

pub async fn control_app_service(
    state: &AppState,
    slug: &str,
    action: &str,
) -> Result<String, String> {
    let clean_slug = validate_slug(slug)?;
    if !matches!(action, "start" | "stop" | "restart") {
        return Err("Aksi harus 'start', 'stop', atau 'restart'".to_string());
    }
    if !state.manager_env.can_mutate() {
        return Err(
            "Mode aman aktif (non-systemd atau non-root). Kontrol service tidak dijalankan."
                .to_string(),
        );
    }

    let catalog = state.current_catalog().await;
    let app_def = catalog.iter().find(|a| a.slug == clean_slug);
    let unit_name = if let Some(def) = app_def {
        let det = detect_app_state(def, &state.manager_env);
        det.unit_name
    } else {
        let canonical = canonical_unit_name(&clean_slug);
        let hall_unit = format!("bumiayu-{}.service", clean_slug);
        let legacy_unit = format!("{}.service", clean_slug);
        if Path::new(SYSTEMD_ROOT).join(&canonical).exists() {
            Some(canonical)
        } else if Path::new(SYSTEMD_ROOT).join(&hall_unit).exists() {
            Some(hall_unit)
        } else if Path::new(SYSTEMD_ROOT).join(&legacy_unit).exists() {
            Some(legacy_unit)
        } else {
            None
        }
    };

    if let Some(unit) = unit_name {
        let out = Command::new("systemctl")
            .args([action, &unit])
            .output()
            .map_err(|e| format!("Gagal menjalankan systemctl {} {}: {}", action, unit, e))?;
        if out.status.success() {
            return Ok(format!("Perintah {} pada {} berhasil.", action, unit));
        }
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("systemctl {} {} gagal: {}", action, unit, err));
    }

    // Legacy Mastermind fallback if no local systemd unit exists
    let (api_url, token, insecure_tls) = {
        let cfg = state.config.read().await;
        (
            cfg.mastermind_api_url.clone(),
            cfg.mastermind_bridge_token.clone(),
            cfg.mastermind_insecure_tls,
        )
    };
    if !token.trim().is_empty() {
        return crate::discovery::control_mastermind_service(
            &api_url,
            &token,
            insecure_tls,
            &clean_slug,
            action,
        )
        .await;
    }

    Err(format!(
        "Unit systemd untuk '{}' tidak ditemukan.",
        clean_slug
    ))
}

pub async fn uninstall_app(
    state: &AppState,
    slug: &str,
    purge_data: bool,
    confirm_slug: Option<&str>,
) -> Result<(String, bool), (u16, String)> {
    let clean_slug = validate_slug(slug).map_err(|e| (400, e))?;
    if purge_data {
        let confirmed = confirm_slug.map(str::trim).unwrap_or("");
        if confirmed != clean_slug {
            return Err((
                400,
                format!(
                    "Konfirmasi ganda gagal: ketik persis '{}' untuk menghapus data /var/lib/{}.",
                    clean_slug, clean_slug
                ),
            ));
        }
    }

    if !state.manager_env.can_mutate() {
        return Err((
            409,
            "Mode aman aktif (non-systemd atau non-root). Uninstall tidak dijalankan.".to_string(),
        ));
    }

    let catalog = state.current_catalog().await;
    let app_def = catalog.iter().find(|a| a.slug == clean_slug);
    let mut units_to_remove = vec![canonical_unit_name(&clean_slug)];
    let hall_unit = format!("bumiayu-{}.service", clean_slug);
    if !units_to_remove.contains(&hall_unit) {
        units_to_remove.push(hall_unit);
    }
    if let Some(def) = app_def {
        for u in &def.legacy_units {
            if !units_to_remove.contains(u) {
                units_to_remove.push(u.clone());
            }
        }
    }

    for unit in units_to_remove {
        let unit_path = Path::new(SYSTEMD_ROOT).join(&unit);
        if unit_path.exists() {
            let _ = Command::new("systemctl").args(["stop", &unit]).output();
            let _ = Command::new("systemctl").args(["disable", &unit]).output();
            let _ = fs::remove_file(&unit_path);
        }
    }
    let _ = Command::new("systemctl").arg("daemon-reload").output();

    let app_dir = PathBuf::from(APPS_ROOT).join(&clean_slug);
    if app_dir.exists() {
        let _ = fs::remove_dir_all(&app_dir);
    }
    remove_managed_cli_wrapper(&clean_slug);

    let cfg_snapshot = {
        let mut cfg = state.config.write().await;
        cfg.tiles.retain(|t| t.slug != clean_slug);
        let _ = save_config(&state.config_path, &cfg);
        cfg.clone()
    };

    if cfg_snapshot.reverse_proxy.enabled && cfg_snapshot.reverse_proxy.auto_reload {
        let _ = proxy_apply::apply_and_reload_proxy(
            &cfg_snapshot,
            state.active_port,
            state.manager_env.has_systemd,
            state.manager_env.is_root,
        );
    }

    let data_dir = PathBuf::from(DATA_ROOT).join(&clean_slug);
    let env_file = PathBuf::from(ENV_ROOT).join(format!("{}.env", clean_slug));
    let mut purged = false;
    if purge_data {
        if data_dir.exists() {
            let _ = fs::remove_dir_all(&data_dir);
        }
        if env_file.exists() {
            let _ = fs::remove_file(&env_file);
        }
        purged = true;
    }

    let msg = if purged {
        format!(
            "Aplikasi '{}', service, binary, dan data /var/lib/{} telah dihapus. Folder /mnt/hdd1/{} tetap dipertahankan untuk keamanan.",
            clean_slug, clean_slug, clean_slug
        )
    } else {
        format!(
            "Aplikasi '{}' dan service telah dicopot. Data di /var/lib/{} dan /mnt/hdd1/{} tetap disimpan aman.",
            clean_slug, clean_slug, clean_slug
        )
    };
    Ok((msg, purged))
}

pub async fn run_self_update_job(state: AppState) {
    let job_id = format!("self-update-{}", now_unix());
    let slug = "bumiayu-hall";
    let action = "self-update";

    if !state.manager_env.can_mutate() {
        state
            .emit_job_event(make_event(
                &job_id,
                slug,
                action,
                "safe_mode",
                100,
                "warn",
                "Mode aman aktif (non-systemd atau non-root). Pembaruan otomatis Bumiayu Hall hanya berjalan di Linux systemd sebagai root.",
                true,
                Some(false),
            ))
            .await;
        return;
    }

    state
        .emit_job_event(make_event(
            &job_id,
            slug,
            action,
            "resolve_release",
            15,
            "info",
            "Memeriksa rilis terbaru Bumiayu Hall...",
            false,
            None,
        ))
        .await;

    let candidates = hall_asset_candidates(&state.manager_env.arch);
    let release = match fetch_github_latest_release(HALL_REPO, &candidates, Some("checksums.txt")).await {
        Ok(r) => r,
        Err(e) => {
            state
                .emit_job_event(make_event(
                    &job_id,
                    slug,
                    action,
                    "resolve_release",
                    100,
                    "error",
                    e,
                    true,
                    Some(false),
                ))
                .await;
            return;
        }
    };

    if !is_newer_version(&state.version, &release.version) {
        state
            .emit_job_event(make_event(
                &job_id,
                slug,
                action,
                "complete",
                100,
                "info",
                format!(
                    "Bumiayu Hall sudah berada pada versi terbaru ({}).",
                    state.version
                ),
                true,
                Some(true),
            ))
            .await;
        return;
    }

    let (Some(asset_name), Some(download_url)) = (release.asset_name.clone(), release.download_url.clone()) else {
        state
            .emit_job_event(make_event(
                &job_id,
                slug,
                action,
                "resolve_release",
                100,
                "error",
                format!("Binary untuk {} tidak ditemukan pada rilis {}.", state.manager_env.arch, release.tag_name),
                true,
                Some(false),
            ))
            .await;
        return;
    };

    let target_bin = PathBuf::from("/usr/local/bin/bumiayu-hall");
    let tmp_bin = PathBuf::from("/usr/local/bin/bumiayu-hall.tmp");
    let bak_bin = PathBuf::from("/usr/local/bin/bumiayu-hall.bak");

    state
        .emit_job_event(make_event(
            &job_id,
            slug,
            action,
            "download",
            45,
            "info",
            format!("Mengunduh {} ({})...", asset_name, release.tag_name),
            false,
            None,
        ))
        .await;

    let dl_client = Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent("bumiayu-hall/2.0.00")
        .build()
        .unwrap_or_else(|_| Client::new());

    if let Err(e) = download_to_file(&dl_client, &download_url, &tmp_bin).await {
        let _ = fs::remove_file(&tmp_bin);
        state
            .emit_job_event(make_event(
                &job_id,
                slug,
                action,
                "download",
                100,
                "error",
                e,
                true,
                Some(false),
            ))
            .await;
        return;
    }

    if let Err(err) = verify_optional_checksum(
        &dl_client,
        release.checksum_url.as_deref(),
        &asset_name,
        &tmp_bin,
    )
    .await
    {
        let _ = fs::remove_file(&tmp_bin);
        state
            .emit_job_event(make_event(
                &job_id,
                slug,
                action,
                "checksum",
                100,
                "error",
                err,
                true,
                Some(false),
            ))
            .await;
        return;
    }

    if target_bin.exists() {
        let _ = fs::copy(&target_bin, &bak_bin);
    }
    if let Err(e) = fs::rename(&tmp_bin, &target_bin) {
        let _ = fs::remove_file(&tmp_bin);
        state
            .emit_job_event(make_event(
                &job_id,
                slug,
                action,
                "install",
                100,
                "error",
                format!("Gagal mengganti binary bumiayu-hall: {}", e),
                true,
                Some(false),
            ))
            .await;
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&target_bin, fs::Permissions::from_mode(0o755));
    }

    state
        .emit_job_event(make_event(
            &job_id,
            slug,
            action,
            "complete",
            100,
            "info",
            format!(
                "Pembaruan ke v{} selesai. Service bumiayu-hall akan dimuat ulang dalam 2 detik.",
                release.version
            ),
            true,
            Some(true),
        ))
        .await;

    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let _ = Command::new("systemctl")
            .args(["restart", "bumiayu-hall"])
            .output();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::load_embedded_catalog;

    #[test]
    fn test_validate_slug_blocks_traversal_and_symbols() {
        assert_eq!(validate_slug("senandung").unwrap(), "senandung");
        assert_eq!(validate_slug("my-app-2").unwrap(), "my-app-2");
        assert!(validate_slug("../etc/passwd").is_err());
        assert!(validate_slug("bad;rm").is_err());
        assert!(validate_slug("-leading").is_err());
        assert!(validate_slug("").is_err());
    }

    #[test]
    fn test_pick_smart_port_skips_reserved() {
        let mut reserved = HashSet::new();
        reserved.insert(8989);
        reserved.insert(8990);
        let picked = pick_smart_port(8989, &reserved);
        assert!(picked >= 8991);
    }

    #[test]
    fn test_render_systemd_unit_expands_placeholders() {
        let cat = load_embedded_catalog();
        let senandung = cat.apps.iter().find(|a| a.slug == "senandung").unwrap();
        let unit = render_systemd_unit(
            senandung,
            "/opt/bumiayu-apps/senandung/senandung",
            "/etc/bumiayu-apps/senandung.env",
            8991,
            "/var/lib/senandung",
            "/mnt/hdd1/senandung",
        );
        assert!(unit.contains("--port 8991"));
        assert!(unit.contains("--data-dir /var/lib/senandung"));
        assert!(unit.contains("--music-dir /mnt/hdd1/senandung"));
        assert!(unit.contains("EnvironmentFile=-/etc/bumiayu-apps/senandung.env"));
    }

    #[test]
    fn test_dependency_allowlist_and_safe_mode_guard() {
        let safe_env = ManagerEnvironment::safe_mock("linux-amd64");
        assert!(is_allowed_dependency("yt-dlp"));
        assert!(is_allowed_dependency("ffmpeg"));
        assert!(!is_allowed_dependency("curl"));
        assert!(install_optional_dependency("rm -rf /", &safe_env).is_err());
        assert!(install_optional_dependency("yt-dlp", &safe_env)
            .unwrap_err()
            .contains("Mode aman"));
    }

    #[test]
    fn test_parse_port_from_systemd_and_env() {
        assert_eq!(
            parse_port_from_text("ExecStart=/usr/local/bin/bugar --port 8081 --db x"),
            Some(8081)
        );
        assert_eq!(parse_port_from_text("PORT=1105\nDATA_DIR=/var/lib/dm"), Some(1105));
    }

    #[test]
    fn test_stage_downloaded_binary_extracts_tar_gz() {
        let dir = std::env::temp_dir().join(format!("bh_stage_test_{}", now_unix()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).unwrap();
        let src_bin = dir.join("nested").join("demo-bin");
        fs::write(&src_bin, b"hello-binary-content").unwrap();
        let archive = dir.join("demo-linux-arm64.tar.gz");
        let tar_ok = Command::new("tar")
            .args([
                "-czf",
                &archive.to_string_lossy(),
                "-C",
                &dir.to_string_lossy(),
                "nested/demo-bin",
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(tar_ok, "tar command must succeed in test env");
        let dest = dir.join("out-bin");
        stage_downloaded_binary(&archive, "demo-linux-arm64.tar.gz", Some("demo-*"), &dest)
            .unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"hello-binary-content");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_canonical_unit_name_and_cli_wrapper_rendering() {
        assert_eq!(canonical_unit_name("9router-go"), "bumiayu-9router.service");
        assert_eq!(canonical_unit_name("bugar"), "bumiayu-bugar.service");
        assert_eq!(
            canonical_unit_name("dompetmungil"),
            "bumiayu-dompetmungil.service"
        );

        let bugar_wrapper = render_cli_wrapper(
            "bugar",
            "/opt/bumiayu-apps/bugar/bugar",
            "/etc/bumiayu-apps/bugar.env",
            "/var/lib/bugar",
            "/mnt/hdd1/bugar",
        );
        assert!(bugar_wrapper.contains("# bumiayu-hall-cli-wrapper"));
        assert!(bugar_wrapper.contains("/etc/bumiayu-apps/bugar.env"));
        assert!(bugar_wrapper.contains("BUGAR_DB_PATH"));
        assert!(bugar_wrapper.contains("/var/lib/bugar/bugar.db"));
        assert!(bugar_wrapper.contains("BUGAR_HDD_DIR"));
        assert!(bugar_wrapper.contains("/mnt/hdd1/bugar"));
        assert!(bugar_wrapper.contains("exec \"/opt/bumiayu-apps/bugar/bugar\" \"$@\""));

        let dm_wrapper = render_cli_wrapper(
            "dompetmungil",
            "/opt/bumiayu-apps/dompetmungil/dompetmungil",
            "/etc/bumiayu-apps/dompetmungil.env",
            "/var/lib/dompetmungil",
            "/mnt/hdd1/dompetmungil",
        );
        assert!(dm_wrapper.contains("# bumiayu-hall-cli-wrapper"));
        assert!(dm_wrapper.contains("DATA_DIR"));
        assert!(dm_wrapper.contains("/var/lib/dompetmungil"));
        assert!(dm_wrapper.contains("exec \"/opt/bumiayu-apps/dompetmungil/dompetmungil\" \"$@\""));
    }
}
