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
  reloadNonce?: number;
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
  server_access_mode?: string;
  chat_ai_enabled?: boolean;
  ai_bind_mode?: string;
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

// ============================================================
// v2.2.00 Chat AI, Bridge, Zero-ID, RAG, Access & Smart Deps
// ============================================================

export interface AppLaunchCard {
  slug: string;
  name: string;
  category: string;
  color: string;
  icon_url: string;
  target_url: string;
  status: string;
  running: boolean;
  needs_start: boolean;
}

export interface PendingDraft {
  id: string;
  target_app: 'bugar' | 'dompetmungil' | string;
  target_label: string;
  draft_type: string;
  title: string;
  summary: string;
  payload: Record<string, unknown>;
  status: 'PENDING' | 'CONFIRMED' | 'CANCELLED' | string;
  error_message: string;
  profile_id?: string;
  account_label?: string;
}

export interface RedFlagAlert {
  severity: string;
  matched_terms: string[];
  title: string;
  guidance: string;
}

export interface MedicalCitation {
  title: string;
  domain: string;
  url?: string | null;
  snippet: string;
  source_type: string;
}

export interface ChatApiResponse {
  status_label: string;
  reply: string;
  app_card?: AppLaunchCard | null;
  drafts?: PendingDraft[];
  red_flag?: RedFlagAlert | null;
  citations?: MedicalCitation[];
  disclaimer?: string | null;
  redactions_count?: number;
  ai_called?: boolean;
  tokens_used?: number;
  quota_exhausted?: boolean;
  rate_limited?: boolean;
  confirmed_now?: boolean;
  needs_profile_unlock?: boolean;
  profile_id?: string;
  needs_app_login?: boolean;
  login_app?: 'bugar' | 'dompetmungil' | string;
  pending_draft_ids?: string[];
  message?: string;
}

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  app_card?: AppLaunchCard | null;
  drafts?: PendingDraft[];
  red_flag?: RedFlagAlert | null;
  citations?: MedicalCitation[];
  disclaimer?: string | null;
  redactions_count?: number;
  ai_called?: boolean;
  error?: boolean;
  ts: number;
}

export interface AiSettingsView {
  router_base_url: string;
  router_api_key_set: boolean;
  hybrid_direct_fallback: boolean;
  auto_switch_threshold_pct: number;
  per_user_rpm_limit: number;
  zero_id_enabled: boolean;
  medical_web_search_enabled: boolean;
  server_access_mode: 'private' | 'publish' | string;
  publish_domain: string;
  chat_ai_enabled: boolean;
  ai_engine_kind: 'none' | '9router_go' | '9routerx' | 'ollama' | 'manual_openai' | string;
  ai_bind_mode: 'local' | 'tailscale' | 'publish' | string;
  ai_bind_host: string;
  updated_at: number;
}

export interface AiModelView {
  id: string;
  priority: number;
  display_name: string;
  provider_name: string;
  route_mode: '9router_go' | 'direct_openai' | string;
  base_url: string;
  model_id: string;
  api_key_set: boolean;
  tier: string;
  daily_token_cap: number;
  monthly_token_cap: number;
  enabled: boolean;
  cooldown_until: number;
  cooldown_active: boolean;
  last_error: string;
  daily_used_tokens: number;
  monthly_used_tokens: number;
  daily_pct: number;
  monthly_pct: number;
  guard_status: string;
}

export interface TokenUsagePerModel {
  model_id: string;
  provider_name: string;
  daily_prompt: number;
  daily_completion: number;
  daily_total: number;
  daily_requests: number;
  monthly_prompt: number;
  monthly_completion: number;
  monthly_total: number;
  monthly_requests: number;
  blocked_events_today: number;
}

export interface TokenUsageSummary {
  usage_date: string;
  usage_month: string;
  today_prompt_tokens: number;
  today_completion_tokens: number;
  today_total_tokens: number;
  today_requests: number;
  month_prompt_tokens: number;
  month_completion_tokens: number;
  month_total_tokens: number;
  month_requests: number;
  blocked_events_today: number;
  per_model: TokenUsagePerModel[];
}

export interface BridgeAppConfig {
  slug: string;
  display_name: string;
  app_type: string;
  local_url: string;
  enabled: boolean;
  aliases: string;
}

export interface BridgeAccountOption {
  id: string;
  name: string;
  account_type?: string;
  balance?: number | null;
}

export interface BridgeCategoryOption {
  id: string;
  name: string;
  category_type: string;
}

export interface BridgeProbeResultView {
  ok: boolean;
  app: string;
  status_code: number;
  api_version: string;
  scopes: string[];
  account_label: string;
  accounts: BridgeAccountOption[];
  categories: BridgeCategoryOption[];
  message: string;
}

export interface BridgeProfileAdminView {
  id: string;
  display_name: string;
  has_pin: boolean;
  bugar_token_set: boolean;
  bugar_account_label: string;
  bugar_scopes: string[];
  dm_token_set: boolean;
  dm_account_label: string;
  dm_default_account_id: string;
  dm_default_account_name: string;
  dm_scopes: string[];
  is_default: boolean;
  updated_at: number;
}

export interface BridgeProfilePublicView {
  id: string;
  display_name: string;
  has_pin: boolean;
  bugar_connected: boolean;
  bugar_account_label: string;
  dm_connected: boolean;
  dm_account_label: string;
  dm_default_account_name: string;
  is_default: boolean;
}

export interface BridgeMasterStatusView {
  app_slug: 'bugar' | 'dompetmungil' | string;
  token_set: boolean;
  last_verified_at: number;
  last_error: string;
  users_count: number;
  updated_at: number;
}

export interface BridgeDeviceSessionView {
  id: string;
  device_label: string;
  bugar_account_id: string;
  bugar_username: string;
  bugar_display_name: string;
  dm_account_id: string;
  dm_username: string;
  dm_display_name: string;
  dm_role: string;
  dm_default_wallet_id: string;
  dm_default_wallet_name: string;
  created_at: number;
  last_used_at: number;
  expires_at: number;
}

export interface BridgeDirectoryUser {
  id: string;
  username: string;
  display_name: string;
  role?: string;
  is_app_admin?: boolean;
}

export interface DeviceStatusResponse {
  ok: boolean;
  master_active: boolean;
  master_configured: {
    bugar: boolean;
    dompetmungil: boolean;
  };
  session: BridgeDeviceSessionView | null;
  peer_devices: BridgeDeviceSessionView[];
  peer_count: number;
  dm_accounts: BridgeAccountOption[];
  dm_categories: BridgeCategoryOption[];
}

export interface AiAdminOverview {
  settings: AiSettingsView;
  models: AiModelView[];
  usage_summary: TokenUsageSummary | null;
  bridge_apps: BridgeAppConfig[];
  bridge_profiles?: BridgeProfileAdminView[];
  bridge_master?: BridgeMasterStatusView[];
  bridge_devices?: BridgeDeviceSessionView[];
  router_health: {
    endpoint: string;
    service_active: boolean;
    reachable: boolean;
    auth_ok?: boolean;
    status_code?: number;
    models_count?: number;
    models_found?: string[];
    combo_models?: string[];
    message?: string;
  };
}

export interface MedicalKbItem {
  id: number;
  title: string;
  keywords: string;
  content: string;
  source_domain: string;
  is_red_flag: boolean;
  updated_at: number;
}

export interface MedicalWhitelistItem {
  domain: string;
  label: string;
  enabled: boolean;
}

export interface ServerAccessStatus {
  server_access_mode: 'private' | 'publish' | string;
  publish_domain: string;
  reverse_proxy: ReverseProxyConfig;
  tailscale_ip?: string | null;
  tailscale_dns?: string | null;
  detected_tools: {
    tailscale: boolean;
    cloudflared: boolean;
    caddy: boolean;
    nginx: boolean;
  };
}

export interface SmartDepItem {
  name: string;
  category: string;
  required: boolean;
  installed: boolean;
  version?: string | null;
  purpose: string;
  estimated_size_mb: number;
  can_install: boolean;
  service_active?: boolean | null;
}

export interface DependencyScanReport {
  arch: string;
  can_mutate: boolean;
  mode: string;
  items: SmartDepItem[];
  installed_count: number;
  missing_count: number;
  total_missing_mb: number;
}
