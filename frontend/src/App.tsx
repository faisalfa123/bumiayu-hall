import { useEffect, useState } from 'react';
import { Box, Gauge, LayoutGrid, Search, Settings, User, Wifi } from 'lucide-react';
import {
  AppConfig,
  DashboardTile,
  MobileDashboardResponse,
  MobilePerformanceResponse,
  SystemInfo,
} from './types';
import { AppTileCard } from './components/AppTileCard';
import { OnboardingGuide } from './components/OnboardingGuide';
import { Office3DView } from './components/Office3DView';
import { SettingsTab } from './components/SettingsTab';

type BottomTab = 'home' | 'perf' | 'space3d' | 'settings';

const THEME_ACCENT: Record<string, string> = {
  slate: '#38bdf8',
  matcha: '#34d399',
  teak: '#f59e0b',
  hokkaido: '#0284c7',
};

export default function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [dashboard, setDashboard] = useState<MobileDashboardResponse | null>(null);
  const [perf, setPerf] = useState<MobilePerformanceResponse | null>(null);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);

  const [adminToken, setAdminToken] = useState<string | null>(() =>
    localStorage.getItem('bumiayu_admin_token')
  );
  const [userName, setUserName] = useState(() => localStorage.getItem('bumiayu_user_name') || 'kuro');
  const [avatarUrl, setAvatarUrl] = useState(() => localStorage.getItem('bumiayu_avatar') || '');
  const [themePreset, setThemePreset] = useState(() => localStorage.getItem('bumiayu_preset') || 'slate');
  const [now, setNow] = useState(() => new Date());

  const [activeTab, setActiveTab] = useState<BottomTab>('home');
  const [serviceStates, setServiceStates] = useState<Record<string, boolean>>({});
  const [guideOpen, setGuideOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [iconCacheBust, setIconCacheBust] = useState<number>(0);

  // Inline root confirmation inside Performa tab
  const [perfAction, setPerfAction] = useState<string | null>(null);
  const [perfRootPwd, setPerfRootPwd] = useState('');
  const [perfMsg, setPerfMsg] = useState('');

  const isAdmin = Boolean(adminToken);

  const loadData = () => {
    Promise.all([
      fetch('/api/config').then((r) => r.json()),
      fetch('/api/system-info').then((r) => r.json()),
      fetch('/api/v1/mobile/dashboard').then((r) => r.json()),
      fetch('/api/v1/mobile/performance').then((r) => r.json()),
    ])
      .then(([cfg, sys, dash, pf]) => {
        setConfig(cfg);
        setSystemInfo(sys);
        setDashboard(dash);
        setPerf(pf);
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
      fetch('/api/v1/mobile/dashboard')
        .then((r) => r.json())
        .then(setDashboard)
        .catch(() => {});
      fetch('/api/v1/mobile/performance')
        .then((r) => r.json())
        .then(setPerf)
        .catch(() => {});
    }, 10000);
    return () => clearInterval(timer);
  }, []);

  const handleSaveConfig = async (newCfg: AppConfig) => {
    const res = await fetch('/api/config', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(newCfg),
    });
    if (res.ok) {
      setConfig(newCfg);
      loadData();
    }
  };

  const handleSyncServerApps = async () => {
    const res = await fetch('/api/discover/sync', { method: 'POST' });
    if (res.ok) {
      const updated = await res.json();
      setConfig(updated);
      setIconCacheBust(Date.now());
      loadData();
    }
  };

  const handleAdminLogin = async (password: string): Promise<string | null> => {
    const res = await fetch('/api/auth/admin', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password }),
    });
    const data = await res.json();
    if (res.ok && data.admin_token) {
      localStorage.setItem('bumiayu_admin_token', data.admin_token);
      setAdminToken(data.admin_token);
      return null;
    }
    return data.error || 'Sandi Admin salah';
  };

  const handleLockAdmin = () => {
    localStorage.removeItem('bumiayu_admin_token');
    setAdminToken(null);
  };

  const toggleService = async (slug: string, enable: boolean) => {
    if (!adminToken) return;
    await fetch('/api/service/toggle', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ slug, enable, admin_token: adminToken }),
    });
  };

  const handleServerAction = async (action: string, rootPassword: string): Promise<boolean> => {
    const res = await fetch('/api/server/action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action, root_password: rootPassword }),
    });
    return res.ok;
  };

  const tiles: DashboardTile[] = dashboard?.application_tiles ?? config?.tiles ?? [];
  const filteredTiles = tiles.filter(
    (t) =>
      t.name.toLowerCase().includes(query.toLowerCase()) ||
      t.category.toLowerCase().includes(query.toLowerCase())
  );

  const isLight = themePreset === 'hokkaido';
  const bgClass =
    themePreset === 'matcha'
      ? 'bg-[#0c1712] text-emerald-50'
      : themePreset === 'teak'
      ? 'bg-[#17110c] text-amber-50'
      : isLight
      ? 'bg-slate-100 text-slate-900'
      : 'bg-[#0b0d11] text-slate-100';

  const cardClass = isLight
    ? 'bg-white border-slate-200/90 shadow-sm'
    : 'bg-[#151820] border-white/10';

  const accentHex = THEME_ACCENT[themePreset] || '#38bdf8';
  const capsule = dashboard?.system_capsule;
  const hostDisplay = capsule?.hostname || perf?.hostname || 'DietPi';
  const ipDisplay = capsule?.tailscale_ip || capsule?.lan_ip || systemInfo?.tailscale_ip || systemInfo?.lan_ip || window.location.hostname;

  return (
    <div className={`min-h-screen ${bgClass} px-4 pt-4 pb-24 max-w-md mx-auto transition-colors`}>
      {/* Balanced Top Bar */}
      <header id="topbar-area" className="flex items-center justify-between gap-3 pb-4">
        <div className="flex items-center gap-3 min-w-0">
          <img
            src="/favicon.svg"
            alt="Bumiayu Hall"
            className="w-9 h-9 rounded-xl shrink-0 shadow-sm"
          />
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h1 className="text-sm font-bold tracking-tight truncate">
                {config?.title ?? 'Bumiayu Hall'}
              </h1>
              {isAdmin && (
                <span className="text-[9px] px-1.5 py-0.5 rounded bg-emerald-500/20 text-emerald-400 font-semibold">
                  ADMIN
                </span>
              )}
            </div>
            <div className="flex items-center gap-1.5 text-[11px] opacity-60 truncate">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 shrink-0" />
              <span className="truncate">
                {userName} · {hostDisplay} · {ipDisplay}
              </span>
            </div>
          </div>
        </div>

        <button
          onClick={() => setActiveTab('settings')}
          className={`w-9 h-9 rounded-full overflow-hidden border flex items-center justify-center shrink-0 active:scale-95 transition ${
            isAdmin ? 'border-emerald-400/70' : 'border-white/15'
          } bg-white/5`}
          aria-label="Profil & Pengaturan"
        >
          {avatarUrl ? (
            <img src={avatarUrl} alt="Avatar" className="w-full h-full object-cover" />
          ) : (
            <User className="w-4 h-4 opacity-80" />
          )}
        </button>
      </header>

      {activeTab === 'home' && (
        <div className="space-y-4">
          {/* System Status Capsule Bar */}
          <div id="capsule-bar-area" className="flex overflow-x-auto space-x-2.5 scrollbar-none pb-1">
            <div className={`rounded-xl p-3 border min-w-[144px] shrink-0 ${cardClass}`}>
              <div className="text-[10px] uppercase tracking-wider opacity-55">CPU</div>
              <div className="flex items-baseline justify-between mt-1">
                <span className="text-base font-bold font-mono">
                  {capsule ? `${capsule.cpu_percent.toFixed(0)}%` : '--%'}
                </span>
                <span className="text-[11px] text-amber-400 font-mono">
                  {capsule?.cpu_temp_c ? `${capsule.cpu_temp_c.toFixed(1)}°C` : 'N/A'}
                </span>
              </div>
            </div>

            <div className={`rounded-xl p-3 border min-w-[152px] shrink-0 ${cardClass}`}>
              <div className="flex justify-between text-[10px] opacity-55 mb-1.5">
                <span>RAM</span>
                <span className="font-mono">{capsule ? `${capsule.ram_used_mb} MB` : '--'}</span>
              </div>
              <div className="h-1 rounded-full bg-white/10 overflow-hidden">
                <div
                  className="h-full bg-emerald-400 transition-all duration-300"
                  style={{ width: `${Math.min(100, capsule?.ram_percent ?? 0)}%` }}
                />
              </div>
              <div className="text-[10px] opacity-50 mt-1 font-mono">
                {capsule ? `dari ${capsule.ram_total_mb} MB` : '-'}
              </div>
            </div>

            <div className={`rounded-xl p-3 border min-w-[152px] shrink-0 ${cardClass}`}>
              <div className="flex items-center justify-between text-[10px] opacity-55">
                <span className="flex items-center gap-1">
                  <Wifi className="w-3 h-3" /> Net
                </span>
                <span
                  className={`px-1.5 py-0.5 rounded text-[9px] font-semibold ${
                    capsule?.tailscale_ip ? 'bg-emerald-500/20 text-emerald-400' : 'bg-white/10 opacity-70'
                  }`}
                >
                  {capsule?.tailscale_ip ? 'Tailscale' : 'LAN'}
                </span>
              </div>
              <div className="text-xs font-mono font-semibold mt-1.5 truncate">{hostDisplay}</div>
            </div>

            <div className={`rounded-xl p-3 border min-w-[136px] shrink-0 ${cardClass}`}>
              <div className="text-base font-bold font-mono leading-tight">
                {now.toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' })}
              </div>
              <div className="text-[10px] opacity-55 mt-0.5">
                {now.toLocaleDateString('id-ID', { weekday: 'short', day: 'numeric', month: 'short' })}
              </div>
            </div>
          </div>

          {/* Search Bar */}
          <div className={`flex items-center gap-2 px-3.5 py-2.5 rounded-xl border ${cardClass}`}>
            <Search className="w-4 h-4 opacity-45" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Cari aplikasi..."
              className="bg-transparent text-sm w-full focus:outline-none"
            />
          </div>

          {/* App Grid */}
          <div id="app-grid-area" className="space-y-2.5">
            <div className="flex items-center justify-between text-xs font-semibold opacity-65">
              <span>Aplikasi ({filteredTiles.length})</span>
            </div>

            {filteredTiles.length === 0 ? (
              <div className={`rounded-2xl border p-6 text-center space-y-3 ${cardClass}`}>
                <div className="text-sm font-semibold">Belum ada aplikasi tersambung</div>
                <p className="text-xs opacity-60 leading-relaxed">
                  Bumiayu Hall hanya menampilkan aplikasi nyata yang berjalan di server Anda. Buka
                  Pengaturan untuk menyinkronkan layanan dari Mastermind atau server lokal.
                </p>
                <button
                  onClick={() => setActiveTab('settings')}
                  className="px-4 py-2 rounded-xl text-xs font-semibold text-white active:scale-95 transition"
                  style={{ backgroundColor: accentHex }}
                >
                  Buka Pengaturan & Sinkronkan
                </button>
              </div>
            ) : (
              <div className="grid grid-cols-2 gap-3">
                {filteredTiles.map((tile) => (
                  <AppTileCard
                    key={tile.id}
                    tile={tile}
                    isAdmin={isAdmin}
                    isEnabled={serviceStates[tile.slug] ?? tile.status !== 'Down'}
                    cardClass={cardClass}
                    accentHex={accentHex}
                    iconCacheBust={iconCacheBust}
                    onToggleService={(slug, next) => {
                      setServiceStates((prev) => ({ ...prev, [slug]: next }));
                      toggleService(slug, next);
                    }}
                  />
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {activeTab === 'perf' && (
        <div id="perf-content-area" className="space-y-3 animate-fade-up">
          <h2 className="text-base font-bold">Performa Server</h2>

          {perfMsg && (
            <div className="px-3 py-2 rounded-xl bg-sky-500/15 border border-sky-500/30 text-xs text-sky-300">
              {perfMsg}
            </div>
          )}

          <div className="grid grid-cols-1 gap-3">
            {/* Storage */}
            <div className={`p-4 rounded-2xl border space-y-2.5 ${cardClass}`}>
              <div className="text-xs font-semibold opacity-70">Storage (Root & Eksternal)</div>
              {perf?.disks?.map((d) => {
                const pct = d.total_gb > 0 ? (d.used_gb / d.total_gb) * 100 : 0;
                return (
                  <div key={d.mount} className="space-y-1">
                    <div className="flex justify-between text-[11px] font-mono">
                      <span>{d.mount}</span>
                      <span>
                        {d.used_gb.toFixed(1)} / {d.total_gb.toFixed(0)} GB ({pct.toFixed(0)}%)
                      </span>
                    </div>
                    <div className="h-1.5 rounded-full bg-white/10 overflow-hidden">
                      <div className="h-full bg-sky-400" style={{ width: `${Math.min(100, pct)}%` }} />
                    </div>
                  </div>
                );
              })}
            </div>

            {/* Top 3 Processes */}
            <div className={`p-4 rounded-2xl border space-y-2 ${cardClass}`}>
              <div className="text-xs font-semibold opacity-70">Top 3 Processes</div>
              {perf?.top_processes?.map((p, idx) => (
                <div
                  key={`${p.name}-${idx}`}
                  className="flex items-center justify-between text-xs py-1 border-b border-white/5 last:border-0"
                >
                  <span className="font-mono truncate max-w-[170px]">{p.name}</span>
                  <span className="font-mono text-[11px] opacity-70">
                    {p.memory_mb} MB · {p.cpu_percent.toFixed(1)}%
                  </span>
                </div>
              ))}
            </div>

            {/* Uptime & OS */}
            <div className={`p-4 rounded-2xl border flex items-center justify-between ${cardClass}`}>
              <div>
                <div className="text-xs font-semibold opacity-70">System Uptime & OS</div>
                <div className="text-sm font-bold mt-1">{perf?.os_name ?? 'DietPi / Linux'}</div>
                <div className="text-[11px] opacity-60 font-mono">Hostname: {perf?.hostname ?? '-'}</div>
              </div>
              <div className="text-right">
                <div className="text-lg font-bold font-mono text-emerald-400">
                  {perf?.uptime_hours ?? 0}j
                </div>
                <div className="text-[10px] opacity-55">Uptime</div>
              </div>
            </div>
          </div>

          {isAdmin && (
            <div className={`p-4 rounded-2xl border space-y-2.5 ${cardClass}`}>
              <div className="text-xs font-semibold opacity-70">Kontrol Power Server (Sandi Root)</div>
              <div className="grid grid-cols-3 gap-2">
                <button
                  onClick={() => setPerfAction('start-services')}
                  className="py-2 rounded-xl bg-emerald-600/80 text-white text-xs font-semibold active:scale-95"
                >
                  Start
                </button>
                <button
                  onClick={() => setPerfAction('reboot')}
                  className="py-2 rounded-xl bg-amber-600/80 text-white text-xs font-semibold active:scale-95"
                >
                  Restart
                </button>
                <button
                  onClick={() => setPerfAction('poweroff')}
                  className="py-2 rounded-xl bg-red-600/80 text-white text-xs font-semibold active:scale-95"
                >
                  Poweroff
                </button>
              </div>
              {perfAction && (
                <div className="pt-2 space-y-2">
                  <input
                    type="password"
                    value={perfRootPwd}
                    onChange={(e) => setPerfRootPwd(e.target.value)}
                    placeholder={`Sandi Root untuk "${perfAction}"...`}
                    className="w-full px-3 py-1.5 rounded-xl bg-black/30 border border-white/15 text-xs"
                  />
                  <div className="flex gap-2">
                    <button
                      onClick={async () => {
                        const ok = await handleServerAction(perfAction, perfRootPwd);
                        setPerfMsg(ok ? `Aksi "${perfAction}" berhasil dikirim.` : 'Sandi Root salah.');
                        setPerfAction(null);
                        setPerfRootPwd('');
                      }}
                      className="flex-1 py-1.5 rounded-lg bg-amber-600 text-white text-xs font-semibold"
                    >
                      Konfirmasi
                    </button>
                    <button
                      onClick={() => {
                        setPerfAction(null);
                        setPerfRootPwd('');
                      }}
                      className="px-3 py-1.5 rounded-lg bg-white/10 text-xs"
                    >
                      Batal
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {activeTab === 'space3d' && (
        <Office3DView cardClass={cardClass} accentTextClass="text-sky-400" />
      )}

      {activeTab === 'settings' && config && (
        <SettingsTab
          config={config}
          systemInfo={systemInfo}
          mastermindStatus={dashboard?.mastermind ?? null}
          adminToken={adminToken}
          isAdmin={isAdmin}
          cardClass={cardClass}
          userName={userName}
          avatarUrl={avatarUrl}
          themePreset={themePreset}
          iconCacheBust={iconCacheBust}
          accentHex={accentHex}
          onIconsRefreshed={() => setIconCacheBust(Date.now())}
          onChangeUserName={(name) => {
            setUserName(name);
            localStorage.setItem('bumiayu_user_name', name);
          }}
          onChangeAvatarUrl={(url) => {
            setAvatarUrl(url);
            localStorage.setItem('bumiayu_avatar', url);
          }}
          onSelectTheme={(preset) => {
            setThemePreset(preset);
            localStorage.setItem('bumiayu_preset', preset);
          }}
          onSaveConfig={handleSaveConfig}
          onSyncServerApps={handleSyncServerApps}
          onReplayGuide={() => setGuideOpen(true)}
          onAdminLogin={handleAdminLogin}
          onLockAdmin={handleLockAdmin}
          onServerAction={handleServerAction}
        />
      )}

      {/* Permanent Navigation Bar (Visible on Mobile & Desktop) */}
      <nav
        className={`fixed bottom-0 inset-x-0 sm:bottom-4 sm:inset-x-auto sm:left-1/2 sm:-translate-x-1/2 sm:w-full sm:max-w-md sm:rounded-2xl z-30 border-t sm:border ${
          isLight ? 'bg-white/95 border-slate-200' : 'bg-[#12141a]/95 border-white/10'
        } backdrop-blur-md pb-[env(safe-area-inset-bottom)] sm:pb-0 shadow-lg`}
      >
        <div className="max-w-md mx-auto flex items-center justify-around h-14 px-2">
          <button
            onClick={() => setActiveTab('home')}
            className={`flex flex-col items-center gap-0.5 text-[10px] transition ${
              activeTab === 'home' ? 'text-sky-400 font-semibold' : 'opacity-60'
            }`}
          >
            <LayoutGrid className="w-5 h-5" />
            <span>Home</span>
          </button>

          <button
            onClick={() => setActiveTab('perf')}
            className={`flex flex-col items-center gap-0.5 text-[10px] transition ${
              activeTab === 'perf' ? 'text-sky-400 font-semibold' : 'opacity-60'
            }`}
          >
            <Gauge className="w-5 h-5" />
            <span>Performa</span>
          </button>

          <button
            onClick={() => setActiveTab('space3d')}
            className={`relative flex flex-col items-center gap-0.5 text-[10px] transition ${
              activeTab === 'space3d' ? 'text-sky-400 font-semibold' : 'opacity-60'
            }`}
          >
            <Box className="w-5 h-5" />
            <span>3D · Soon</span>
          </button>

          <button
            onClick={() => setActiveTab('settings')}
            className={`flex flex-col items-center gap-0.5 text-[10px] transition ${
              activeTab === 'settings' ? 'text-sky-400 font-semibold' : 'opacity-60'
            }`}
          >
            <Settings className="w-5 h-5" />
            <span>Pengaturan</span>
          </button>
        </div>
      </nav>

      <OnboardingGuide
        open={guideOpen}
        onClose={() => setGuideOpen(false)}
        onNavigateTab={setActiveTab}
      />
    </div>
  );
}
