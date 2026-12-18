export type TileSize = 'small' | 'medium' | 'wide';

export type ReverseProxyEngine = 'caddy' | 'nginx' | string;
export type ReverseProxyScheme = 'https' | 'http' | string;

export interface ReverseProxyConfig {
  enabled: boolean;
  engine: ReverseProxyEngine;
  base_domain: string;
  scheme: ReverseProxyScheme;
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
}

export interface AppConfig {
  title: string;
  accent_color: string;
  mastermind_api_url?: string;
  mastermind_bridge_token?: string;
  mastermind_insecure_tls?: boolean;
  enable_local_port_scan?: boolean;
  reverse_proxy?: ReverseProxyConfig;
  tiles: TileItem[];
}

export interface MastermindConnectionStatus {
  status: 'connected' | 'token_missing' | 'token_invalid' | 'unreachable' | string;
  last_error?: string | null;
  stale?: boolean;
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
