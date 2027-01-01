use reqwest::Client;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::auth::SecretsConfig;
use crate::config::AppConfig;
use crate::discovery::{DiscoveredApp, SystemInfo, SystemStats};

const CAP_15M: usize = 90;
const CAP_1H: usize = 60;
const CAP_24H: usize = 144;

#[derive(Clone, Debug, Serialize)]
pub struct TelemetrySample {
    pub ts_unix: u64,
    pub cpu_percent: f32,
    pub cpu_temp_c: Option<f32>,
    pub ram_percent: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TelemetryHistory {
    pub samples_15m: VecDeque<TelemetrySample>,
    pub samples_1h: VecDeque<TelemetrySample>,
    pub samples_24h: VecDeque<TelemetrySample>,
    tick_count: u64,
}

impl TelemetryHistory {
    fn push_bounded(queue: &mut VecDeque<TelemetrySample>, cap: usize, sample: TelemetrySample) {
        if queue.len() >= cap {
            queue.pop_front();
        }
        queue.push_back(sample);
    }

    pub fn record(&mut self, sample: TelemetrySample) {
        Self::push_bounded(&mut self.samples_15m, CAP_15M, sample.clone());
        if self.tick_count % 6 == 0 {
            Self::push_bounded(&mut self.samples_1h, CAP_1H, sample.clone());
        }
        if self.tick_count % 60 == 0 {
            Self::push_bounded(&mut self.samples_24h, CAP_24H, sample);
        }
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    pub fn to_json_map(&self) -> serde_json::Value {
        serde_json::json!({
            "15m": self.samples_15m,
            "1j": self.samples_1h,
            "24j": self.samples_24h,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct CachedTelemetry {
    pub stats: Option<SystemStats>,
    pub info: Option<SystemInfo>,
    pub history: TelemetryHistory,
    pub tile_health: HashMap<String, bool>,
    pub mastermind_status: String,
    pub mastermind_last_error: Option<String>,
    pub mastermind_stale: bool,
    pub mastermind_apps: HashMap<String, DiscoveredApp>,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<AppConfig>>,
    pub secrets: Arc<RwLock<SecretsConfig>>,
    pub cache: Arc<RwLock<CachedTelemetry>>,
    pub icon_store: Arc<crate::icons::IconStore>,
    pub manager_env: crate::manager::ManagerEnvironment,
    pub catalog_cache: Arc<RwLock<crate::catalog::CatalogCache>>,
    pub job_tx: tokio::sync::broadcast::Sender<crate::manager::JobEvent>,
    pub recent_jobs: Arc<RwLock<VecDeque<crate::manager::JobEvent>>>,
    pub config_path: String,
    pub secrets_path: String,
    pub active_port: u16,
    pub version: String,
    pub http_client: Client,
    pub hall_db: Arc<crate::db::HallDb>,
    pub rate_limiter: Arc<crate::ai_engine::RateLimiter>,
}

impl AppState {
    pub async fn emit_job_event(&self, event: crate::manager::JobEvent) {
        {
            let mut jobs = self.recent_jobs.write().await;
            if jobs.len() >= 80 {
                jobs.pop_front();
            }
            jobs.push_back(event.clone());
        }
        let _ = self.job_tx.send(event);
    }

    pub async fn current_catalog(&self) -> Vec<crate::catalog::CatalogAppDef> {
        let embedded = crate::catalog::load_embedded_catalog();
        let remote = {
            let cc = self.catalog_cache.read().await;
            cc.remote_manifest.clone()
        };
        let custom = {
            let cfg = self.config.read().await;
            cfg.custom_catalog.clone()
        };
        crate::catalog::merge_catalogs(&embedded, remote.as_ref(), &custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telemetry_history_caps_and_decimation() {
        let mut hist = TelemetryHistory::default();
        // Record 9000 ticks (simulating > 24h at 10s interval)
        for i in 0..9000u64 {
            hist.record(TelemetrySample {
                ts_unix: 1_700_000_000 + i * 10,
                cpu_percent: (i % 100) as f32,
                cpu_temp_c: Some(45.0),
                ram_percent: 50.0,
            });
        }
        assert_eq!(hist.samples_15m.len(), 90);
        assert_eq!(hist.samples_1h.len(), 60);
        assert_eq!(hist.samples_24h.len(), 144);
        assert_eq!(hist.samples_15m.back().unwrap().ts_unix, 1_700_000_000 + 8999 * 10);
    }

    #[test]
    fn test_telemetry_history_decimation_intervals() {
        let mut hist = TelemetryHistory::default();
        for i in 0..121u64 {
            hist.record(TelemetrySample {
                ts_unix: i,
                cpu_percent: 10.0,
                cpu_temp_c: None,
                ram_percent: 20.0,
            });
        }
        // 121 samples -> 15m has 90 (capped), 1h has ceil(121/6)=21, 24h has ceil(121/60)=3 (ticks 0, 60, 120)
        assert_eq!(hist.samples_15m.len(), 90);
        assert_eq!(hist.samples_1h.len(), 21);
        assert_eq!(hist.samples_24h.len(), 3);
        let ts_24h: Vec<u64> = hist.samples_24h.iter().map(|s| s.ts_unix).collect();
        assert_eq!(ts_24h, vec![0, 60, 120]);
    }
}
