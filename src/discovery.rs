use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::process::Command;
use std::time::Duration;
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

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
    pub cpu_cores: usize,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_percent: f32,
    pub load_avg_1: f64,
    pub load_avg_5: f64,
    pub load_avg_15: f64,
    pub uptime_hours: u64,
    pub hostname: String,
    pub os_name: String,
    pub disks: Vec<DiskInfo>,
    pub interfaces: Vec<String>,
    pub top_processes: Vec<ProcessInfo>,
}

fn read_cpu_temp() -> Option<f32> {
    for path in [
        "/sys/class/thermal/thermal_zone0/temp",
        "/sys/class/thermal/thermal_zone1/temp",
    ] {
        if let Some(temp) = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .map(|millideg| {
                if millideg > 1000.0 {
                    millideg / 1000.0
                } else {
                    millideg
                }
            })
        {
            if temp > 0.0 && temp < 150.0 {
                return Some(temp);
            }
        }
    }
    None
}

pub struct SystemMonitor {
    sys: System,
    disks: Disks,
    networks: Networks,
}

impl SystemMonitor {
    pub fn new() -> Self {
        Self {
            sys: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
        }
    }

    pub fn sample(&mut self) -> SystemStats {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        self.disks.refresh_list();
        self.networks.refresh_list();

        let cpu_percent = self.sys.global_cpu_usage();
        let cpu_temp_c = read_cpu_temp();
        let cpu_cores = self.sys.cpus().len().max(1);
        let ram_used_mb = self.sys.used_memory() / (1024 * 1024);
        let ram_total_mb = (self.sys.total_memory() / (1024 * 1024)).max(1);
        let ram_percent = (ram_used_mb as f32 / ram_total_mb as f32) * 100.0;
        let load = System::load_average();
        let uptime_hours = System::uptime() / 3600;
        let hostname = System::host_name().unwrap_or_else(|| "Server".to_string());
        let os_name = System::long_os_version().unwrap_or_else(|| "Linux".to_string());

        let mut seen_mounts = HashSet::new();
        let disks = self
            .disks
            .iter()
            .filter_map(|d| {
                let total = d.total_space();
                if total == 0 {
                    return None;
                }
                let mount = d.mount_point().to_string_lossy().to_string();
                if mount.starts_with("/snap") || !seen_mounts.insert(mount.clone()) {
                    return None;
                }
                let used = total.saturating_sub(d.available_space());
                Some(DiskInfo {
                    mount,
                    used_gb: (used as f64) / 1_073_741_824.0,
                    total_gb: (total as f64) / 1_073_741_824.0,
                })
            })
            .collect();

        let interfaces = self
            .networks
            .iter()
            .map(|(name, _)| name.clone())
            .collect();

        let mut procs: Vec<ProcessInfo> = self
            .sys
            .processes()
            .values()
            .filter_map(|p| {
                let mem_mb = p.memory() / (1024 * 1024);
                if mem_mb == 0 {
                    return None;
                }
                Some(ProcessInfo {
                    name: p.name().to_string_lossy().to_string(),
                    cpu_percent: p.cpu_usage(),
                    memory_mb: mem_mb,
                })
            })
            .collect();
        procs.sort_by(|a, b| b.memory_mb.cmp(&a.memory_mb));
        procs.truncate(5);

        SystemStats {
            cpu_percent,
            cpu_temp_c,
            cpu_cores,
            ram_used_mb,
            ram_total_mb,
            ram_percent,
            load_avg_1: load.one,
            load_avg_5: load.five,
            load_avg_15: load.fifteen,
            uptime_hours,
            hostname,
            os_name,
            disks,
            interfaces,
            top_processes: procs,
        }
    }
}

pub fn gather_system_stats() -> SystemStats {
    SystemMonitor::new().sample()
}

pub async fn probe_tile_health(target_url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(target_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let Some(port) = parsed.port_or_known_default() else {
        return false;
    };
    let addr = format!("{}:{}", host, port);
    matches!(
        tokio::time::timeout(
            Duration::from_millis(350),
            tokio::net::TcpStream::connect(addr),
        )
        .await,
        Ok(Ok(_))
    )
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
    client: &Client,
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
        let local = discover_real_local_services(client, active_port).await;
        for l in local {
            if !apps.iter().any(|a| a.port == l.port) {
                apps.push(l);
            }
        }
    }
    apps
}

fn extract_html_title(body: &str) -> Option<String> {
    let lower = body.to_lowercase();
    let start = lower.find("<title>")? + 7;
    let end = lower[start..].find("</title>")? + start;
    let title = body[start..end].trim();
    if title.is_empty() {
        return None;
    }
    let truncated: String = title.chars().take(32).collect();
    Some(truncated)
}

fn parse_listening_ports(active_port: u16) -> Vec<u16> {
    let Ok(out) = Command::new("ss").args(["-tlnH"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut ports = BTreeSet::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let local_addr = cols[3];
        let Some(port_str) = local_addr.rsplit(':').next() else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        if port == active_port || port == 22 || port == 53 || port >= 32768 {
            continue;
        }
        ports.insert(port);
    }
    ports.into_iter().take(15).collect()
}

pub async fn discover_real_local_services(
    client: &Client,
    active_port: u16,
) -> Vec<DiscoveredApp> {
    let ports = parse_listening_ports(active_port);
    let mut apps = Vec::new();
    for port in ports {
        let target_url = format!("http://127.0.0.1:{}", port);
        let Ok(resp) = client
            .get(&target_url)
            .timeout(Duration::from_millis(400))
            .send()
            .await
        else {
            continue;
        };
        let body = resp.text().await.unwrap_or_default();
        let name = extract_html_title(&body).unwrap_or_else(|| format!("Web App :{}", port));
        apps.push(DiscoveredApp {
            name,
            slug: format!("app-{}", port),
            port,
            target_url,
            icon: "globe".to_string(),
            source: "Server Lokal".to_string(),
            status: "active".to_string(),
            running: true,
            healthy: true,
        });
    }
    apps
}
