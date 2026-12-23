export type TileSize = 'small' | 'medium' | 'wide';

export type ReverseProxyEngine = 'caddy' | 'nginx' | string;
export type ReverseProxyScheme = 'https' | 'http' | string;
export type AppOpenMode = 'office' | 'new_tab' | string;

export interface ReverseProxyConfig {
  enabled: boolean;
  engine: ReverseProxyEngine;
  base_domain: string;
  scheme: ReverseProxyScheme;
  config_path?: string;
  auto_reload?: boolean;
}

export interface OfficeConfig {
  default_open_mode: AppOpenMode;
  max_active_normal: number;
  max_active_lite: number;
}

export interface CatalogAssets {
  linux_arm64: string[];
  linux_amd64: string[];
  windows_amd64: string[];
}

export interface CatalogAppDef {
  slug: string;
  name: string;
  repo: string;
  description: string;
  category: string;
  default_port: number;
  color: string;
  checksum_asset?: string | null;
  assets: CatalogAssets;
  args: string[];
  env: Record<string, string>;
  legacy_units: string[];
  optional_deps: string[];
  embeddable: boolean;
  is_custom?: boolean;
}

export interface TileItem {
  id: string;
  name: string;
  slug: string;
  target_url: string;
  public_url?: string | null;
  icon: string;
  icon_url?: string | null;
  color: string;
  size: TileSize;
  category: string;
  open_mode?: AppOpenMode | null;
  managed_by?: string | null;
}

export interface AppConfig {
  title: string;
  accent_color: string;
  mastermind_api_url?: string;
  mastermind_bridge_token?: string;
  mastermind_insecure_tls?: boolean;
  enable_local_port_scan?: boolean;
  reverse_proxy?: ReverseProxyConfig;
  catalog_sync_url?: string;
  office?: OfficeConfig;
  custom_catalog?: CatalogAppDef[];
  tiles: TileItem[];
}

export interface MastermindConnectionStatus {
  status: 'connected' | 'token_missing' | 'token_invalid' | 'unreachable' | string;
  last_error?: string | null;
  stale?: boolean;
}

export interface ManagerEnvironment {
  os: string;
  arch: string;
  has_systemd: boolean;
  is_root: boolean;
  mode: 'systemd_live' | 'safe_readonly' | string;
}

export interface DependencyStatus {
  name: string;
  installed: boolean;
  version?: string | null;
  can_install: boolean;
}

export interface CatalogAppView {
  slug: string;
  name: string;
  repo: string;
  description: string;
  category: string;
  default_port: number;
  color: string;
  embeddable: boolean;
  is_custom: boolean;
  arch_compatible: boolean;
  installed: boolean;
  running: boolean;
  healthy: boolean;
  legacy_detected: boolean;
  installed_version?: string | null;
  latest_version?: string | null;
  update_available: boolean;
  release_url?: string | null;
  asset_name?: string | null;
  asset_available: boolean;
  checksum_available: boolean;
  port: number;
  unit_name?: string | null;
  data_dir: string;
  data_exists: boolean;
  hdd_dir: string;
  hdd_exists: boolean;
  managed_by?: string | null;
  dependencies: DependencyStatus[];
}

export interface HallUpdateStatus {
  current_version: string;
  latest_version?: string | null;
  update_available: boolean;
  release_url?: string | null;
  asset_name?: string | null;
  download_url?: string | null;
  checksum_url?: string | null;
  last_error?: string | null;
}

export interface JobEvent {
  job_id: string;
  slug: string;
  action: string;
  stage: string;
  progress_pct: number;
  level: 'info' | 'warn' | 'error' | string;
  message: string;
  done: boolean;
  success?: boolean | null;
  ts_unix: number;
}

export interface CatalogResponse {
  environment: ManagerEnvironment;
  catalog_sync_url: string;
  last_synced_unix?: number | null;
  last_sync_error?: string | null;
  updates_count: number;
  hall_update: HallUpdateStatus;
  apps: CatalogAppView[];
  recent_jobs: JobEvent[];
}

export interface ProxyApplyResult {
  ok: boolean;
  engine: string;
  config_path: string;
  applied: boolean;
  reloaded: boolean;
  dry_run: boolean;
  message: string;
  preview: string;
}

export interface OfficeSession {
  slug: string;
  tile: DashboardTile;
  url: string;
  modeLabel: string;
  openedAt: number;
  lastFocusedAt: number;
  mixedContent: boolean;
  hintDismissed: boolean;
}

export interface SystemInfo {
  version: string;
  active_port: number;
  lan_ip: string | null;
  tailscale_ip: string | null;
  tailscale_dns: string | null;
  detected_web_servers: string[];
}

export interface DiscoveredApp {
  name: string;
  slug: string;
  port: number;
  target_url: string;
  icon: string;
  source: string;
  status?: string;
  running?: boolean;
  healthy?: boolean;
}

export interface DiskInfo {
  mount: string;
  used_gb: number;
  total_gb: number;
}

export interface ProcessInfo {
  name: string;
  cpu_percent: number;
  memory_mb: number;
}

export interface TelemetrySample {
  ts_unix: number;
  cpu_percent: number;
  cpu_temp_c?: number | null;
  ram_percent: number;
}

export interface TelemetryHistory {
  '15m': TelemetrySample[];
  '1j': TelemetrySample[];
  '24j': TelemetrySample[];
}

export interface DashboardTile extends TileItem {
  status?: 'Live' | 'Down' | 'Offline' | 'Stopped' | 'Unhealthy' | string;
  running?: boolean;
  healthy?: boolean;
  mastermind_managed?: boolean;
}

export interface SystemCapsule {
  cpu_percent: number;
  cpu_temp_c?: number | null;
  cpu_cores?: number;
  ram_percent: number;
  ram_used_mb: number;
  ram_total_mb: number;
  load_avg_1?: number;
  load_avg_5?: number;
  tailscale_ip: string | null;
  lan_ip: string | null;
  interfaces: string[];
  uptime_hours: number;
  hostname: string;
  active_port: number;
  version: string;
}

export interface MobileDashboardResponse {
  system_capsule: SystemCapsule;
  application_tiles: DashboardTile[];
  mastermind?: MastermindConnectionStatus;
  reverse_proxy?: ReverseProxyConfig;
  office?: OfficeConfig;
  manager_env?: ManagerEnvironment;
}

export interface MobilePerformanceResponse {
  disks: DiskInfo[];
  top_processes: ProcessInfo[];
  uptime_hours: number;
  os_name: string;
  hostname: string;
  cpu_percent?: number;
  cpu_temp_c?: number | null;
  cpu_cores?: number;
  ram_used_mb?: number;
  ram_total_mb?: number;
  ram_percent?: number;
  load_avg_1?: number;
  load_avg_5?: number;
  history?: TelemetryHistory;
}
