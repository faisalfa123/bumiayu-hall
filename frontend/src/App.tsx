import { lazy, Suspense, useEffect, useState } from 'react';
import {
  Activity,
  Box,
  Cpu,
  Gauge,
  LayoutGrid,
  Moon,
  MoreHorizontal,
  Power,
  Rocket,
  Search,
  Settings,
  Shield,
  Sun,
  User,
  Wifi,
} from 'lucide-react';
import { AppConfig, SystemInfo, SystemStats } from './types';
import { AppTileCard } from './components/AppTileCard';
import { OnboardingGuide } from './components/OnboardingGuide';
import { SettingsModal } from './components/SettingsModal';

const Office3DView = lazy(() =>
  import('./components/Office3DView').then((m) => ({ default: m.Office3DView }))
);

type BottomTab = 'home' | 'perf' | 'space3d' | 'appmgr';

export default function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [stats, setStats] = useState<SystemStats | null>(null);

  const [adminToken, setAdminToken] = useState<string | null>(() =>
    localStorage.getItem('bumiayu_admin_token')
  );
  const [userName, setUserName] = useState(() => localStorage.getItem('bumiayu_user_name') || 'Pengguna');
  const [avatarUrl, setAvatarUrl] = useState(() => localStorage.getItem('bumiayu_avatar') || '');
  const [darkMode, setDarkMode] = useState(() => localStorage.getItem('bumiayu_theme') !== 'light');
  const [themePreset, setThemePreset] = useState(() => localStorage.getItem('bumiayu_preset') || 'default');
  const [now, setNow] = useState(() => new Date());

  const [activeTab, setActiveTab] = useState<BottomTab>('home');
  const [serviceStates, setServiceStates] = useState<Record<string, boolean>>({});
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [userSettingsOpen, setUserSettingsOpen] = useState(false);
  const [guideOpen, setGuideOpen] = useState(false);
  const [query, setQuery] = useState('');

  // Hidden Admin Login inside "Tentang Aplikasi"
  const [showAdminLogin, setShowAdminLogin] = useState(false);
  const [adminPassInput, setAdminPassInput] = useState('');
  const [authError, setAuthError] = useState('');

  const [mastermindStatus, setMastermindStatus] = useState<{ status: string; last_error?: string | null; stale?: boolean } | null>(null);
  const [liveApps, setLiveApps] = useState<Record<string, { running?: boolean; healthy?: boolean; status?: string }>>({});

  const isAdmin = Boolean(adminToken);

  const loadData = () => {
    Promise.all([
      fetch('/api/config').then((r) => r.json()),
      fetch('/api/system-info').then((r) => r.json()),
      fetch('/api/v1/system/stats').then((r) => r.json()),
    ])
      .then(([cfg, sys, st]) => {
        setConfig(cfg);
        setSystemInfo(sys);
        setStats(st);
        if (!localStorage.getItem('bumiayu_hall_onboarded')) {
          setGuideOpen(true);
        }
      })
      .catch(() => {});
  };

  useEffect(() => {
    loadData();
    const timer = setInterval(() => {
      setNow(new Date());
      fetch('/api/v1/system/stats')
        .then((r) => r.json())
        .then(setStats)
        .catch(() => {});
      fetch('/api/config')
        .then((r) => r.json())
        .then(setConfig)
        .catch(() => {});
    }, 10000);
    const es = new EventSource('/api/v1/events');
    es.addEventListener('status', (ev) => {
      try {
        const data = JSON.parse((ev as MessageEvent).data);
        setMastermindStatus({
          status: data.status,
          last_error: data.last_error,
          stale: data.stale,
        });
        if (data.apps) {
          setLiveApps(data.apps);
        }
      } catch {
        // ignore parse error
      }
    });
    return () => {
      clearInterval(timer);
      es.close();
    };
  }, []);

  const handleSaveConfig = async (newCfg: AppConfig) => {
    const res = await fetch('/api/config', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(newCfg),
    });
    if (res.ok) setConfig(newCfg);
  };

  const handleAdminLogin = async () => {
    setAuthError('');
    const res = await fetch('/api/auth/admin', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password: adminPassInput }),
    });
    const data = await res.json();
    if (res.ok && data.admin_token) {
      localStorage.setItem('bumiayu_admin_token', data.admin_token);
      setAdminToken(data.admin_token);
      setAdminPassInput('');
      setShowAdminLogin(false);
      setUserSettingsOpen(false);
    } else {
      setAuthError(data.error || 'Sandi Admin salah');
    }
  };

  const switchToUserMode = () => {
    localStorage.removeItem('bumiayu_admin_token');
    setAdminToken(null);
    setSettingsOpen(false);
  };

  const toggleService = async (slug: string, enable: boolean) => {
    if (!adminToken) return;
    await fetch('/api/service/toggle', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ slug, enable, admin_token: adminToken }),
    });
  };

  const handleServerAction = async (action: string) => {
    const rootPassword = window.prompt(`Masukkan Sandi Root untuk aksi "${action}":`);
    if (!rootPassword) return;
    const res = await fetch('/api/server/action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action, root_password: rootPassword }),
    });
    if (res.ok) {
      alert(`Aksi ${action} berhasil dikirim.`);
    } else {
      alert('Sandi Root salah!');
    }
  };

  const filteredTiles =
    config?.tiles.filter(
      (t) =>
        t.name.toLowerCase().includes(query.toLowerCase()) ||
        t.category.toLowerCase().includes(query.toLowerCase())
    ) ?? [];

  const presetBg =
    themePreset === 'matcha'
      ? 'bg-[#0d1a14] text-emerald-50'
      : themePreset === 'hokkaido'
      ? 'bg-slate-100 text-slate-900'
      : themePreset === 'teak'
      ? 'bg-[#1a130d] text-amber-50'
      : darkMode
      ? 'bg-[#0a0a0c] text-white'
      : 'bg-slate-100 text-slate-900';
  const bgClass = presetBg;
  const cardClass =
    themePreset === 'hokkaido' || !darkMode
      ? 'bg-white border-slate-200 shadow-sm'
      : 'bg-[#16181d] border-white/10';

  return (
    <div className={`min-h-screen ${bgClass} px-4 pt-3 pb-24 max-w-md mx-auto transition-colors`}>
      {/* Compact Top Bar Header */}
      <header className="flex items-center justify-between py-2 mb-3">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <span className="text-[11px] opacity-60">Hai,</span>
            <h1 className="text-base font-bold tracking-tight truncate">
              {isAdmin ? 'Admin' : userName}
            </h1>
            {isAdmin && (
              <span className="text-[9px] px-1.5 py-0.5 rounded bg-sky-500/20 text-sky-400 font-mono">
                ADMIN
              </span>
            )}
          </div>
          <div id="system-status-bar" className="flex items-center gap-1.5 text-[10px] opacity-60 font-mono truncate">
            <span className="text-emerald-400">:{systemInfo?.active_port ?? 1001}</span>
            <span>·</span>
            <span className="truncate">{systemInfo?.tailscale_ip || systemInfo?.lan_ip || window.location.hostname}</span>
          </div>
        </div>

        <button
          onClick={() => (isAdmin ? setSettingsOpen(true) : setUserSettingsOpen(true))}
          className="w-9 h-9 rounded-full overflow-hidden border-2 border-amber-400/80 bg-white/10 flex items-center justify-center shrink-0 active:scale-95 transition-transform duration-100"
          aria-label="Profil Pengguna"
        >
          {avatarUrl ? (
            <img src={avatarUrl} alt="Avatar" className="w-full h-full object-cover" />
          ) : (
            <User className="w-4 h-4 opacity-80" />
          )}
        </button>
      </header>

      {activeTab === 'home' && (
        <>
          {/* System Status Capsule Bar */}
          <div className="flex overflow-x-auto space-x-3 scrollbar-none pb-2 mb-3">
            {/* Capsule 1: CPU */}
            <div className="bg-white/5 backdrop-blur-md rounded-xl p-3 border border-white/10 min-w-[160px] shrink-0">
              <div className="text-[10px] uppercase tracking-wider opacity-60">CPU</div>
              <div className="flex items-baseline justify-between mt-1">
                <span className="text-lg font-bold font-mono">{stats ? `${stats.cpu_percent.toFixed(0)}%` : '--%'}</span>
                <span className="text-xs text-amber-400 font-mono">
                  {stats?.cpu_temp_c ? `${stats.cpu_temp_c.toFixed(1)}°C` : 'N/A'}
                </span>
              </div>
            </div>

            {/* Capsule 2: RAM */}
            <div className="bg-white/5 backdrop-blur-md rounded-xl p-3 border border-white/10 min-w-[160px] shrink-0">
              <div className="flex justify-between text-[10px] opacity-60 mb-1.5">
                <span>RAM</span>
                <span className="font-mono">{stats ? `${stats.ram_used_mb} MB` : '--'}</span>
              </div>
              <div className="h-1 rounded-full bg-white/10 overflow-hidden">
                <div
                  className="h-full bg-emerald-400 transition-all duration-300"
                  style={{ width: `${Math.min(100, stats?.ram_percent ?? 0)}%` }}
                />
              </div>
              <div className="text-[10px] opacity-50 mt-1 font-mono">
                {stats ? `dari ${stats.ram_total_mb} MB` : '-'}
              </div>
            </div>

            {/* Capsule 3: Net */}
            <div className="bg-white/5 backdrop-blur-md rounded-xl p-3 border border-white/10 min-w-[160px] shrink-0">
              <div className="flex items-center justify-between text-[10px] opacity-60">
                <span className="flex items-center gap-1"><Wifi className="w-3 h-3" /> Net</span>
                <span className={`px-1.5 py-0.5 rounded text-[9px] font-semibold ${systemInfo?.tailscale_ip ? 'bg-emerald-500/20 text-emerald-400' : 'bg-white/10 text-white/60'}`}>
                  {systemInfo?.tailscale_ip ? 'Tailscale Active' : 'Inactive'}
                </span>
              </div>
              <div className="text-xs font-mono font-semibold mt-1.5 truncate">
                {stats?.hostname ?? 'DietPi'}
              </div>
            </div>

            {/* Capsule 4: Info (Clock & Date) */}
            <div className="bg-white/5 backdrop-blur-md rounded-xl p-3 border border-white/10 min-w-[160px] shrink-0">
              <div className="text-lg font-bold font-mono leading-tight">
                {now.toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' })}
              </div>
              <div className="text-[10px] opacity-60 mt-0.5">
                {now.toLocaleDateString('id-ID', { weekday: 'short', day: 'numeric', month: 'short' })}
              </div>
            </div>
          </div>

          {/* Quick Access (Admin Only) OR Search Bar (User) */}
          {isAdmin ? (
            <div className="mb-5">
              <div className="text-xs font-semibold opacity-70 mb-2.5">Quick Access (Server)</div>
              <div className="grid grid-cols-5 gap-2">
                {[
                  { label: 'Wi-Fi', icon: Wifi, action: 'network-restart' },
                  { label: 'Usage', icon: Activity, action: 'usage-check' },
                  { label: 'Reboot', icon: Power, action: 'reboot' },
                  { label: 'Proxy', icon: Shield, action: 'proxy-reload' },
                  { label: 'More', icon: MoreHorizontal, action: 'more' },
                ].map((q) => (
                  <button
                    key={q.label}
                    onClick={() => (q.action === 'more' ? setSettingsOpen(true) : handleServerAction(q.action))}
                    className={`p-2.5 rounded-xl border ${cardClass} flex flex-col items-center gap-1 hover:border-sky-500/50 transition`}
                  >
                    <q.icon className="w-4 h-4 opacity-85" />
                    <span className="text-[10px] opacity-70">{q.label}</span>
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <div className={`mb-5 flex items-center gap-2 px-3 py-2.5 rounded-xl border ${cardClass}`}>
              <Search className="w-4 h-4 opacity-50" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Cari aplikasi..."
                className="bg-transparent text-sm w-full focus:outline-none"
              />
            </div>
          )}

          {/* App Grid (2 Columns) */}
          <div id="tile-grid-area" className="space-y-2.5">
            <div className="flex items-center justify-between text-xs font-semibold opacity-70">
              <span>Aplikasi ({filteredTiles.length})</span>
            </div>
            <div className="grid grid-cols-2 gap-3">
              {filteredTiles.map((tile) => (
                <AppTileCard
                  key={tile.id}
                  tile={tile}
                  isAdmin={isAdmin}
                  isEnabled={serviceStates[tile.slug] ?? true}
                  onToggleService={(slug, next) => {
                    setServiceStates((prev) => ({ ...prev, [slug]: next }));
                    toggleService(slug, next);
                  }}
                />
              ))}
            </div>
          </div>
        </>
      )}

      {activeTab === 'perf' && (
        <div className="space-y-3 animate-fade-up">
          <h2 className="text-base font-bold">System Analytics</h2>
          <div className="grid grid-cols-1 gap-3">
            {/* Card 1: Storage */}
            <div className={`p-4 rounded-2xl border ${cardClass} space-y-2.5`}>
              <div className="text-xs font-semibold opacity-75">Storage (Root & Eksternal)</div>
              {stats?.disks?.map((d) => {
                const pct = d.total_gb > 0 ? (d.used_gb / d.total_gb) * 100 : 0;
                return (
                  <div key={d.mount} className="space-y-1">
                    <div className="flex justify-between text-[11px] font-mono">
                      <span>{d.mount}</span>
                      <span>{d.used_gb.toFixed(1)} / {d.total_gb.toFixed(0)} GB ({pct.toFixed(0)}%)</span>
                    </div>
                    <div className="h-1.5 rounded-full bg-white/10 overflow-hidden">
                      <div className="h-full bg-sky-400" style={{ width: `${Math.min(100, pct)}%` }} />
                    </div>
                  </div>
                );
              })}
            </div>

            {/* Card 2: Top 3 Processes */}
            <div className={`p-4 rounded-2xl border ${cardClass} space-y-2`}>
              <div className="text-xs font-semibold opacity-75">Top 3 Processes</div>
              {stats?.top_processes?.map((p, idx) => (
                <div key={`${p.name}-${idx}`} className="flex items-center justify-between text-xs py-1 border-b border-white/5 last:border-0">
                  <span className="font-mono truncate max-w-[160px]">{p.name}</span>
                  <span className="font-mono text-[11px] opacity-75">
                    {p.memory_mb} MB · {p.cpu_percent.toFixed(1)}%
                  </span>
                </div>
              ))}
            </div>

            {/* Card 3: System Uptime & OS */}
            <div className={`p-4 rounded-2xl border ${cardClass} flex items-center justify-between`}>
              <div>
                <div className="text-xs font-semibold opacity-75">System Uptime & OS</div>
                <div className="text-sm font-bold mt-1">{stats?.os_name ?? 'DietPi / Linux'}</div>
                <div className="text-[11px] opacity-60 font-mono">Hostname: {stats?.hostname ?? '-'}</div>
              </div>
              <div className="text-right">
                <div className="text-lg font-bold font-mono text-emerald-400">{stats?.uptime_hours ?? 0}j</div>
                <div className="text-[10px] opacity-60">Uptime</div>
              </div>
            </div>
          </div>

          {isAdmin && (
            <div className={`p-3.5 rounded-2xl border ${cardClass} space-y-2`}>
              <div className="text-xs font-semibold opacity-75">Kontrol Power Server (Sandi Root)</div>
              <div className="grid grid-cols-3 gap-2">
                <button
                  onClick={() => handleServerAction('start-services')}
                  className="py-2 rounded-xl bg-emerald-600/80 hover:bg-emerald-500 text-white text-xs font-semibold"
                >
                  Start
                </button>
                <button
                  onClick={() => handleServerAction('reboot')}
                  className="py-2 rounded-xl bg-amber-600/80 hover:bg-amber-500 text-white text-xs font-semibold"
                >
                  Restart
                </button>
                <button
                  onClick={() => handleServerAction('poweroff')}
                  className="py-2 rounded-xl bg-red-600/80 hover:bg-red-500 text-white text-xs font-semibold"
                >
                  Poweroff
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      {activeTab === 'appmgr' && isAdmin && (
        <div className={`p-4 rounded-2xl border ${cardClass} space-y-3 animate-fade-up`}>
          <div className="flex items-center justify-between">
            <h2 className="text-base font-bold">App Manager (Inline)</h2>
            <button
              onClick={() => setSettingsOpen(true)}
              className="text-xs px-3 py-1 rounded-lg bg-sky-600 hover:bg-sky-500 text-white font-semibold"
            >
              + Scan / Tambah
            </button>
          </div>
          <p className="text-xs opacity-60">
            Kelola aplikasi yang terdeteksi di server Anda langsung dari tab ini.
          </p>
          <div className="space-y-2">
            {config?.tiles.map((t) => (
              <div key={t.id} className="flex items-center justify-between p-2.5 rounded-xl bg-black/20 border border-white/10">
                <div className="min-w-0">
                  <div className="text-sm font-semibold truncate">{t.name}</div>
                  <div className="text-[11px] opacity-50 truncate">/p/{t.slug}/ → {t.target_url}</div>
                </div>
                <a href={`/p/${t.slug}/`} className="px-2.5 py-1 rounded bg-sky-600 text-white text-xs font-semibold">
                  Buka
                </a>
              </div>
            ))}
          </div>
        </div>
      )}

      {activeTab === 'space3d' && (
        <Suspense fallback={<div className="p-6 text-center text-xs opacity-60">Memuat Kantor 3D...</div>}>
          <Office3DView
            tiles={config?.tiles ?? []}
            cpuPercent={stats?.cpu_percent ?? 0}
            ramPercent={stats?.ram_percent ?? 0}
          />
        </Suspense>
      )}

      {/* Bottom Bar (4 Icons, Mobile Only sm:hidden) */}
      <nav
        className={`sm:hidden fixed bottom-0 inset-x-0 z-30 border-t ${
          darkMode ? 'bg-[#121418]/95 border-white/10' : 'bg-white/95 border-slate-200'
        } backdrop-blur-md pb-[env(safe-area-inset-bottom)]`}
      >
        <div className="max-w-md mx-auto flex items-center justify-around h-14 px-2">
          <button
            onClick={() => setActiveTab('home')}
            className={`flex flex-col items-center gap-0.5 text-[10px] ${activeTab === 'home' ? 'text-sky-400' : 'opacity-60'}`}
          >
            <LayoutGrid className="w-5 h-5" />
            <span>Home</span>
          </button>

          <button
            onClick={() => setActiveTab('perf')}
            className={`flex flex-col items-center gap-0.5 text-[10px] ${activeTab === 'perf' ? 'text-sky-400' : 'opacity-60'}`}
          >
            <Gauge className="w-5 h-5" />
            <span>Performa</span>
          </button>

          {isAdmin ? (
            <button
              onClick={() => setActiveTab('appmgr')}
              className={`flex flex-col items-center gap-0.5 text-[10px] ${activeTab === 'appmgr' ? 'text-sky-400' : 'opacity-60'}`}
            >
              <Rocket className="w-5 h-5" />
              <span>App Mgr</span>
            </button>
          ) : (
            <button
              onClick={() => setActiveTab('space3d')}
              className={`flex flex-col items-center gap-0.5 text-[10px] ${activeTab === 'space3d' ? 'text-sky-400' : 'opacity-60'}`}
            >
              <Box className="w-5 h-5" />
              <span>3D</span>
            </button>
          )}

          <button
            id="settings-btn"
            onClick={() => (isAdmin ? setSettingsOpen(true) : setUserSettingsOpen(true))}
            className="flex flex-col items-center gap-0.5 text-[10px] opacity-60"
          >
            <Settings className="w-5 h-5" />
            <span>Pengaturan</span>
          </button>
        </div>
      </nav>

      {/* User Safe Settings Modal + Hidden Admin Login in "Tentang Aplikasi" */}
      {userSettingsOpen && (
        <div className="fixed inset-0 z-40 bg-black/75 backdrop-blur-sm flex items-end sm:items-center justify-center p-0 sm:p-4">
          <div className={`w-full max-w-md rounded-t-2xl sm:rounded-2xl border p-5 space-y-4 ${cardClass}`}>
            <div className="flex items-center justify-between">
              <h2 className="text-base font-bold">Pengaturan Pengguna</h2>
              <button onClick={() => setUserSettingsOpen(false)} className="text-xs opacity-60">Tutup</button>
            </div>

            <div className="flex items-center justify-between py-2 border-b border-white/10">
              <span className="text-sm">Mode Tampilan</span>
              <button
                onClick={() => {
                  const next = !darkMode;
                  setDarkMode(next);
                  localStorage.setItem('bumiayu_theme', next ? 'dark' : 'light');
                }}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/10 text-xs"
              >
                {darkMode ? <Moon className="w-3.5 h-3.5" /> : <Sun className="w-3.5 h-3.5" />}
                {darkMode ? 'Dark Mode' : 'Light Mode'}
              </button>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs opacity-70">Nama Tampilan</label>
              <input
                type="text"
                value={userName}
                onChange={(e) => {
                  setUserName(e.target.value);
                  localStorage.setItem('bumiayu_user_name', e.target.value);
                }}
                className="w-full px-3 py-2 rounded-lg bg-black/20 border border-white/10 text-sm"
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs opacity-70">URL Foto Profil (Kanan Atas)</label>
              <input
                type="text"
                value={avatarUrl}
                onChange={(e) => {
                  setAvatarUrl(e.target.value);
                  localStorage.setItem('bumiayu_avatar', e.target.value);
                }}
                placeholder="https://..."
                className="w-full px-3 py-2 rounded-lg bg-black/20 border border-white/10 text-sm"
              />
            </div>

            <div className="pt-2">
              <button
                onClick={() => {
                  setUserSettingsOpen(false);
                  setGuideOpen(true);
                }}
                className="w-full py-2 rounded-lg bg-white/10 hover:bg-white/20 text-xs font-semibold"
              >
                Ulangi Panduan (Tutorial)
              </button>
            </div>

            {/* Hidden Admin Access inside About Section */}
            <div className="pt-3 border-t border-white/10">
              <button
                onClick={() => setShowAdminLogin((s) => !s)}
                className="text-xs opacity-50 hover:opacity-100 underline"
              >
                Tentang Aplikasi Bumiayu Hall v{systemInfo?.version ?? '0.3.00'}
              </button>

              {showAdminLogin && (
                <div className="mt-3 p-3 rounded-xl bg-black/30 border border-white/10 space-y-2">
                  <div className="text-xs font-semibold">Masuk Panel Admin</div>
                  <input
                    type="password"
                    value={adminPassInput}
                    onChange={(e) => setAdminPassInput(e.target.value)}
                    placeholder="Masukkan Sandi Admin..."
                    className="w-full px-3 py-1.5 rounded bg-black/40 border border-white/15 text-xs"
                  />
                  {authError && <div className="text-[11px] text-red-400">{authError}</div>}
                  <button
                    onClick={handleAdminLogin}
                    className="w-full py-1.5 rounded bg-sky-600 hover:bg-sky-500 text-white text-xs font-semibold"
                  >
                    Login Admin
                  </button>
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      <OnboardingGuide open={guideOpen} onClose={() => setGuideOpen(false)} />

      {config && isAdmin && (
        <SettingsModal
          open={settingsOpen}
          onClose={() => setSettingsOpen(false)}
          config={config}
          systemInfo={systemInfo}
          mastermindStatus={mastermindStatus}
          adminToken={adminToken || undefined}
          onSaveConfig={handleSaveConfig}
          onReplayGuide={() => setGuideOpen(true)}
          onSwitchToUserMode={switchToUserMode}
          onSelectTheme={(preset) => {
            setThemePreset(preset);
            localStorage.setItem('bumiayu_preset', preset);
          }}
        />
      )}
    </div>
  );
}
