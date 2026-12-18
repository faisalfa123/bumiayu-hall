import { useCallback, useEffect, useState } from 'react';
import {
  AppConfig,
  DashboardTile,
  MobileDashboardResponse,
  MobilePerformanceResponse,
  SystemInfo,
} from './types';
import { BottomNav } from './components/BottomNav';
import { HomeTab } from './components/HomeTab';
import { OnboardingGuide } from './components/OnboardingGuide';
import { PerformaTab } from './components/PerformaTab';
import { SettingsTab } from './components/SettingsTab';
import { BottomTab, TopHeader } from './components/TopHeader';
import { Topology3DTab } from './components/Topology3DTab';

export default function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [dashboard, setDashboard] = useState<MobileDashboardResponse | null>(null);
  const [perf, setPerf] = useState<MobilePerformanceResponse | null>(null);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);

  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [adminToken, setAdminToken] = useState<string | null>(() =>
    localStorage.getItem('bumiayu_admin_token')
  );
  const [userName, setUserName] = useState(
    () => localStorage.getItem('bumiayu_user_name') || 'kuro'
  );
  const [avatarUrl, setAvatarUrl] = useState(
    () => localStorage.getItem('bumiayu_avatar') || ''
  );

  const [isDark, setIsDark] = useState(() =>
    document.documentElement.classList.contains('dark')
  );
  const [liteMode, setLiteMode] = useState(
    () => localStorage.getItem('bumiayu-lite-mode') === 'true'
  );
  const [autoRefresh, setAutoRefresh] = useState(
    () => localStorage.getItem('bumiayu-auto-refresh') !== 'false'
  );

  const [activeTab, setActiveTab] = useState<BottomTab>('home');
  const [serviceStates, setServiceStates] = useState<Record<string, boolean>>({});
  const [guideOpen, setGuideOpen] = useState(false);
  const [iconCacheBust, setIconCacheBust] = useState<number>(0);

  const isAdmin = Boolean(adminToken);

  const toggleTheme = useCallback(() => {
    setIsDark((prev) => {
      const next = !prev;
      document.documentElement.classList.toggle('dark', next);
      try {
        localStorage.setItem('bumiayu-theme', next ? 'dark' : 'light');
      } catch {}
      const tc = document.querySelector('meta[name="theme-color"]');
      if (tc) {
        tc.setAttribute('content', next ? '#0E1511' : '#F4FBF4');
      }
      return next;
    });
  }, []);

  const toggleLiteMode = useCallback(() => {
    setLiteMode((prev) => {
      const next = !prev;
      document.documentElement.classList.toggle('lite-mode', next);
      try {
        localStorage.setItem('bumiayu-lite-mode', next ? 'true' : 'false');
      } catch {}
      return next;
    });
  }, []);

  const toggleAutoRefresh = useCallback(() => {
    setAutoRefresh((prev) => {
      const next = !prev;
      try {
        localStorage.setItem('bumiayu-auto-refresh', next ? 'true' : 'false');
      } catch {}
      return next;
    });
  }, []);

  const loadData = useCallback(async () => {
    try {
      const [cfgRes, sysRes, dashRes, perfRes] = await Promise.all([
        fetch('/api/config'),
        fetch('/api/system-info'),
        fetch('/api/v1/mobile/dashboard'),
        fetch('/api/v1/mobile/performance'),
      ]);

      if (!cfgRes.ok || !dashRes.ok) {
        throw new Error(`Server merespon HTTP ${!cfgRes.ok ? cfgRes.status : dashRes.status}`);
      }

      const [cfg, sys, dash, pf] = await Promise.all([
        cfgRes.json(),
        sysRes.ok ? sysRes.json() : Promise.resolve(null),
        dashRes.json(),
        perfRes.ok ? perfRes.json() : Promise.resolve(null),
      ]);

      setConfig(cfg);
      if (sys) setSystemInfo(sys);
      setDashboard(dash);
      if (pf) setPerf(pf);
      setLoadError(null);

      if (!localStorage.getItem('bumiayu_hall_onboarded')) {
        setGuideOpen(true);
      }
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : 'Gagal menghubungi server Bumiayu Hall.');
    } finally {
      setLoading(false);
    }
  }, []);

  const refreshTelemetryOnly = useCallback(async () => {
    try {
      const [dashRes, perfRes] = await Promise.all([
        fetch('/api/v1/mobile/dashboard'),
        fetch('/api/v1/mobile/performance'),
      ]);
      if (dashRes.ok) {
        setDashboard(await dashRes.json());
        setLoadError(null);
      }
      if (perfRes.ok) {
        setPerf(await perfRes.json());
      }
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : 'Koneksi telemetri terputus.');
    }
  }, []);

  useEffect(() => {
    loadData();
  }, [loadData]);

  useEffect(() => {
    if (!autoRefresh) return;
    const timer = setInterval(refreshTelemetryOnly, 10000);
    return () => clearInterval(timer);
  }, [autoRefresh, refreshTelemetryOnly]);

  const handleSaveConfig = async (
    newCfg: AppConfig,
    tokenOverride?: string | null
  ): Promise<boolean> => {
    const token = tokenOverride !== undefined ? tokenOverride : adminToken;
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (token) {
      headers['X-Admin-Token'] = token;
    }
    const res = await fetch('/api/config', {
      method: 'PUT',
      headers,
      body: JSON.stringify(newCfg),
    });
    if (res.ok) {
      setConfig(newCfg);
      await loadData();
      return true;
    }
    return false;
  };

  const handleSyncServerApps = async () => {
    const res = await fetch('/api/discover/sync', { method: 'POST' });
    if (res.ok) {
      const updated = await res.json();
      setConfig(updated);
      setIconCacheBust(Date.now());
      await loadData();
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
    setServiceStates((prev) => ({ ...prev, [slug]: enable }));
    await fetch('/api/service/toggle', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Admin-Token': adminToken,
      },
      body: JSON.stringify({ slug, enable, admin_token: adminToken }),
    });
    await refreshTelemetryOnly();
  };

  const tiles: DashboardTile[] = dashboard?.application_tiles ?? config?.tiles ?? [];
  const capsule = dashboard?.system_capsule;
  const hostDisplay = capsule?.hostname || perf?.hostname || 'Server';
  const ipDisplay =
    capsule?.tailscale_ip ||
    capsule?.lan_ip ||
    systemInfo?.tailscale_ip ||
    systemInfo?.lan_ip ||
    window.location.hostname;
  const activeReverseProxy = config?.reverse_proxy ?? dashboard?.reverse_proxy ?? null;

  return (
    <div className="min-h-screen w-full max-w-md md:max-w-2xl mx-auto flex flex-col px-page-margin pt-page-margin pb-bottom-clearance gap-section-gap">
      <TopHeader
        title={config?.title ?? 'Bumiayu Hall'}
        userName={userName}
        avatarUrl={avatarUrl}
        hostDisplay={hostDisplay}
        ipDisplay={ipDisplay}
        isAdmin={isAdmin}
        isDark={isDark}
        isOnline={!loadError}
        activeTab={activeTab}
        onToggleTheme={toggleTheme}
        onOpenSettings={() => setActiveTab('settings')}
      />

      {activeTab === 'home' && (
        <HomeTab
          userName={userName}
          tiles={tiles}
          capsule={capsule}
          reverseProxy={activeReverseProxy}
          isAdmin={isAdmin}
          serviceStates={serviceStates}
          iconCacheBust={iconCacheBust}
          loading={loading}
          loadError={loadError}
          onRetry={loadData}
          onToggleService={toggleService}
          onOpenSettings={() => setActiveTab('settings')}
        />
      )}

      {activeTab === 'perf' && (
        <PerformaTab
          perf={perf}
          capsule={capsule}
          loading={loading}
          loadError={loadError}
          onRefresh={refreshTelemetryOnly}
        />
      )}

      {activeTab === 'space3d' && config && (
        <Topology3DTab
          config={config}
          tiles={tiles}
          capsule={capsule}
          systemInfo={systemInfo}
          mastermindStatus={dashboard?.mastermind ?? null}
          osName={perf?.os_name}
          liteMode={liteMode}
          onSaveConfig={async (nextCfg) => {
            await handleSaveConfig(nextCfg);
          }}
        />
      )}

      {activeTab === 'settings' && (
        config ? (
          <SettingsTab
            config={config}
            capsule={capsule}
            systemInfo={systemInfo}
            mastermindStatus={dashboard?.mastermind ?? null}
            adminToken={adminToken}
            isAdmin={isAdmin}
            userName={userName}
            avatarUrl={avatarUrl}
            isDark={isDark}
            liteMode={liteMode}
            autoRefresh={autoRefresh}
            iconCacheBust={iconCacheBust}
            onToggleTheme={toggleTheme}
            onToggleLiteMode={toggleLiteMode}
            onToggleAutoRefresh={toggleAutoRefresh}
            onChangeUserName={(name) => {
              setUserName(name);
              localStorage.setItem('bumiayu_user_name', name);
            }}
            onChangeAvatarUrl={(url) => {
              setAvatarUrl(url);
              localStorage.setItem('bumiayu_avatar', url);
            }}
            onSaveConfig={handleSaveConfig}
            onSyncServerApps={handleSyncServerApps}
            onIconsRefreshed={() => setIconCacheBust(Date.now())}
            onReloadAll={loadData}
            onReplayGuide={() => setGuideOpen(true)}
            onAdminLogin={handleAdminLogin}
            onLockAdmin={handleLockAdmin}
          />
        ) : (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-xl text-center space-y-md">
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {loadError ? `Gagal memuat konfigurasi: ${loadError}` : 'Memuat konfigurasi server...'}
            </p>
            {loadError && (
              <button
                type="button"
                onClick={loadData}
                className="cel-card min-h-[40px] px-lg py-1.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Coba Lagi
              </button>
            )}
          </div>
        )
      )}

      <BottomNav activeTab={activeTab} onSelectTab={setActiveTab} />

      <OnboardingGuide
        open={guideOpen}
        onClose={() => setGuideOpen(false)}
        onNavigateTab={setActiveTab}
      />
    </div>
  );
}
