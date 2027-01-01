import { useEffect, useMemo, useState } from 'react';
import {
  Activity,
  BookOpen,
  Check,
  ChevronDown,
  ChevronUp,
  Compass,
  Copy,
  KeyRound,
  Lock,
  Minus,
  Plus,
  RefreshCw,
  Save,
  ShieldCheck,
  Unlock,
} from 'lucide-react';
import {
  AppConfig,
  JobEvent,
  MastermindConnectionStatus,
  ReverseProxyConfig,
  SystemCapsule,
  SystemInfo,
  TileItem,
} from '../types';
import { buildSslipDomain, generateCaddyfile, generateNginxConfig } from '../utils/proxyConfigGen';
import { normalizeTargetUrl, resolveAppUrl } from '../utils/urlResolver';
import { AdminAiSettings } from './AdminAiSettings';
import { AppLogo } from './AppLogo';

interface SettingsTabProps {
  config: AppConfig;
  capsule?: SystemCapsule;
  systemInfo: SystemInfo | null;
  mastermindStatus?: MastermindConnectionStatus | null;
  aiBindMode?: string;
  adminToken: string | null;
  jobLogs?: JobEvent[];
  isAdmin: boolean;
  userName: string;
  avatarUrl: string;
  isDark: boolean;
  liteMode: boolean;
  autoRefresh: boolean;
  iconCacheBust?: number;
  onToggleTheme: () => void;
  onToggleLiteMode: () => void;
  onToggleAutoRefresh: () => void;
  onChangeUserName: (name: string) => void;
  onChangeAvatarUrl: (url: string) => void;
  onSaveConfig: (cfg: AppConfig, tokenOverride?: string | null) => Promise<boolean>;
  onSyncServerApps: () => Promise<void>;
  onIconsRefreshed: () => void;
  onReloadAll: () => Promise<void>;
  onReplayGuide: () => void;
  onAdminLogin: (password: string) => Promise<string | null>;
  onLockAdmin: () => void;
}

function ToggleSwitch({
  id,
  checked,
  label,
  description,
  onToggle,
}: {
  id: string;
  checked: boolean;
  label: string;
  description: string;
  onToggle: () => void;
}) {
  return (
    <div className="flex items-center justify-between gap-md px-card-padding py-md">
      <div className="min-w-0">
        <label
          htmlFor={id}
          className="block font-card text-card-title text-light-on-surface dark:text-dark-on-surface cursor-pointer"
        >
          {label}
        </label>
        <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant mt-xs">
          {description}
        </p>
      </div>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={onToggle}
        className="ios-tap shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] -mr-1.5 rounded-pill focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary"
      >
        <span
          aria-hidden="true"
          className={`relative inline-flex h-6 w-11 items-center rounded-pill border transition-colors duration-filter-switch ease-filter-switch ${
            checked
              ? 'bg-light-primary dark:bg-dark-primary border-light-primary dark:border-dark-primary'
              : 'bg-light-surface-container-high dark:bg-dark-surface-container-high border-light-outline-variant dark:border-dark-outline-variant'
          }`}
        >
          <span
            className={`inline-block h-4 w-4 rounded-full transition-transform duration-300 [transition-timing-function:cubic-bezier(0.32,0.72,0,1)] ${
              checked
                ? 'translate-x-6 bg-light-on-primary dark:bg-dark-on-primary'
                : 'translate-x-1 bg-light-on-surface-variant dark:bg-dark-on-surface-variant'
            }`}
          />
        </span>
      </button>
    </div>
  );
}

export function SettingsTab({
  config,
  capsule,
  systemInfo,
  mastermindStatus,
  aiBindMode,
  adminToken,
  jobLogs = [],
  isAdmin,
  userName,
  avatarUrl,
  isDark,
  liteMode,
  autoRefresh,
  iconCacheBust,
  onToggleTheme,
  onToggleLiteMode,
  onToggleAutoRefresh,
  onChangeUserName,
  onChangeAvatarUrl,
  onSaveConfig,
  onSyncServerApps,
  onIconsRefreshed,
  onReloadAll,
  onReplayGuide,
  onAdminLogin,
  onLockAdmin,
}: SettingsTabProps) {
  const [statusMsg, setStatusMsg] = useState('');
  const [pingResult, setPingResult] = useState<string>('Siap diuji');
  const [pinging, setPinging] = useState(false);

  // App management
  const [appName, setAppName] = useState('');
  const [appTarget, setAppTarget] = useState('');
  const [appPublicUrl, setAppPublicUrl] = useState('');
  const [appCategory, setAppCategory] = useState('Server Lokal');
  const [syncing, setSyncing] = useState(false);
  const [refreshingIcons, setRefreshingIcons] = useState(false);

  // Reverse Proxy & Generator
  const initialRp: ReverseProxyConfig = config.reverse_proxy ?? {
    enabled: false,
    engine: 'caddy',
    base_domain: '',
    scheme: 'https',
  };
  const [rpEnabled, setRpEnabled] = useState(initialRp.enabled);
  const [rpEngine, setRpEngine] = useState<'caddy' | 'nginx'>(
    initialRp.engine === 'nginx' ? 'nginx' : 'caddy'
  );
  const [rpScheme, setRpScheme] = useState<'https' | 'http'>(
    initialRp.scheme === 'http' ? 'http' : 'https'
  );
  const [rpDomain, setRpDomain] = useState(initialRp.base_domain || '');
  const [copiedProxy, setCopiedProxy] = useState(false);
  const [applyingProxy, setApplyingProxy] = useState(false);
  const [proxyApplyResult, setProxyApplyResult] = useState<string>('');

  // System actions
  const [cacheDone, setCacheDone] = useState(false);
  const [reloading, setReloading] = useState(false);

  // Admin auth
  const [adminPassword, setAdminPassword] = useState('');
  const [loginError, setLoginError] = useState('');

  // Mastermind v2 Bridge Settings (Admin)
  const [mmUrl, setMmUrl] = useState(config.mastermind_api_url || 'https://127.0.0.1:8443');
  const [mmToken, setMmToken] = useState(config.mastermind_bridge_token || '');
  const [mmInsecure, setMmInsecure] = useState(Boolean(config.mastermind_insecure_tls));
  const [mmLocalScan, setMmLocalScan] = useState(Boolean(config.enable_local_port_scan));
  const [testingMm, setTestingMm] = useState(false);

  // YAML Editor (Admin)
  const [showYaml, setShowYaml] = useState(false);
  const [yamlText, setYamlText] = useState('');
  const [yamlError, setYamlError] = useState('');

  // Password Change & 3-Question Reset (Admin)
  const [pwdRole, setPwdRole] = useState<'admin' | 'root'>('admin');
  const [curPwd, setCurPwd] = useState('');
  const [newPwd, setNewPwd] = useState('');

  const [showResetBox, setShowResetBox] = useState(false);
  const [recoveryConfigured, setRecoveryConfigured] = useState(false);
  const [recoveryQuestions, setRecoveryQuestions] = useState<string[]>([
    'Di mana rumah tinggal ibu Anda?',
    'Apa hobi favorit Anda?',
    'Apa makanan kesukaan Anda?',
  ]);
  const [recoveryAnswers, setRecoveryAnswers] = useState<[string, string, string]>(['', '', '']);
  const [resetNewPwd, setResetNewPwd] = useState('');
  const [resetMsg, setResetMsg] = useState('');

  const [setupQuestions, setSetupQuestions] = useState<[string, string, string]>([
    'Di mana rumah tinggal ibu Anda?',
    'Apa hobi favorit Anda?',
    'Apa makanan kesukaan Anda?',
  ]);
  const [setupAnswers, setSetupAnswers] = useState<[string, string, string]>(['', '', '']);

  useEffect(() => {
    const nextRp = config.reverse_proxy;
    if (nextRp) {
      setRpEnabled(Boolean(nextRp.enabled));
      setRpEngine(nextRp.engine === 'nginx' ? 'nginx' : 'caddy');
      setRpScheme(nextRp.scheme === 'http' ? 'http' : 'https');
      setRpDomain(nextRp.base_domain || '');
    }
    setMmUrl(config.mastermind_api_url || 'https://127.0.0.1:8443');
    setMmToken(config.mastermind_bridge_token || '');
    setMmInsecure(Boolean(config.mastermind_insecure_tls));
    setMmLocalScan(Boolean(config.enable_local_port_scan));
  }, [config]);

  useEffect(() => {
    fetch('/api/auth/recovery-questions')
      .then((r) => r.json())
      .then((data) => {
        setRecoveryConfigured(Boolean(data.configured));
        if (Array.isArray(data.questions) && data.questions.length === 3) {
          setRecoveryQuestions(data.questions);
          setSetupQuestions([data.questions[0], data.questions[1], data.questions[2]]);
        }
      })
      .catch(() => {});
  }, [isAdmin]);

  useEffect(() => {
    if (isAdmin && showYaml && adminToken) {
      setYamlError('');
      fetch('/api/config/yaml', {
        headers: { 'X-Admin-Token': adminToken },
      })
        .then(async (r) => {
          if (!r.ok) throw new Error(await r.text());
          return r.text();
        })
        .then(setYamlText)
        .catch((e) => setYamlError(String(e)));
    }
  }, [isAdmin, showYaml, adminToken, config]);

  const flash = (msg: string) => {
    setStatusMsg(msg);
    setTimeout(() => setStatusMsg(''), 3500);
  };

  const hostname = capsule?.hostname || 'Server';
  const tailscaleIp = capsule?.tailscale_ip || systemInfo?.tailscale_ip;
  const lanIp = capsule?.lan_ip || systemInfo?.lan_ip;
  const ipDisplay = tailscaleIp || lanIp || window.location.hostname;
  const activePort = capsule?.active_port ?? systemInfo?.active_port ?? 1001;
  const version = capsule?.version || systemInfo?.version || '2.2.01';

  const generatedProxyConfig = useMemo(() => {
    const input = {
      baseDomain: rpDomain,
      scheme: rpScheme,
      hallPort: activePort,
      tiles: config.tiles,
      aiRouterPort: aiBindMode === 'publish' ? 20130 : null,
    };
    return rpEngine === 'nginx' ? generateNginxConfig(input) : generateCaddyfile(input);
  }, [rpDomain, rpScheme, rpEngine, activePort, config.tiles, aiBindMode]);

  const categoryCounts = useMemo(() => {
    const map = new Map<string, number>();
    for (const t of config.tiles) {
      const cat = t.category?.trim() || 'Lainnya';
      map.set(cat, (map.get(cat) || 0) + 1);
    }
    return Array.from(map.entries());
  }, [config.tiles]);

  const handlePingTest = async () => {
    setPinging(true);
    const start = performance.now();
    try {
      const res = await fetch('/api/health', { cache: 'no-store' });
      const elapsed = Math.max(1, Math.round(performance.now() - start));
      if (res.ok) {
        setPingResult(`${elapsed} ms`);
      } else {
        setPingResult(`HTTP ${res.status}`);
      }
    } catch {
      setPingResult('Gagal terhubung');
    } finally {
      setPinging(false);
    }
  };

  const handleAddApp = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedName = appName.trim();
    const normalizedTarget = normalizeTargetUrl(appTarget);
    if (!trimmedName || !normalizedTarget) {
      flash('Isi nama aplikasi dan alamat IP:Port.');
      return;
    }

    const baseSlug =
      trimmedName
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '') || `app-${Date.now()}`;
    const slugExists = config.tiles.some((t) => t.slug === baseSlug);
    const slug = slugExists ? `${baseSlug}-${Date.now().toString().slice(-4)}` : baseSlug;

    const newTile: TileItem = {
      id: `${slug}-${Date.now()}`,
      name: trimmedName,
      slug,
      target_url: normalizedTarget,
      public_url: appPublicUrl.trim() ? normalizeTargetUrl(appPublicUrl) : null,
      icon: 'globe',
      color: '#076453',
      size: 'medium',
      category: appCategory.trim() || 'Server Lokal',
    };

    const ok = await onSaveConfig({ ...config, tiles: [...config.tiles, newTile] });
    if (ok) {
      setAppName('');
      setAppTarget('');
      setAppPublicUrl('');
      flash(`"${newTile.name}" ditambahkan.`);
    } else {
      flash('Gagal menyimpan aplikasi.');
    }
  };

  const handleRemoveTile = async (id: string) => {
    const ok = await onSaveConfig({
      ...config,
      tiles: config.tiles.filter((t) => t.id !== id),
    });
    if (ok) {
      flash('Aplikasi dihapus.');
    }
  };

  const handleSync = async () => {
    setSyncing(true);
    try {
      await onSyncServerApps();
      flash('Daftar aplikasi disinkronkan dengan server.');
    } finally {
      setSyncing(false);
    }
  };

  const handleRefreshIcons = async () => {
    setRefreshingIcons(true);
    try {
      const res = await fetch('/api/apps/icons/refresh', { method: 'POST' });
      if (res.ok) {
        const data = await res.json();
        flash(`Ikon aplikasi dimuat ulang (${data.refreshed}/${data.total}).`);
        onIconsRefreshed();
      } else {
        flash(`Gagal memuat ulang ikon (${res.status}).`);
      }
    } catch (e) {
      flash(`Gagal memuat ulang ikon: ${String(e)}`);
    } finally {
      setRefreshingIcons(false);
    }
  };

  const handleSaveReverseProxy = async () => {
    const nextRp: ReverseProxyConfig = {
      enabled: rpEnabled,
      engine: rpEngine,
      base_domain: rpDomain.trim().replace(/^\.+|\.+$/g, ''),
      scheme: rpScheme,
    };
    const ok = await onSaveConfig({ ...config, reverse_proxy: nextRp });
    flash(
      ok
        ? nextRp.enabled && nextRp.base_domain
          ? `Mode Subdomain (${nextRp.base_domain}) disimpan.`
          : 'Pengaturan Reverse Proxy disimpan (mode Direct Port aktif).'
        : 'Gagal menyimpan pengaturan proxy.'
    );
  };

  const handleCopyProxyConfig = async () => {
    try {
      await navigator.clipboard.writeText(generatedProxyConfig);
      setCopiedProxy(true);
      setTimeout(() => setCopiedProxy(false), 1800);
    } catch {
      flash('Salin manual dari kotak konfigurasi di atas.');
    }
  };

  const handleApplyProxy = async () => {
    if (!adminToken) {
      flash('Buka kunci Admin terlebih dahulu untuk menerapkan konfigurasi proxy.');
      return;
    }
    setApplyingProxy(true);
    setProxyApplyResult('');
    try {
      const res = await fetch('/api/v2/proxy/apply', {
        method: 'POST',
        headers: { 'X-Admin-Token': adminToken },
      });
      const data = await res.json().catch(() => ({}));
      setProxyApplyResult(data.message || (res.ok ? 'Selesai.' : `Gagal HTTP ${res.status}`));
    } catch {
      setProxyApplyResult('Gagal menghubungi endpoint /api/v2/proxy/apply.');
    } finally {
      setApplyingProxy(false);
    }
  };

  const officeDefaultMode = config.office?.default_open_mode === 'new_tab' ? 'new_tab' : 'office';
  const handleToggleOfficeMode = async () => {
    const nextMode = officeDefaultMode === 'office' ? 'new_tab' : 'office';
    const ok = await onSaveConfig({
      ...config,
      office: {
        default_open_mode: nextMode,
        max_active_normal: config.office?.max_active_normal ?? 3,
        max_active_lite: config.office?.max_active_lite ?? 2,
      },
    });
    flash(
      ok
        ? nextMode === 'office'
          ? 'Mode buka default diubah ke Mode Kantor Keep-Alive.'
          : 'Mode buka default diubah ke Tab Baru.'
        : 'Gagal menyimpan preferensi Mode Kantor.'
    );
  };

  const handleClearCache = async () => {
    try {
      if ('caches' in window) {
        const keys = await caches.keys();
        await Promise.all(keys.map((k) => caches.delete(k)));
      }
      await fetch('/api/cache/clear', { method: 'POST' });
      onIconsRefreshed();
      setCacheDone(true);
      setTimeout(() => setCacheDone(false), 1600);
      flash('Cache browser & ikon dibersihkan.');
    } catch {
      flash('Gagal membersihkan cache.');
    }
  };

  const handleReloadData = async () => {
    setReloading(true);
    try {
      await onReloadAll();
      flash('Data server dimuat ulang.');
    } finally {
      setTimeout(() => setReloading(false), 400);
    }
  };

  const handleUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoginError('');
    const err = await onAdminLogin(adminPassword);
    if (err) {
      setLoginError(err);
    } else {
      setAdminPassword('');
      flash('Mode Admin dibuka.');
    }
  };

  const handleSaveYaml = async () => {
    if (!adminToken) return;
    const res = await fetch('/api/config/yaml', {
      method: 'PUT',
      headers: {
        'Content-Type': 'application/json',
        'X-Admin-Token': adminToken,
      },
      body: JSON.stringify({ yaml: yamlText }),
    });
    if (res.ok) {
      flash('YAML disimpan.');
      await onReloadAll();
    } else {
      flash(await res.text());
    }
  };

  const handleChangePassword = async () => {
    const res = await fetch('/api/auth/change-password', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        role: pwdRole,
        current_password: curPwd,
        new_password: newPwd,
      }),
    });
    if (res.ok) {
      flash(`Sandi ${pwdRole} berhasil diubah.`);
      setCurPwd('');
      setNewPwd('');
    } else {
      flash(await res.text());
    }
  };

  const inputClass =
    'w-full min-h-[44px] bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-input px-md py-sm font-body text-body-md text-light-on-surface dark:text-dark-on-surface placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant focus:outline-none focus:border-light-primary dark:focus:border-dark-primary focus:ring-1 focus:ring-light-primary dark:focus:ring-dark-primary';

  return (
    <main className="flex flex-col gap-section-gap pb-4">
      {statusMsg && (
        <div
          role="status"
          className="px-lg py-md rounded-card bg-light-surface-container dark:bg-dark-surface-container border border-light-primary dark:border-dark-primary font-body text-body-md text-light-primary dark:text-dark-primary"
        >
          {statusMsg}
        </div>
      )}

      {/* 1. Node Identity Card */}
      <section
        aria-label="Identitas node server"
        className="animate-anime-pop cel-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-card-padding flex flex-col gap-md"
      >
        <div className="flex items-start justify-between gap-sm">
          <div className="min-w-0">
            <h2 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
              Node · {hostname}
            </h2>
            <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mt-xs truncate">
              {ipDisplay} · {tailscaleIp ? 'Tailscale Mesh' : 'LAN'} · v{version} (:{activePort})
            </p>
          </div>
          <span
            role="status"
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant shrink-0"
          >
            <span className="w-2 h-2 rounded-full bg-light-primary dark:bg-status-live" aria-hidden="true" />
            <span className="font-label text-label-sm text-light-primary dark:text-dark-primary">
              Live
            </span>
          </span>
        </div>

        <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          Aplikasi dibuka di wadah Kantor Keep-Alive (tetap berjalan saat di-minimize ke Mini-Dock)
          dengan tombol cadangan Tab Baru pada setiap kartu dan bar ruang kerja.
        </p>

        <div className="flex items-center gap-sm">
          <button
            type="button"
            onClick={handlePingTest}
            disabled={pinging}
            className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-1.5 rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-60"
          >
            <Activity className="w-4 h-4" aria-hidden="true" />
            <span>{pinging ? 'Menguji...' : 'Uji Koneksi'}</span>
          </button>
          <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary tabular-nums">
            {pingResult}
          </span>
        </div>
      </section>

      {/* 2. Display Preferences & Profile */}
      <section aria-label="Preferensi tampilan dan Kantor" className="flex flex-col gap-md">
        <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
          Preferensi Tampilan &amp; Kantor
        </h2>

        <div className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card divide-y divide-light-outline-variant dark:divide-dark-outline-variant overflow-hidden">
          <ToggleSwitch
            id="switch-office-default"
            checked={officeDefaultMode === 'office'}
            label="Mode Kantor Keep-Alive (Default)"
            description={`Buka aplikasi di wadah iframe Hall. Batas aktif: ${config.office?.max_active_normal ?? 3} normal / ${config.office?.max_active_lite ?? 2} Mode Ringan.`}
            onToggle={handleToggleOfficeMode}
          />
          <ToggleSwitch
            id="switch-dark-mode"
            checked={isDark}
            label="Mode Gelap (Dark Mode)"
            description="Ganti antara tema siang cerah dan malam hutan"
            onToggle={onToggleTheme}
          />
          <ToggleSwitch
            id="switch-lite-mode"
            checked={liteMode}
            label="Mode Ringan (~2 GB RAM)"
            description="Matikan transisi masuk dan batasi wadah Kantor maksimal 2 aplikasi aktif"
            onToggle={onToggleLiteMode}
          />
          <ToggleSwitch
            id="switch-auto-refresh"
            checked={autoRefresh}
            label="Auto-refresh Telemetri"
            description="Perbarui CPU, RAM, dan status tiap 10 detik"
            onToggle={onToggleAutoRefresh}
          />

          <div className="p-card-padding space-y-md">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <div>
                <label
                  htmlFor="profile-name-input"
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Nama Tampilan
                </label>
                <input
                  id="profile-name-input"
                  type="text"
                  value={userName}
                  onChange={(e) => onChangeUserName(e.target.value)}
                  className={inputClass}
                />
              </div>
              <div>
                <label
                  htmlFor="profile-avatar-input"
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  URL Foto Profil (opsional)
                </label>
                <input
                  id="profile-avatar-input"
                  type="url"
                  value={avatarUrl}
                  onChange={(e) => onChangeAvatarUrl(e.target.value)}
                  placeholder="Kosongkan untuk maskot kuro"
                  className={inputClass}
                />
              </div>
            </div>

            <button
              type="button"
              onClick={onReplayGuide}
              className="cel-card w-full min-h-[44px] px-lg py-sm rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-on-surface dark:text-dark-on-surface flex items-center justify-center gap-xs hover:border-light-primary dark:hover:border-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press"
            >
              <Compass className="w-4 h-4 text-light-primary dark:text-dark-primary" aria-hidden="true" />
              <span>Mulai Tutorial Langkah Demi Langkah</span>
            </button>
          </div>
        </div>
      </section>

      {/* 3. Kelola Webapps (Open directly) */}
      <section aria-label="Kelola webapps" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Kelola Webapps
          </h2>
          <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary tabular-nums">
            {config.tiles.length} terdaftar
          </span>
        </div>

        <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-card-padding flex flex-col gap-md">
          <form onSubmit={handleAddApp} className="flex flex-col gap-sm">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <div>
                <label
                  htmlFor="webapp-name-input"
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Nama Webapp
                </label>
                <input
                  id="webapp-name-input"
                  type="text"
                  value={appName}
                  onChange={(e) => setAppName(e.target.value)}
                  placeholder="Nama (mis. Senandung)"
                  className={inputClass}
                />
              </div>
              <div>
                <label
                  htmlFor="webapp-endpoint-input"
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Alamat IP dan Port
                </label>
                <input
                  id="webapp-endpoint-input"
                  type="text"
                  value={appTarget}
                  onChange={(e) => setAppTarget(e.target.value)}
                  placeholder="127.0.0.1:4533"
                  className={`${inputClass} font-mono text-telemetry-mono-sm`}
                />
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <div>
                <label
                  htmlFor="webapp-public-input"
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  URL Publik Kustom (opsional)
                </label>
                <input
                  id="webapp-public-input"
                  type="text"
                  value={appPublicUrl}
                  onChange={(e) => setAppPublicUrl(e.target.value)}
                  placeholder="https://musik.domain.com"
                  className={`${inputClass} font-mono text-telemetry-mono-sm`}
                />
              </div>
              <div>
                <label
                  htmlFor="webapp-cat-select"
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Kategori Server
                </label>
                <div className="flex items-center gap-sm">
                  <select
                    id="webapp-cat-select"
                    value={appCategory}
                    onChange={(e) => setAppCategory(e.target.value)}
                    className="flex-1 min-h-[44px] bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-input px-md py-sm font-label text-label-sm text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
                  >
                    <option value="Server Lokal">Server Lokal</option>
                    <option value="Server MA">Server MA</option>
                    <option value="Server Home">Server Home</option>
                  </select>

                  <button
                    type="submit"
                    className="ios-tap cel-card shrink-0 inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm hover:-translate-y-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary"
                  >
                    <Plus className="w-4 h-4" aria-hidden="true" />
                    <span>Tambah</span>
                  </button>
                </div>
              </div>
            </div>
          </form>

          <div className="flex flex-wrap items-center gap-sm pt-xs">
            <button
              type="button"
              onClick={handleSync}
              disabled={syncing}
              className="ios-tap cel-card inline-flex items-center gap-xs min-h-[44px] px-md py-1.5 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-primary dark:text-dark-primary disabled:opacity-60"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${syncing ? 'animate-spin' : ''}`}
                aria-hidden="true"
              />
              <span>{syncing ? 'Menyinkronkan...' : 'Sinkronkan Aplikasi'}</span>
            </button>

            <button
              type="button"
              onClick={handleRefreshIcons}
              disabled={refreshingIcons}
              className="ios-tap cel-card inline-flex items-center gap-xs min-h-[44px] px-md py-1.5 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-on-surface dark:text-dark-on-surface disabled:opacity-60"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${refreshingIcons ? 'animate-spin' : ''}`}
                aria-hidden="true"
              />
              <span>{refreshingIcons ? 'Memuat...' : 'Muat Ulang Ikon'}</span>
            </button>
          </div>

          <div className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant border-t border-light-outline-variant dark:border-dark-outline-variant">
            {config.tiles.length === 0 ? (
              <p className="py-md text-center font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Belum ada aplikasi terdaftar. Tambah manual atau klik Sinkronkan Aplikasi.
              </p>
            ) : (
              config.tiles.map((t) => {
                const resolved = resolveAppUrl(t, config.reverse_proxy);
                return (
                  <div key={t.id} className="flex items-center justify-between gap-sm py-sm">
                    <div className="flex items-center gap-sm min-w-0">
                      <AppLogo tile={t} cacheBust={iconCacheBust} variant="compact" />
                      <div className="min-w-0">
                        <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                          {t.name}
                        </p>
                        <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
                          {resolved.displayLabel} · {t.category}
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleRemoveTile(t.id)}
                      aria-label={`Kurangi ${t.name}`}
                      className="ios-tap shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-tertiary dark:hover:text-dark-tertiary hover:border-light-tertiary dark:hover:border-dark-tertiary"
                    >
                      <Minus className="w-4 h-4" aria-hidden="true" />
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </div>
      </section>

      {/* 4. Reverse Proxy & Subdomain Generator */}
      <section aria-label="Reverse proxy dan generator config" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Reverse Proxy &amp; Subdomain
          </h2>
          {systemInfo && systemInfo.detected_web_servers.length > 0 && (
            <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
              Terdeteksi: {systemInfo.detected_web_servers.join(', ')}
            </span>
          )}
        </div>

        <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card overflow-hidden">
          <ToggleSwitch
            id="switch-reverse-proxy"
            checked={rpEnabled}
            label="Aktifkan Mode Subdomain"
            description="Jika nonaktif, aplikasi otomatis dibuka lewat Direct Port"
            onToggle={() => setRpEnabled((v) => !v)}
          />

          <div className="p-card-padding border-t border-light-outline-variant dark:border-dark-outline-variant space-y-md">
            <div className="grid grid-cols-2 gap-sm">
              <div>
                <span className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs">
                  Engine Proxy
                </span>
                <div className="grid grid-cols-2 gap-xs">
                  {(['caddy', 'nginx'] as const).map((eng) => (
                    <button
                      key={eng}
                      type="button"
                      onClick={() => setRpEngine(eng)}
                      className={`ios-tap min-h-[44px] rounded-input font-label text-label-sm border transition-colors ${
                        rpEngine === eng
                          ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary border-light-primary dark:border-dark-primary'
                          : 'bg-light-surface dark:bg-dark-surface text-light-on-surface-variant dark:text-dark-on-surface-variant border-light-outline-variant dark:border-dark-outline-variant'
                      }`}
                    >
                      {eng === 'caddy' ? 'Caddy' : 'Nginx'}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <span className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs">
                  Protokol Subdomain
                </span>
                <div className="grid grid-cols-2 gap-xs">
                  {(['https', 'http'] as const).map((sch) => (
                    <button
                      key={sch}
                      type="button"
                      onClick={() => setRpScheme(sch)}
                      className={`ios-tap min-h-[44px] rounded-input font-label text-label-sm border transition-colors ${
                        rpScheme === sch
                          ? 'bg-light-secondary text-light-on-secondary dark:bg-dark-secondary dark:text-dark-on-secondary border-light-secondary dark:border-dark-secondary'
                          : 'bg-light-surface dark:bg-dark-surface text-light-on-surface-variant dark:text-dark-on-surface-variant border-light-outline-variant dark:border-dark-outline-variant'
                      }`}
                    >
                      {sch.toUpperCase()}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div>
              <label
                htmlFor="rp-base-domain"
                className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
              >
                Base Domain (untuk &lt;slug&gt;.domain)
              </label>
              <input
                id="rp-base-domain"
                type="text"
                value={rpDomain}
                onChange={(e) => setRpDomain(e.target.value)}
                placeholder="home.bumiayu.lan atau 100-79-122-76.sslip.io"
                className={`${inputClass} font-mono text-telemetry-mono-sm`}
              />
            </div>

            <div className="flex flex-wrap items-center gap-sm">
              {ipDisplay && ipDisplay !== 'localhost' && (
                <button
                  type="button"
                  onClick={() => {
                    setRpDomain(buildSslipDomain(ipDisplay));
                    setRpScheme('http');
                  }}
                  className="cel-card inline-flex items-center justify-center min-h-[44px] px-md py-1.5 rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
                >
                  Pakai sslip.io ({ipDisplay})
                </button>
              )}

              <button
                type="button"
                onClick={handleSaveReverseProxy}
                className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-1.5 rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                <Save className="w-4 h-4" aria-hidden="true" />
                <span>Simpan Pengaturan Proxy</span>
              </button>

              {isAdmin && (
                <button
                  type="button"
                  onClick={handleApplyProxy}
                  disabled={applyingProxy}
                  className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-1.5 rounded-sm bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary font-label text-label-sm text-light-primary dark:text-dark-primary disabled:opacity-60"
                >
                  <RefreshCw className={`w-4 h-4 ${applyingProxy ? 'animate-spin-once' : ''}`} aria-hidden="true" />
                  <span>{applyingProxy ? 'Menerapkan...' : 'Terapkan & Reload Proxy'}</span>
                </button>
              )}
            </div>

            {proxyApplyResult && (
              <p
                role="status"
                className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface"
              >
                {proxyApplyResult}
              </p>
            )}

            <div className="space-y-xs">
              <div className="flex items-center justify-between gap-sm">
                <span className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Preview {rpEngine === 'caddy' ? 'Caddyfile' : 'nginx.conf'}
                </span>
                <button
                  type="button"
                  onClick={handleCopyProxyConfig}
                  className="inline-flex items-center gap-1 min-h-[44px] px-md py-1 rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-primary dark:text-dark-primary"
                >
                  {copiedProxy ? (
                    <>
                      <Check className="w-4 h-4" aria-hidden="true" />
                      <span>Tersalin</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-4 h-4" aria-hidden="true" />
                      <span>Salin Config</span>
                    </>
                  )}
                </button>
              </div>
              <pre className="max-h-56 overflow-auto p-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-mono text-[11px] leading-5 text-light-on-surface dark:text-dark-on-surface whitespace-pre">
                {generatedProxyConfig}
              </pre>
            </div>

            <div className="p-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-xs">
              <div className="flex items-center gap-xs font-label text-label-sm text-light-primary dark:text-dark-primary">
                <BookOpen className="w-4 h-4" aria-hidden="true" />
                <span>Langkah Cepat Setup Subdomain &amp; Embed Kantor</span>
              </div>
              <ol className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant space-y-1 list-decimal list-inside">
                <li>
                  Install {rpEngine === 'caddy' ? 'Caddy' : 'Nginx'} di server Anda, lalu tempel
                  config di atas (atau klik Terapkan &amp; Reload Proxy saat Admin aktif).
                </li>
                <li>
                  Arahkan wildcard DNS (mis. <code className="font-mono">*.{rpDomain || 'domain.anda'}</code> atau{' '}
                  <code className="font-mono">sslip.io</code>) ke IP server ({ipDisplay}).
                </li>
                <li>
                  Config sudah menyertakan header <code className="font-mono">frame-ancestors</code> agar
                  Senandung, Bugar, dan DompetMungil dapat dibuka di dalam Mode Kantor Keep-Alive.
                </li>
              </ol>
            </div>
          </div>
        </div>
      </section>

      {/* 5. Category Summary (Dynamic) */}
      <section aria-label="Kategori server" className="flex flex-col gap-md">
        <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
          Kategori Server
        </h2>

        <div className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card divide-y divide-light-outline-variant dark:divide-dark-outline-variant overflow-hidden">
          {categoryCounts.length === 0 ? (
            <div className="px-card-padding py-md font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Belum ada kategori aplikasi.
            </div>
          ) : (
            categoryCounts.map(([cat, count]) => (
              <div key={cat} className="flex items-center justify-between px-card-padding py-md">
                <span className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                  {cat}
                </span>
                <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
                  {count} aplikasi
                </span>
              </div>
            ))
          )}
        </div>
      </section>

      {/* 6. System Actions */}
      <section aria-label="Tindakan sistem" className="grid grid-cols-2 gap-grid-gap">
        <button
          type="button"
          onClick={handleClearCache}
          className="cel-card inline-flex items-center justify-center min-h-[44px] px-md py-sm rounded-pill bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface-variant dark:text-dark-on-surface-variant border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm hover:text-light-on-surface dark:hover:text-dark-on-surface hover:-translate-y-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press"
        >
          <span>{cacheDone ? 'Cache Bersih!' : 'Bersihkan Cache'}</span>
        </button>

        <button
          type="button"
          onClick={handleReloadData}
          disabled={reloading}
          className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-md py-sm rounded-pill bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface dark:text-dark-on-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm hover:border-light-primary dark:hover:border-dark-primary hover:-translate-y-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press disabled:opacity-60"
        >
          <RefreshCw
            className={`w-4 h-4 text-light-primary dark:text-dark-primary ${
              reloading ? 'animate-spin-once' : ''
            }`}
            aria-hidden="true"
          />
          <span>Muat Ulang</span>
        </button>
      </section>

      {/* 7. Akses Administrator (Sensitive Controls: Mastermind Credentials, Passwords, YAML) */}
      <section
        id="settings-admin-area"
        aria-label="Akses administrator"
        className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-card-padding space-y-md"
      >
        <div className="flex items-center justify-between gap-sm">
          <div className="flex items-center gap-xs font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            {isAdmin ? (
              <Unlock className="w-4 h-4 text-status-live" aria-hidden="true" />
            ) : (
              <Lock className="w-4 h-4" aria-hidden="true" />
            )}
            <span>Akses Administrator</span>
          </div>
          {isAdmin && (
            <button
              type="button"
              onClick={onLockAdmin}
              className="ios-tap min-h-[44px] px-md py-1 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
            >
              Kunci Kembali
            </button>
          )}
        </div>

        {!isAdmin ? (
          <div className="space-y-md">
            <form onSubmit={handleUnlock} className="space-y-sm">
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Buka kunci Admin untuk mengelola token Mastermind v2, editor config.yaml, serta
                pengaturan sandi Argon2.
              </p>
              <div className="flex gap-sm">
                <div className="flex-1">
                  <label htmlFor="admin-unlock-password" className="sr-only">
                    Sandi Admin
                  </label>
                  <input
                    id="admin-unlock-password"
                    type="password"
                    value={adminPassword}
                    onChange={(e) => setAdminPassword(e.target.value)}
                    placeholder="Sandi Admin..."
                    className={`${inputClass} min-h-[44px]`}
                  />
                </div>
                <button
                  type="submit"
                  className="ios-tap cel-card shrink-0 inline-flex items-center gap-xs min-h-[44px] px-lg py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                >
                  <ShieldCheck className="w-4 h-4" aria-hidden="true" />
                  <span>Buka Kunci</span>
                </button>
              </div>
              {loginError && (
                <p className="font-body text-card-subtitle text-light-tertiary dark:text-dark-tertiary">
                  {loginError}
                </p>
              )}
            </form>

            <div className="pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
              <button
                type="button"
                onClick={() => {
                  setShowResetBox((s) => !s);
                  setResetMsg('');
                }}
                className="inline-flex items-center min-h-[44px] font-label text-label-sm text-light-primary dark:text-dark-primary hover:underline text-left"
              >
                Lupa Sandi? Reset dengan 3 Pertanyaan Verifikasi
              </button>

              {showResetBox && (
                <div className="animate-ios-tab-enter mt-md p-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
                  {!recoveryConfigured ? (
                    <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant leading-relaxed">
                      3 pertanyaan verifikasi belum diatur oleh Admin. Jika ini instalasi baru,
                      gunakan sandi default <code className="font-mono">admin123</code> lalu atur
                      pertanyaan verifikasi di dalam panel Admin.
                    </p>
                  ) : (
                    <>
                      <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                        Jawab Semua 3 Pertanyaan Verifikasi
                      </p>
                      {recoveryQuestions.map((q, idx) => (
                        <div key={idx} className="space-y-xs">
                          <label
                            htmlFor={`recovery-ans-${idx}`}
                            className="block font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant"
                          >
                            {idx + 1}. {q}
                          </label>
                          <input
                            id={`recovery-ans-${idx}`}
                            type="text"
                            value={recoveryAnswers[idx]}
                            onChange={(e) => {
                              const next: [string, string, string] = [...recoveryAnswers] as [
                                string,
                                string,
                                string,
                              ];
                              next[idx] = e.target.value;
                              setRecoveryAnswers(next);
                            }}
                            placeholder="Jawaban Anda..."
                            className={`${inputClass} min-h-[44px]`}
                          />
                        </div>
                      ))}
                      <div>
                        <label
                          htmlFor="recovery-new-pwd"
                          className="block font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                        >
                          Sandi Admin Baru
                        </label>
                        <input
                          id="recovery-new-pwd"
                          type="password"
                          value={resetNewPwd}
                          onChange={(e) => setResetNewPwd(e.target.value)}
                          placeholder="Minimal 4 karakter"
                          className={`${inputClass} min-h-[44px]`}
                        />
                      </div>
                      <button
                        type="button"
                        onClick={async () => {
                          setResetMsg('');
                          const res = await fetch('/api/auth/reset-admin', {
                            method: 'POST',
                            headers: { 'Content-Type': 'application/json' },
                            body: JSON.stringify({
                              answers: recoveryAnswers,
                              new_password: resetNewPwd,
                            }),
                          });
                          const data = await res.json();
                          if (res.ok && data.ok) {
                            setResetMsg(
                              'Sandi Admin berhasil direset. Silakan masuk dengan sandi baru.'
                            );
                            setRecoveryAnswers(['', '', '']);
                            setResetNewPwd('');
                          } else {
                            setResetMsg(data.error || 'Gagal mereset sandi.');
                          }
                        }}
                        className="ios-tap cel-card w-full min-h-[44px] rounded-pill bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary font-label text-label-sm"
                      >
                        Reset Sandi Admin
                      </button>
                      {resetMsg && (
                        <p className="font-body text-card-subtitle text-light-tertiary dark:text-dark-tertiary">
                          {resetMsg}
                        </p>
                      )}
                    </>
                  )}
                </div>
              )}
            </div>
          </div>
        ) : (
          <div className="space-y-lg">
            {/* Mastermind v2 Bridge */}
            <div className="p-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
              <div className="space-y-xs">
                <div className="flex items-center justify-between gap-sm">
                  <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    Mastermind v2 (Opsional / Legacy)
                  </h3>
                  <span className="font-label text-label-sm text-light-primary dark:text-dark-primary">
                    {mastermindStatus?.status === 'connected'
                      ? 'Terhubung'
                      : mastermindStatus?.status === 'token_missing'
                      ? 'Token belum diatur'
                      : mastermindStatus?.status === 'token_invalid'
                      ? 'Token ditolak'
                      : mastermindStatus?.status === 'unreachable'
                      ? 'Tidak terjangkau'
                      : 'Memeriksa...'}
                  </span>
                </div>
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Bumiayu Hall v2 mengelola aplikasi secara mandiri lewat systemd. Pengaturan ini hanya dipakai bila Anda masih menghubungkan node Mastermind lama.
                </p>
              </div>
              {mastermindStatus?.last_error && (
                <p className="font-body text-card-subtitle text-light-tertiary dark:text-dark-tertiary">
                  {mastermindStatus.last_error}
                </p>
              )}
              <div className="space-y-sm">
                <div>
                  <label
                    htmlFor="mm-url-input"
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                  >
                    URL API Mastermind
                  </label>
                  <input
                    id="mm-url-input"
                    type="text"
                    value={mmUrl}
                    onChange={(e) => setMmUrl(e.target.value)}
                    placeholder="https://127.0.0.1:8443"
                    className={`${inputClass} min-h-[44px] font-mono text-telemetry-mono-sm`}
                  />
                </div>
                <div>
                  <label
                    htmlFor="mm-token-input"
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                  >
                    Bridge Token (X-Bumiayu-Bridge-Token)
                  </label>
                  <input
                    id="mm-token-input"
                    type="password"
                    value={mmToken}
                    onChange={(e) => setMmToken(e.target.value)}
                    placeholder="Token Mastermind..."
                    className={`${inputClass} min-h-[44px] font-mono text-telemetry-mono-sm`}
                  />
                </div>
                <label className="flex items-center gap-sm min-h-[44px] font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant cursor-pointer">
                  <input
                    type="checkbox"
                    checked={mmInsecure}
                    onChange={(e) => setMmInsecure(e.target.checked)}
                    className="w-4 h-4 shrink-0 rounded border-light-outline-variant dark:border-dark-outline-variant"
                  />
                  <span>Izinkan sertifikat TLS self-signed</span>
                </label>
                <label className="flex items-center gap-sm min-h-[44px] font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant cursor-pointer">
                  <input
                    type="checkbox"
                    checked={mmLocalScan}
                    onChange={(e) => setMmLocalScan(e.target.checked)}
                    className="w-4 h-4 shrink-0 rounded border-light-outline-variant dark:border-dark-outline-variant"
                  />
                  <span>Aktifkan deteksi port web lokal saat sinkronisasi</span>
                </label>
              </div>
              <div className="flex flex-wrap gap-sm pt-xs">
                <button
                  type="button"
                  disabled={testingMm}
                  onClick={async () => {
                    setTestingMm(true);
                    try {
                      const res = await fetch('/api/v1/mastermind/test', {
                        method: 'POST',
                        headers: {
                          'Content-Type': 'application/json',
                          ...(adminToken ? { 'X-Admin-Token': adminToken } : {}),
                        },
                        body: JSON.stringify({
                          admin_token: adminToken || '',
                          mastermind_api_url: mmUrl,
                          mastermind_bridge_token: mmToken,
                          mastermind_insecure_tls: mmInsecure,
                        }),
                      });
                      const data = await res.json();
                      flash(
                        data.connection_status === 'connected'
                          ? `Terhubung (${data.apps?.length ?? 0} aplikasi ditemukan).`
                          : data.last_error || `Status: ${data.connection_status}`
                      );
                    } finally {
                      setTestingMm(false);
                    }
                  }}
                  className="ios-tap cel-card min-h-[44px] px-md py-1.5 rounded-pill bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm disabled:opacity-50"
                >
                  {testingMm ? 'Menguji...' : 'Test Koneksi'}
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const ok = await onSaveConfig({
                      ...config,
                      mastermind_api_url: mmUrl,
                      mastermind_bridge_token: mmToken,
                      mastermind_insecure_tls: mmInsecure,
                      enable_local_port_scan: mmLocalScan,
                    });
                    flash(
                      ok
                        ? 'Konfigurasi Mastermind disimpan.'
                        : 'Gagal menyimpan konfigurasi Mastermind.'
                    );
                  }}
                  className="ios-tap cel-card min-h-[44px] px-md py-1.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                >
                  Simpan Koneksi
                </button>
              </div>
            </div>

            {/* Password Change */}
            <div className="space-y-sm pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
              <div className="flex items-center gap-xs font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                <KeyRound className="w-4 h-4" aria-hidden="true" />
                <span>Ubah Sandi (Argon2)</span>
              </div>
              <div className="flex gap-sm">
                <button
                  type="button"
                  onClick={() => setPwdRole('admin')}
                  className={`ios-tap min-h-[44px] px-lg py-1 rounded-pill font-label text-label-sm border ${
                    pwdRole === 'admin'
                      ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary border-light-primary dark:border-dark-primary'
                      : 'bg-light-surface dark:bg-dark-surface border-light-outline-variant dark:border-dark-outline-variant'
                  }`}
                >
                  Admin
                </button>
                <button
                  type="button"
                  onClick={() => setPwdRole('root')}
                  className={`ios-tap min-h-[44px] px-lg py-1 rounded-pill font-label text-label-sm border ${
                    pwdRole === 'root'
                      ? 'bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary border-light-tertiary dark:border-dark-tertiary'
                      : 'bg-light-surface dark:bg-dark-surface border-light-outline-variant dark:border-dark-outline-variant'
                  }`}
                >
                  Root
                </button>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
                <div>
                  <label
                    htmlFor="pwd-current-input"
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                  >
                    Sandi Lama
                  </label>
                  <input
                    id="pwd-current-input"
                    type="password"
                    value={curPwd}
                    onChange={(e) => setCurPwd(e.target.value)}
                    placeholder="Sandi lama"
                    className={`${inputClass} min-h-[44px]`}
                  />
                </div>
                <div>
                  <label
                    htmlFor="pwd-new-input"
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                  >
                    Sandi Baru
                  </label>
                  <input
                    id="pwd-new-input"
                    type="password"
                    value={newPwd}
                    onChange={(e) => setNewPwd(e.target.value)}
                    placeholder="Minimal 4 karakter"
                    className={`${inputClass} min-h-[44px]`}
                  />
                </div>
              </div>
              <button
                type="button"
                onClick={handleChangePassword}
                className="ios-tap cel-card min-h-[44px] px-lg py-1.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Simpan Sandi Baru
              </button>
            </div>

            {/* 3-Question Verification Setup */}
            <div className="space-y-sm pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
              <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                Atur 3 Pertanyaan Verifikasi (Reset Sandi Admin)
              </h3>
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Ketiganya wajib dijawab benar jika suatu saat Anda lupa sandi Admin.
              </p>
              {[0, 1, 2].map((idx) => (
                <div key={idx} className="space-y-xs">
                  <label
                    htmlFor={`setup-q-${idx}`}
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
                  >
                    Pertanyaan &amp; Jawaban #{idx + 1}
                  </label>
                  <input
                    id={`setup-q-${idx}`}
                    type="text"
                    value={setupQuestions[idx]}
                    onChange={(e) => {
                      const next: [string, string, string] = [...setupQuestions] as [
                        string,
                        string,
                        string,
                      ];
                      next[idx] = e.target.value;
                      setSetupQuestions(next);
                    }}
                    placeholder={`Pertanyaan ${idx + 1}`}
                    className={`${inputClass} min-h-[44px]`}
                  />
                  <input
                    aria-label={`Jawaban pertanyaan ${idx + 1}`}
                    type="text"
                    value={setupAnswers[idx]}
                    onChange={(e) => {
                      const next: [string, string, string] = [...setupAnswers] as [
                        string,
                        string,
                        string,
                      ];
                      next[idx] = e.target.value;
                      setSetupAnswers(next);
                    }}
                    placeholder={`Jawaban mudah diingat #${idx + 1}`}
                    className={`${inputClass} min-h-[44px]`}
                  />
                </div>
              ))}
              <button
                type="button"
                onClick={async () => {
                  const res = await fetch('/api/auth/recovery-setup', {
                    method: 'POST',
                    headers: {
                      'Content-Type': 'application/json',
                      ...(adminToken ? { 'X-Admin-Token': adminToken } : {}),
                    },
                    body: JSON.stringify({
                      admin_token: adminToken || '',
                      items: [0, 1, 2].map((i) => ({
                        question: setupQuestions[i],
                        answer: setupAnswers[i],
                      })),
                    }),
                  });
                  if (res.ok) {
                    setRecoveryConfigured(true);
                    setRecoveryQuestions([...setupQuestions]);
                    setSetupAnswers(['', '', '']);
                    flash('3 pertanyaan verifikasi berhasil disimpan.');
                  } else {
                    flash(await res.text());
                  }
                }}
                className="ios-tap cel-card min-h-[44px] px-lg py-1.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Simpan 3 Pertanyaan
              </button>
            </div>

            <AdminAiSettings
              adminToken={adminToken}
              jobLogs={jobLogs}
              onReloadAll={onReloadAll}
              onNotify={flash}
            />

            {/* Collapsible YAML Editor */}
            <div className="pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
              <button
                type="button"
                aria-expanded={showYaml}
                onClick={() => setShowYaml((s) => !s)}
                className="ios-tap w-full min-h-[44px] flex items-center justify-between font-card text-card-title text-light-on-surface dark:text-dark-on-surface py-xs"
              >
                <span>Editor YAML Lanjutan (config.yaml)</span>
                {showYaml ? (
                  <ChevronUp className="w-4 h-4" aria-hidden="true" />
                ) : (
                  <ChevronDown className="w-4 h-4" aria-hidden="true" />
                )}
              </button>
              {showYaml && (
                <div className="animate-ios-tab-enter mt-sm space-y-sm">
                  {yamlError && (
                    <p className="font-body text-card-subtitle text-light-tertiary dark:text-dark-tertiary">
                      {yamlError}
                    </p>
                  )}
                  <label htmlFor="yaml-editor-textarea" className="sr-only">
                    Isi config.yaml
                  </label>
                  <textarea
                    id="yaml-editor-textarea"
                    value={yamlText}
                    onChange={(e) => setYamlText(e.target.value)}
                    rows={10}
                    className="w-full font-mono text-[12px] bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-input p-md text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
                  />
                  <button
                    type="button"
                    onClick={handleSaveYaml}
                    className="ios-tap cel-card inline-flex items-center gap-xs min-h-[44px] px-lg py-1.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                  >
                    <Save className="w-4 h-4" aria-hidden="true" />
                    <span>Simpan YAML</span>
                  </button>
                </div>
              )}
            </div>
          </div>
        )}
      </section>
    </main>
  );
}
