use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReverseProxyConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_proxy_engine")]
    pub engine: String,
    #[serde(default)]
    pub base_domain: String,
    #[serde(default = "default_proxy_scheme")]
    pub scheme: String,
}

fn default_proxy_engine() -> String {
    "caddy".to_string()
}

fn default_proxy_scheme() -> String {
    "https".to_string()
}

impl Default for ReverseProxyConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            engine: default_proxy_engine(),
            base_domain: String::new(),
            scheme: default_proxy_scheme(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub title: String,
    pub accent_color: String,
    #[serde(default = "default_mastermind_api")]
    pub mastermind_api_url: String,
    #[serde(default)]
    pub mastermind_bridge_token: String,
    #[serde(default)]
    pub mastermind_insecure_tls: bool,
    #[serde(default)]
    pub enable_local_port_scan: bool,
    #[serde(default)]
    pub reverse_proxy: ReverseProxyConfig,
    pub tiles: Vec<TileItem>,
}

fn default_mastermind_api() -> String {
    "https://127.0.0.1:8443".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileItem {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub target_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    pub color: String,
    pub size: TileSize,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TileSize {
    Small,
    Medium,
    Wide,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: "Bumiayu Hall".to_string(),
            accent_color: "#076453".to_string(),
            mastermind_api_url: default_mastermind_api(),
            mastermind_bridge_token: String::new(),
            mastermind_insecure_tls: false,
            enable_local_port_scan: false,
            reverse_proxy: ReverseProxyConfig::default(),
            tiles: vec![],
        }
    }
}

pub fn load_or_create_config(path: &str) -> AppConfig {
    if Path::new(path).exists() {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(mut cfg) = serde_yaml::from_str::<AppConfig>(&content) {
                if cfg.mastermind_api_url.trim() == "http://127.0.0.1:3000/api/apps" {
                    cfg.mastermind_api_url = default_mastermind_api();
                    let _ = save_config(path, &cfg);
                }
                return cfg;
            }
        }
    }
    let default_cfg = AppConfig::default();
    if let Ok(yaml) = serde_yaml::to_string(&default_cfg) {
        let _ = fs::write(path, yaml);
    }
    default_cfg
}

pub fn save_config(path: &str, cfg: &AppConfig) -> Result<(), String> {
    let yaml = serde_yaml::to_string(cfg).map_err(|e| e.to_string())?;
    fs::write(path, yaml).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_roundtrip() {
        let cfg = AppConfig::default();
        let yaml = serde_yaml::to_string(&cfg).expect("serialize");
        let parsed: AppConfig = serde_yaml::from_str(&yaml).expect("deserialize");
        assert_eq!(parsed.title, "Bumiayu Hall");
        assert_eq!(parsed.mastermind_api_url, "https://127.0.0.1:8443");
        assert!(!parsed.reverse_proxy.enabled);
        assert_eq!(parsed.reverse_proxy.engine, "caddy");
        assert_eq!(parsed.reverse_proxy.scheme, "https");
        assert_eq!(parsed.reverse_proxy.base_domain, "");
        assert!(parsed.tiles.is_empty());
    }

    #[test]
    fn test_legacy_config_backward_compatibility() {
        let legacy_yaml = r##"
title: Bumiayu Hall
accent_color: "#0078D7"
tiles:
  - id: senandung-auto
    name: Senandung
    slug: senandung
    target_url: http://127.0.0.1:4533
    icon: globe
    color: "#0078D7"
    size: medium
    category: Server Home
"##;
        let parsed: AppConfig = serde_yaml::from_str(legacy_yaml).expect("parse legacy yaml");
        assert_eq!(parsed.tiles.len(), 1);
        assert_eq!(parsed.tiles[0].public_url, None);
        assert!(!parsed.reverse_proxy.enabled);
        assert_eq!(parsed.reverse_proxy.engine, "caddy");
        assert_eq!(parsed.reverse_proxy.scheme, "https");
    }
}
