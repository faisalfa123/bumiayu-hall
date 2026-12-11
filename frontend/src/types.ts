export type TileSize = 'small' | 'medium' | 'wide';

export interface TileItem {
  id: string;
  name: string;
  slug: string;
  target_url: string;
  icon: string;
  color: string;
  size: TileSize;
  category: string;
}

export interface AppConfig {
  title: string;
  accent_color: string;
  mastermind_api_url?: string;
  tiles: TileItem[];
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

export interface SystemStats {
  cpu_percent: number;
  cpu_temp_c?: number | null;
  ram_used_mb: number;
  ram_total_mb: number;
  ram_percent: number;
  uptime_hours: number;
  hostname?: string;
  os_name?: string;
  disks?: DiskInfo[];
  interfaces?: string[];
  top_processes?: ProcessInfo[];
}

export interface DashboardTile extends TileItem {
  status?: 'Live' | 'Down';
}

export interface SystemCapsule {
  cpu_percent: number;
  cpu_temp_c?: number | null;
  ram_percent: number;
  ram_used_mb: number;
  ram_total_mb: number;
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
}

export interface MobilePerformanceResponse {
  disks: DiskInfo[];
  top_processes: ProcessInfo[];
  uptime_hours: number;
  os_name: string;
  hostname: string;
}
