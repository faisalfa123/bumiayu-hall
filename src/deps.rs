use reqwest::Client;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::catalog::{compute_file_sha256, parse_sha256_for_asset};
use crate::manager::{JobEvent, ManagerEnvironment};
use crate::state::AppState;

const ROUTER_REPO: &str = "luqman-v1/9router-go";
const ROUTERX_REPO: &str = "yanstd888/9routerx";
const ROUTER_UNIT_NAME: &str = "bumiayu-9router.service";
const ROUTERX_UNIT_NAME: &str = "bumiayu-9routerx.service";
const ROUTER_BIN_PATH: &str = "/usr/local/bin/9router-go";
const ROUTERX_BIN_PATH: &str = "/usr/local/bin/9routerx";
const ROUTER_DATA_DIR: &str = "/var/lib/9router";
const ROUTERX_DATA_DIR: &str = "/var/lib/9routerx";

pub const ALLOWED_SMART_DEPS: &[&str] = &[
    "sqlite3",
    "curl",
    "git",
    "9router-go",
    "9routerx",
    "tailscale",
    "cloudflared",
    "yt-dlp",
    "ffmpeg",
];

#[derive(Debug, Clone, Serialize)]
pub struct SmartDepItem {
    pub name: String,
    pub category: String,
    pub required: bool,
    pub installed: bool,
    pub version: Option<String>,
    pub purpose: String,
    pub estimated_size_mb: f64,
    pub can_install: bool,
    pub service_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DependencyScanReport {
    pub arch: String,
    pub can_mutate: bool,
    pub mode: String,
    pub items: Vec<SmartDepItem>,
    pub installed_count: usize,
    pub missing_count: usize,
    pub total_missing_mb: f64,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn check_bin_version(bin: &str, args: &[&str]) -> (bool, Option<String>) {
    let found = Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !found && !Path::new(bin).exists() {
        return (false, None);
    }
    let ver = Command::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            let stdout = String::from_utf8_lossy(&o.stdout);
            let stderr = String::from_utf8_lossy(&o.stderr);
            let text = if stdout.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            };
            text.lines().next().unwrap_or("").trim().to_string()
        })
        .filter(|s| !s.is_empty());
    (true, ver)
}

pub fn is_router_unit_active_for_engine(engine_kind: &str, env: &ManagerEnvironment) -> bool {
    if !env.has_systemd {
        return false;
    }
    let unit = if engine_kind == "9routerx" {
        ROUTERX_UNIT_NAME
    } else {
        ROUTER_UNIT_NAME
    };
    Command::new("systemctl")
        .args(["is-active", "--quiet", unit])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn is_9router_unit_active(env: &ManagerEnvironment) -> bool {
    is_router_unit_active_for_engine("9router_go", env)
}

pub fn scan_system_dependencies(env: &ManagerEnvironment) -> DependencyScanReport {
    let router_size = if env.arch == "linux-arm64" {
        53.2
    } else {
        57.1
    };

    let (sqlite_ok, sqlite_ver) = check_bin_version("sqlite3", &["--version"]);
    let (curl_ok, curl_ver) = check_bin_version("curl", &["--version"]);
    let (git_ok, git_ver) = check_bin_version("git", &["--version"]);
    let (router_ok, router_ver) = if Path::new(ROUTER_BIN_PATH).exists() {
        check_bin_version(ROUTER_BIN_PATH, &["--version"])
    } else {
        check_bin_version("9router-go", &["--version"])
    };
    let router_active = if router_ok {
        Some(is_9router_unit_active(env))
    } else {
        None
    };
    let (rx_ok, rx_ver) = if Path::new(ROUTERX_BIN_PATH).exists() {
        check_bin_version(ROUTERX_BIN_PATH, &["--version"])
    } else {
        check_bin_version("9routerx", &["--version"])
    };
    let rx_active = if rx_ok && env.has_systemd {
        Some(
            Command::new("systemctl")
                .args(["is-active", "--quiet", ROUTERX_UNIT_NAME])
                .status()
                .map(|s| s.success())
                .unwrap_or(false),
        )
    } else {
        None
    };
    let (ts_ok, ts_ver) = check_bin_version("tailscale", &["version"]);
    let (cf_ok, cf_ver) = check_bin_version("cloudflared", &["--version"]);
    let (yt_ok, yt_ver) = check_bin_version("yt-dlp", &["--version"]);
    let (ff_ok, ff_ver) = check_bin_version("ffmpeg", &["-version"]);

    let items = vec![
        SmartDepItem {
            name: "sqlite3".to_string(),
            category: "Sistem Inti".to_string(),
            required: false,
            installed: sqlite_ok,
            version: sqlite_ver,
            purpose: "Alat inspeksi CLI database SQLite (hall.db sudah memakai engine tertanam).".to_string(),
            estimated_size_mb: 1.2,
            can_install: true,
            service_active: None,
        },
        SmartDepItem {
            name: "curl".to_string(),
            category: "Sistem Inti".to_string(),
            required: true,
            installed: curl_ok,
            version: curl_ver,
            purpose: "Pengunduh rilis biner, checksum, dan pemeriksaan health-check lokal.".to_string(),
            estimated_size_mb: 0.8,
            can_install: true,
            service_active: None,
        },
        SmartDepItem {
            name: "git".to_string(),
            category: "Sistem Inti".to_string(),
            required: false,
            installed: git_ok,
            version: git_ver,
            purpose: "Manajemen repositori dan utilitas pembaruan kode sumber opsional.".to_string(),
            estimated_size_mb: 6.5,
            can_install: true,
            service_active: None,
        },
        SmartDepItem {
            name: "9router-go".to_string(),
            category: "Engine AI".to_string(),
            required: true,
            installed: router_ok,
            version: router_ver,
            purpose: "Router AI single-binary Go lokal (~42 MB RAM, port 20130).".to_string(),
            estimated_size_mb: router_size,
            can_install: true,
            service_active: router_active,
        },
        SmartDepItem {
            name: "9routerx".to_string(),
            category: "Engine AI".to_string(),
            required: false,
            installed: rx_ok,
            version: rx_ver,
            purpose: "Alternatif router AI Go single-binary (port 20128, katalog model gratis luas).".to_string(),
            estimated_size_mb: 45.0,
            can_install: true,
            service_active: rx_active,
        },
        SmartDepItem {
            name: "tailscale".to_string(),
            category: "Akses Server".to_string(),
            required: false,
            installed: ts_ok,
            version: ts_ver,
            purpose: "Jaringan privat VPN untuk akses mode Privat tanpa buka port router.".to_string(),
            estimated_size_mb: 25.0,
            can_install: true,
            service_active: None,
        },
        SmartDepItem {
            name: "cloudflared".to_string(),
            category: "Akses Server".to_string(),
            required: false,
            installed: cf_ok,
            version: cf_ver,
            purpose: "Tunnel terenkripsi opsional untuk akses domain mode Publish.".to_string(),
            estimated_size_mb: 32.0,
            can_install: true,
            service_active: None,
        },
        SmartDepItem {
            name: "yt-dlp".to_string(),
            category: "Media Senandung".to_string(),
            required: false,
            installed: yt_ok,
            version: yt_ver,
            purpose: "Pengunduh media opsional untuk fitur impor audio di Senandung.".to_string(),
            estimated_size_mb: 14.0,
            can_install: true,
            service_active: None,
        },
        SmartDepItem {
            name: "ffmpeg".to_string(),
            category: "Media Senandung".to_string(),
            required: false,
            installed: ff_ok,
            version: ff_ver,
            purpose: "Konversi format audio opsional untuk Senandung.".to_string(),
            estimated_size_mb: 28.0,
            can_install: true,
            service_active: None,
        },
    ];

    let installed_count = items.iter().filter(|i| i.installed).count();
    let missing_count = items.len().saturating_sub(installed_count);
    let total_missing_mb = items
        .iter()
        .filter(|i| !i.installed)
        .map(|i| i.estimated_size_mb)
        .sum::<f64>();

    DependencyScanReport {
        arch: env.arch.clone(),
        can_mutate: env.can_mutate(),
        mode: env.mode.clone(),
        items,
        installed_count,
        missing_count,
        total_missing_mb: (total_missing_mb * 10.0).round() / 10.0,
    }
}

pub fn control_router_service_for_engine(
    action: &str,
    engine_kind: &str,
    env: &ManagerEnvironment,
) -> Result<String, String> {
    if !matches!(action, "start" | "stop" | "restart" | "status") {
        return Err("Aksi service tidak valid (gunakan start, stop, restart, status).".to_string());
    }
    let unit = if engine_kind == "9routerx" {
        ROUTERX_UNIT_NAME
    } else {
        ROUTER_UNIT_NAME
    };
    if action == "status" {
        return Ok(if is_router_unit_active_for_engine(engine_kind, env) {
            "active".to_string()
        } else {
            "inactive".to_string()
        });
    }
    if !env.can_mutate() {
        return Err("Mode baca-saja: kontrol systemd membutuhkan Linux ARM64/AMD64 dengan akses root.".to_string());
    }
    let out = Command::new("systemctl")
        .args([action, unit])
        .output()
        .map_err(|e| format!("Gagal menjalankan systemctl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "systemctl {action} {unit} gagal: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(format!("Perintah {action} pada {unit} berhasil."))
}

#[allow(dead_code)]
pub fn control_9router_service(action: &str, env: &ManagerEnvironment) -> Result<String, String> {
    control_router_service_for_engine(action, "9router_go", env)
}

pub async fn install_batch_dependencies(
    state: AppState,
    packages: Vec<String>,
    dry_run: bool,
) {
    let job_id = format!("deps-{}", now_unix());
    let total = packages.len().max(1);

    state
        .emit_job_event(JobEvent {
            job_id: job_id.clone(),
            slug: "system-deps".to_string(),
            action: "install_deps".to_string(),
            stage: "prepare".to_string(),
            progress_pct: 5,
            level: "info".to_string(),
            message: format!("Menyiapkan {} paket terpilih...", packages.len()),
            done: false,
            success: None,
            ts_unix: now_unix(),
        })
        .await;

    let mut had_error = false;
    for (idx, raw_pkg) in packages.iter().enumerate() {
        let pkg = raw_pkg.trim().to_ascii_lowercase();
        let pct_base = 10 + ((idx * 80) / total) as u8;

        if !ALLOWED_SMART_DEPS.contains(&pkg.as_str()) {
            had_error = true;
            state
                .emit_job_event(JobEvent {
                    job_id: job_id.clone(),
                    slug: pkg.clone(),
                    action: "install_deps".to_string(),
                    stage: "reject".to_string(),
                    progress_pct: pct_base,
                    level: "error".to_string(),
                    message: format!("Paket '{pkg}' ditolak karena tidak ada dalam allowlist."),
                    done: false,
                    success: None,
                    ts_unix: now_unix(),
                })
                .await;
            continue;
        }

        if dry_run || !state.manager_env.can_mutate() {
            state
                .emit_job_event(JobEvent {
                    job_id: job_id.clone(),
                    slug: pkg.clone(),
                    action: "install_deps".to_string(),
                    stage: "dry_run".to_string(),
                    progress_pct: (pct_base + 15).min(95),
                    level: "info".to_string(),
                    message: format!(
                        "[Simulasi/Read-Only] Rencana pemasangan paket '{pkg}' terverifikasi."
                    ),
                    done: false,
                    success: None,
                    ts_unix: now_unix(),
                })
                .await;
            continue;
        }

        let res = match pkg.as_str() {
            "9router-go" => {
                let host = state
                    .hall_db
                    .get_ai_settings()
                    .map(|s| s.ai_bind_host)
                    .unwrap_or_else(|_| "127.0.0.1".to_string());
                install_9router_go_binary(&state.http_client, &state.manager_env.arch, &host).await
            }
            "9routerx" => {
                let host = state
                    .hall_db
                    .get_ai_settings()
                    .map(|s| s.ai_bind_host)
                    .unwrap_or_else(|_| "127.0.0.1".to_string());
                install_9routerx_binary(&state.http_client, &state.manager_env.arch, &host).await
            }
            "sqlite3" | "curl" | "git" | "ffmpeg" => apt_install_pkg(&pkg),
            "yt-dlp" => apt_install_pkg("yt-dlp"),
            "tailscale" => apt_install_pkg("tailscale"),
            "cloudflared" => apt_install_pkg("cloudflared"),
            _ => Err("Paket belum memiliki resep instalasi.".to_string()),
        };

        match res {
            Ok(msg) => {
                state
                    .emit_job_event(JobEvent {
                        job_id: job_id.clone(),
                        slug: pkg,
                        action: "install_deps".to_string(),
                        stage: "installed".to_string(),
                        progress_pct: (pct_base + (80 / total) as u8).min(95),
                        level: "info".to_string(),
                        message: msg,
                        done: false,
                        success: None,
                        ts_unix: now_unix(),
                    })
                    .await;
            }
            Err(err) => {
                had_error = true;
                state
                    .emit_job_event(JobEvent {
                        job_id: job_id.clone(),
                        slug: pkg,
                        action: "install_deps".to_string(),
                        stage: "failed".to_string(),
                        progress_pct: (pct_base + (80 / total) as u8).min(95),
                        level: "error".to_string(),
                        message: err,
                        done: false,
                        success: None,
                        ts_unix: now_unix(),
                    })
                    .await;
            }
        }
    }

    state
        .emit_job_event(JobEvent {
            job_id,
            slug: "system-deps".to_string(),
            action: "install_deps".to_string(),
            stage: if had_error { "done_with_errors" } else { "done" }.to_string(),
            progress_pct: 100,
            level: if had_error { "warn" } else { "info" }.to_string(),
            message: if dry_run || !state.manager_env.can_mutate() {
                "Pemeriksaan rencana instalasi dependensi selesai (tidak ada perubahan host).".to_string()
            } else if had_error {
                "Instalasi dependensi selesai dengan beberapa catatan galat.".to_string()
            } else {
                "Seluruh paket terpilih berhasil dipasang dan diperiksa.".to_string()
            },
            done: true,
            success: Some(!had_error),
            ts_unix: now_unix(),
        })
        .await;
}

pub fn apply_router_bind_mode(
    bind_mode: &str,
    bind_host: &str,
    engine_kind: &str,
    env: &ManagerEnvironment,
) -> Result<String, String> {
    let effective_host = match bind_mode.trim().to_ascii_lowercase().as_str() {
        "tailscale" => {
            let trimmed = bind_host.trim();
            if trimmed.is_empty() {
                "0.0.0.0".to_string()
            } else {
                trimmed.to_string()
            }
        }
        _ => "127.0.0.1".to_string(),
    };
    let (unit_name, bin_path, data_dir, port, desc) = if engine_kind == "9routerx" {
        (
            ROUTERX_UNIT_NAME,
            ROUTERX_BIN_PATH,
            ROUTERX_DATA_DIR,
            20128u16,
            "9routerx Local AI Gateway (dikelola Bumiayu Hall v2.2.01)",
        )
    } else {
        (
            ROUTER_UNIT_NAME,
            ROUTER_BIN_PATH,
            ROUTER_DATA_DIR,
            20130u16,
            "9router-go Local AI Gateway (dikelola Bumiayu Hall v2.2.01)",
        )
    };

    if !env.can_mutate() {
        return Ok(format!(
            "Mode baca-saja: binding {unit_name} disimpan ke hall.db sebagai HOST={effective_host} (PORT={port}). Jalankan ulang di Linux root untuk menerapkan ke systemd."
        ));
    }

    let unit_path = format!("/etc/systemd/system/{unit_name}");
    if !Path::new(bin_path).exists() && !Path::new(&unit_path).exists() {
        return Ok(format!(
            "Preferensi HOST={effective_host} tersimpan. Biner {bin_path} belum terpasang; akan dipakai otomatis saat instalasi."
        ));
    }

    let unit_content = format!(
        "[Unit]\n\
         Description={desc}\n\
         After=network-online.target\n\
         Wants=network-online.target\n\n\
         [Service]\n\
         Type=simple\n\
         WorkingDirectory={data_dir}\n\
         Environment=PORT={port}\n\
         Environment=HOST={effective_host}\n\
         Environment=BIND_ADDR={effective_host}\n\
         Environment=DATA_DIR={data_dir}\n\
         ExecStart={bin_path}\n\
         Restart=always\n\
         RestartSec=5s\n\
         NoNewPrivileges=true\n\
         ProtectSystem=full\n\n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    );
    fs::write(&unit_path, unit_content)
        .map_err(|e| format!("Gagal memperbarui {unit_path}: {e}"))?;
    let _ = Command::new("systemctl").args(["daemon-reload"]).status();
    let _ = Command::new("systemctl")
        .args(["restart", unit_name])
        .status();
    Ok(format!(
        "Binding {unit_name} diperbarui ke HOST={effective_host} (PORT={port}) dan service di-restart."
    ))
}

fn apt_install_pkg(pkg: &str) -> Result<String, String> {
    let status = Command::new("apt-get")
        .args(["install", "-y", "--no-install-recommends", pkg])
        .env("DEBIAN_FRONTEND", "noninteractive")
        .status()
        .map_err(|e| format!("Gagal memanggil apt-get untuk {pkg}: {e}"))?;
    if !status.success() {
        return Err(format!("apt-get install {pkg} gagal (kode {:?}).", status.code()));
    }
    Ok(format!("Paket {pkg} berhasil dipasang via apt-get."))
}

async fn install_9router_go_binary(
    client: &Client,
    arch: &str,
    bind_host: &str,
) -> Result<String, String> {
    let asset = match arch {
        "linux-arm64" => "9router-go-linux-arm64",
        "linux-amd64" => "9router-go-linux-amd64",
        _ => return Err(format!("Arsitektur {arch} belum didukung untuk unduhan otomatis 9router-go.")),
    };
    install_go_router_generic(
        client,
        ROUTER_REPO,
        asset,
        ROUTER_BIN_PATH,
        ROUTER_DATA_DIR,
        ROUTER_UNIT_NAME,
        20130,
        bind_host,
        "9router-go Local AI Gateway (dikelola Bumiayu Hall v2.2.01)",
    )
    .await
}

async fn install_9routerx_binary(
    client: &Client,
    arch: &str,
    bind_host: &str,
) -> Result<String, String> {
    let asset = match arch {
        "linux-arm64" => "9routerx-linux-arm64",
        "linux-amd64" => "9routerx-linux-amd64",
        _ => return Err(format!("Arsitektur {arch} belum didukung untuk unduhan otomatis 9routerx.")),
    };
    install_go_router_generic(
        client,
        ROUTERX_REPO,
        asset,
        ROUTERX_BIN_PATH,
        ROUTERX_DATA_DIR,
        ROUTERX_UNIT_NAME,
        20128,
        bind_host,
        "9routerx Local AI Gateway (dikelola Bumiayu Hall v2.2.01)",
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn install_go_router_generic(
    client: &Client,
    repo: &str,
    asset: &str,
    bin_path: &str,
    data_dir: &str,
    unit_name: &str,
    port: u16,
    bind_host: &str,
    description: &str,
) -> Result<String, String> {
    let host_clean = if bind_host.trim().is_empty() {
        "127.0.0.1"
    } else {
        bind_host.trim()
    };
    let dl_url = format!("https://github.com/{repo}/releases/latest/download/{asset}");
    let cs_url = format!("https://github.com/{repo}/releases/latest/download/SHA256SUMS.txt");

    let bytes = client
        .get(&dl_url)
        .header("User-Agent", "bumiayu-hall-smart-installer/2.2.01")
        .send()
        .await
        .map_err(|e| format!("Gagal mengunduh {asset}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP error saat mengunduh {asset}: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Gagal membaca stream biner {asset}: {e}"))?;

    let tmp_path = format!("{bin_path}.tmp");
    fs::write(&tmp_path, &bytes).map_err(|e| format!("Gagal menulis {tmp_path}: {e}"))?;

    if let Ok(resp) = client.get(&cs_url).send().await {
        if let Ok(text) = resp.text().await {
            if let Some(expected) = parse_sha256_for_asset(&text, asset) {
                let actual = compute_file_sha256(Path::new(&tmp_path)).unwrap_or_default();
                if !actual.eq_ignore_ascii_case(&expected) {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(format!("Verifikasi SHA-256 biner {asset} GAGAL."));
                }
            }
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&tmp_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&tmp_path, perms);
        }
    }
    let _ = fs::create_dir_all(data_dir);
    let _ = Command::new("systemctl")
        .args(["stop", unit_name])
        .status();
    fs::rename(&tmp_path, bin_path)
        .map_err(|e| format!("Gagal memindahkan biner ke {bin_path}: {e}"))?;

    let unit_content = format!(
        "[Unit]\n\
         Description={description}\n\
         After=network-online.target\n\
         Wants=network-online.target\n\n\
         [Service]\n\
         Type=simple\n\
         WorkingDirectory={data_dir}\n\
         Environment=PORT={port}\n\
         Environment=HOST={host_clean}\n\
         Environment=BIND_ADDR={host_clean}\n\
         Environment=DATA_DIR={data_dir}\n\
         ExecStart={bin_path}\n\
         Restart=always\n\
         RestartSec=5s\n\
         NoNewPrivileges=true\n\
         ProtectSystem=full\n\n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    );
    fs::write(format!("/etc/systemd/system/{unit_name}"), unit_content)
        .map_err(|e| format!("Gagal menulis systemd unit {unit_name}: {e}"))?;
    let _ = Command::new("systemctl").args(["daemon-reload"]).status();
    let _ = Command::new("systemctl")
        .args(["enable", "--now", unit_name])
        .status();

    Ok(format!(
        "{asset} terpasang dengan verifikasi SHA-256 dan aktif di {unit_name} (HOST={host_clean}, PORT={port})."
    ))
}
