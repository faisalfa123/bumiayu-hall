use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::net::TcpStream;
use std::process::Command;
use std::time::Duration;
use sysinfo::{Disks, Networks, System};

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub mount: String,
    pub used_gb: f64,
    pub total_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub name: String,
    pub cpu_percent: f32,
    pub memory_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemStats {
    pub cpu_percent: f32,
    pub cpu_temp_c: Option<f32>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_percent: f32,
    pub uptime_hours: u64,
    pub hostname: String,
    pub os_name: String,
    pub disks: Vec<DiskInfo>,
    pub interfaces: Vec<String>,
    pub top_processes: Vec<ProcessInfo>,
}

fn read_cpu_temp() -> Option<f32> {
    std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp")
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .map(|millideg| millideg / 1000.0)
}

pub fn gather_system_stats() -> SystemStats {
    let mut sys = System::new_all();
    sys.refresh_all();
    let cpu_percent = sys.global_cpu_usage();
    let cpu_temp_c = read_cpu_temp();
    let ram_used_mb = sys.used_memory() / (1024 * 1024);
    let ram_total_mb = (sys.total_memory() / (1024 * 1024)).max(1);
    let ram_percent = (ram_used_mb as f32 / ram_total_mb as f32) * 100.0;
    let uptime_hours = System::uptime() / 3600;
    let hostname = System::host_name().unwrap_or_else(|| "Server".to_string());
    let os_name = System::long_os_version().unwrap_or_else(|| "Linux".to_string());

    let disks = Disks::new_with_refreshed_list()
        .iter()
        .map(|d| DiskInfo {
            mount: d.mount_point().to_string_lossy().to_string(),
            used_gb: ((d.total_space() - d.available_space()) as f64) / 1_073_741_824.0,
            total_gb: (d.total_space() as f64) / 1_073_741_824.0,
        })
        .collect();

    let interfaces = Networks::new_with_refreshed_list()
        .iter()
        .map(|(name, _)| name.clone())
        .collect();

    let mut procs: Vec<ProcessInfo> = sys
        .processes()
        .values()
        .map(|p| ProcessInfo {
            name: p.name().to_string_lossy().to_string(),
            cpu_percent: p.cpu_usage(),
            memory_mb: p.memory() / (1024 * 1024),
        })
        .collect();
    procs.sort_by(|a, b| b.memory_mb.cmp(&a.memory_mb));
    procs.truncate(3);

    SystemStats {
        cpu_percent,
        cpu_temp_c,
        ram_used_mb,
        ram_total_mb,
        ram_percent,
        uptime_hours,
        hostname,
        os_name,
        disks,
        interfaces,
        top_processes: procs,
    }
}

#[derive(Debug, Deserialize)]
struct MastermindManifestResponse {
    version: Option<String>,
    apps: Vec<MastermindAppItem>,
}

#[derive(Debug, Deserialize)]
struct MastermindAppItem {
    name: String,
    slug: Option<String>,
    port: u16,
    icon: Option<String>,
    status: Option<String>,
    running: Option<bool>,
    healthy: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub version: String,
    pub active_port: u16,
    pub lan_ip: Option<String>,
    pub tailscale_ip: Option<String>,
    pub tailscale_dns: Option<String>,
    pub detected_web_servers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredApp {
    pub name: String,
    pub slug: String,
    pub port: u16,
    pub target_url: String,
    pub icon: String,
    pub source: String,
    pub status: String,
    pub running: bool,
    pub healthy: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MastermindSyncResult {
    pub apps: Vec<DiscoveredApp>,
    pub connection_status: String,
    pub last_error: Option<String>,
    pub mastermind_version: Option<String>,
}

pub fn gather_system_info(active_port: u16, version: &str) -> SystemInfo {
    let lan_ip = local_ip_address::local_ip().ok().map(|ip| ip.to_string());
    let (tailscale_ip, tailscale_dns) = detect_tailscale();
    let detected_web_servers = detect_web_servers();

    SystemInfo {
        version: version.to_string(),
        active_port,
        lan_ip,
        tailscale_ip,
        tailscale_dns,
        detected_web_servers,
    }
}

fn detect_tailscale() -> (Option<String>, Option<String>) {
    let ip = Command::new("tailscale")
        .args(["ip", "-4"])
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                String::from_utf8(o.stdout)
                    .ok()
                    .map(|s| s.lines().next().unwrap_or("").trim().to_string())
                    .filter(|s| !s.is_empty())
            } else {
                None
            }
        });

    let dns = Command::new("tailscale")
        .args(["status", "--json"])
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                serde_json::from_slice::<serde_json::Value>(&o.stdout)
                    .ok()
                    .and_then(|v| {
                        v.get("Self")
                            .and_then(|s| s.get("DNSName"))
                            .and_then(|d| d.as_str())
                            .map(|s| s.trim_end_matches('.').to_string())
                    })
            } else {
                None
            }
        });

    (ip, dns)
}

fn detect_web_servers() -> Vec<String> {
    let candidates = ["apache2", "httpd", "nginx", "caddy"];
    let mut found = Vec::new();
    for bin in candidates {
        let ok = Command::new(bin)
            .arg("-v")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            found.push(bin.to_string());
        }
    }
    found
}

pub fn normalize_mastermind_base_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        "https://127.0.0.1:8443".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn derive_target_host(base_url: &str) -> String {
    if let Ok(parsed) = reqwest::Url::parse(&normalize_mastermind_base_url(base_url)) {
        if let Some(host) = parsed.host_str() {
            if host == "localhost" || host == "127.0.0.1" {
                return "127.0.0.1".to_string();
            }
            return host.to_string();
        }
    }
    "127.0.0.1".to_string()
}

pub fn build_mastermind_client(base_url: &str, insecure_tls: bool, timeout_secs: u64) -> Client {
    let host = derive_target_host(base_url);
    let is_local = host == "127.0.0.1" || host == "localhost";
    Client::builder()
        .danger_accept_invalid_certs(is_local || insecure_tls)
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub async fn fetch_mastermind_manifest(
    base_url: &str,
    token: &str,
    insecure_tls: bool,
) -> MastermindSyncResult {
    let token = token.trim();
    if token.is_empty() {
        return MastermindSyncResult {
            apps: Vec::new(),
            connection_status: "token_missing".to_string(),
            last_error: Some("Bridge token belum diatur".to_string()),
            mastermind_version: None,
        };
    }

    let base = normalize_mastermind_base_url(base_url);
    let url = format!("{}/api/v1/integration/manifest", base);
    let target_host = derive_target_host(&base);
    let client = build_mastermind_client(&base, insecure_tls, 3);

    match client
        .get(&url)
        .header("X-Bumiayu-Bridge-Token", token)
        .send()
        .await
    {
        Ok(resp) => {
            let status_code = resp.status();
            if status_code == reqwest::StatusCode::UNAUTHORIZED
                || status_code == reqwest::StatusCode::FORBIDDEN
            {
                return MastermindSyncResult {
                    apps: Vec::new(),
                    connection_status: "token_invalid".to_string(),
                    last_error: Some("Bridge token ditolak oleh Mastermind (401/403)".to_string()),
                    mastermind_version: None,
                };
            }
            if !status_code.is_success() {
                return MastermindSyncResult {
                    apps: Vec::new(),
                    connection_status: "unreachable".to_string(),
                    last_error: Some(format!("Mastermind HTTP {}", status_code.as_u16())),
                    mastermind_version: None,
                };
            }

            match resp.json::<MastermindManifestResponse>().await {
                Ok(manifest) => {
                    let apps = manifest
                        .apps
                        .into_iter()
                        .map(|item| {
                            let slug = item
                                .slug
                                .unwrap_or_else(|| item.name.to_lowercase().replace(' ', "-"));
                            let running = item.running.unwrap_or(false);
                            let healthy = item.healthy.unwrap_or(false);
                            let status = item.status.unwrap_or_else(|| {
                                if running { "active".to_string() } else { "inactive".to_string() }
                            });
                            DiscoveredApp {
                                name: item.name,
                                slug,
                                port: item.port,
                                target_url: format!("http://{}:{}", target_host, item.port),
                                icon: item.icon.unwrap_or_else(|| "globe".to_string()),
                                source: "Mastermind v2".to_string(),
                                status,
                                running,
                                healthy,
                            }
                        })
                        .collect();

                    MastermindSyncResult {
                        apps,
                        connection_status: "connected".to_string(),
                        last_error: None,
                        mastermind_version: manifest.version,
                    }
                }
                Err(e) => MastermindSyncResult {
                    apps: Vec::new(),
                    connection_status: "unreachable".to_string(),
                    last_error: Some(format!("Gagal parsing manifest Mastermind: {}", e)),
                    mastermind_version: None,
                },
            }
        }
        Err(e) => MastermindSyncResult {
            apps: Vec::new(),
            connection_status: "unreachable".to_string(),
            last_error: Some(format!("Mastermind tidak terjangkau: {}", e)),
            mastermind_version: None,
        },
    }
}

pub async fn control_mastermind_service(
    base_url: &str,
    token: &str,
    insecure_tls: bool,
    slug: &str,
    action: &str,
) -> Result<String, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("Bridge token belum diatur".to_string());
    }
    if !matches!(action, "start" | "stop" | "restart") {
        return Err("Aksi tidak valid (hanya start, stop, restart)".to_string());
    }

    let base = normalize_mastermind_base_url(base_url);
    let url = format!("{}/api/v1/integration/control", base);
    let client = build_mastermind_client(&base, insecure_tls, 10);

    let resp = client
        .post(&url)
        .header("X-Bumiayu-Bridge-Token", token)
        .json(&serde_json::json!({ "slug": slug, "action": action }))
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi Mastermind: {}", e))?;

    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Mastermind error ({}): {}", status.as_u16(), body_text));
    }
    Ok(body_text)
}

pub async fn discover_all_apps(
    _client: &Client,
    mastermind_api_url: &str,
    mastermind_bridge_token: &str,
    mastermind_insecure_tls: bool,
    enable_local_port_scan: bool,
    active_port: u16,
) -> Vec<DiscoveredApp> {
    let sync = fetch_mastermind_manifest(
        mastermind_api_url,
        mastermind_bridge_token,
        mastermind_insecure_tls,
    )
    .await;
    let mut apps = sync.apps;

    if enable_local_port_scan {
        let local = discover_local_apps(active_port);
        for l in local {
            if !apps.iter().any(|a| a.port == l.port) {
                apps.push(l);
            }
        }
    }
    apps
}

pub fn discover_local_apps(active_port: u16) -> Vec<DiscoveredApp> {
    let known_ports: Vec<(u16, &str, &str, &str)> = vec![
        (3000, "Mastermind / Grafana", "mastermind", "brain"),
        (3001, "AdGuard Home", "adguard", "shield"),
        (5000, "Mastermind API / Flask", "mastermind-api", "cpu"),
        (8000, "Mastermind / Portainer Agent", "mastermind-8000", "terminal"),
        (8080, "Mastermind / Web Service", "app-8080", "globe"),
        (8096, "Jellyfin", "jellyfin", "film"),
        (8123, "Home Assistant", "homeassistant", "home"),
        (9000, "Portainer", "portainer", "box"),
        (9090, "Cockpit / Prometheus", "cockpit", "activity"),
    ];

    let mut apps = Vec::new();
    for (port, name, slug, icon) in known_ports {
        if port == active_port {
            continue;
        }
        let addr = format!("127.0.0.1:{}", port);
        if let Ok(sock) = addr.parse() {
            if TcpStream::connect_timeout(&sock, Duration::from_millis(80)).is_ok() {
                apps.push(DiscoveredApp {
                    name: name.to_string(),
                    slug: slug.to_string(),
                    port,
                    target_url: format!("http://127.0.0.1:{}", port),
                    icon: icon.to_string(),
                    source: "Local Port Scan".to_string(),
                    status: "active".to_string(),
                    running: true,
                    healthy: true,
                });
            }
        }
    }
    apps
}
