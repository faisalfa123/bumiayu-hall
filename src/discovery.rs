use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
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
struct MastermindAppItem {
    name: String,
    slug: Option<String>,
    port: u16,
    icon: Option<String>,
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

#[derive(Debug, Serialize)]
pub struct DiscoveredApp {
    pub name: String,
    pub slug: String,
    pub port: u16,
    pub target_url: String,
    pub icon: String,
    pub source: String,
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

pub async fn discover_all_apps(
    client: &Client,
    mastermind_api_url: &str,
    active_port: u16,
) -> Vec<DiscoveredApp> {
    let mut apps = Vec::new();

    if let Ok(resp) = client
        .get(mastermind_api_url)
        .timeout(Duration::from_millis(800))
        .send()
        .await
    {
        if let Ok(items) = resp.json::<Vec<MastermindAppItem>>().await {
            for item in items {
                let slug = item
                    .slug
                    .unwrap_or_else(|| item.name.to_lowercase().replace(' ', "-"));
                apps.push(DiscoveredApp {
                    name: item.name,
                    slug,
                    port: item.port,
                    target_url: format!("http://127.0.0.1:{}", item.port),
                    icon: item.icon.unwrap_or_else(|| "brain".to_string()),
                    source: "Mastermind API".to_string(),
                });
            }
        }
    }

    let local = discover_real_local_services(client, active_port).await;
    for l in local {
        if !apps.iter().any(|a| a.port == l.port) {
            apps.push(l);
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
        });
    }
    apps
}
