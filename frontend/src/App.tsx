import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { X } from 'lucide-react';
import {
  AppConfig,
  AppLaunchCard,
  CatalogResponse,
  DashboardTile,
  JobEvent,
  MobileDashboardResponse,
  MobilePerformanceResponse,
  OfficeSession,
  SystemInfo,
} from './types';
import { ActiveAppsDock } from './components/ActiveAppsDock';
import { AlertBanner, computeServerAlerts } from './components/AlertBanner';
import { BottomNav } from './components/BottomNav';
import { CatalogTab } from './components/CatalogTab';
import { ChatOverlay } from './components/ChatOverlay';
import { HomeTab } from './components/HomeTab';
import { OfficeWorkspace } from './components/OfficeWorkspace';
import { OnboardingGuide } from './components/OnboardingGuide';
import { PerformaTab } from './components/PerformaTab';
import { SettingsTab } from './components/SettingsTab';
import { BottomTab, TopHeader } from './components/TopHeader';
import { resolveAppUrl } from './utils/urlResolver';

export default function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [dashboard, setDashboard] = useState<MobileDashboardResponse | null>(null);
  const [perf, setPerf] = useState<MobilePerformanceResponse | null>(null);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);

  const [catalog, setCatalog] = useState<CatalogResponse | null>(null);
  const [catalogLoading, setCatalogLoading] = useState(true);
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const [jobLogs, setJobLogs] = useState<JobEvent[]>([]);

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
  const [chatOpen, setChatOpen] = useState(false);
  const [iconCacheBust, setIconCacheBust] = useState<number>(0);

  // Mode Kantor Keep-Alive Pool
  const [officeSessions, setOfficeSessions] = useState<OfficeSession[]>([]);
  const [focusedOfficeSlug, setFocusedOfficeSlug] = useState<string | null>(null);
  const [pendingEvictTile, setPendingEvictTile] = useState<DashboardTile | null>(null);
  const [hintGloballyDismissed, setHintGloballyDismissed] = useState(
    () => localStorage.getItem('bumiayu_office_hint_dismissed') === 'true'
  );
  const [dismissedAlerts, setDismissedAlerts] = useState<string[]>(() => {
    try {
      const raw = sessionStorage.getItem('bumiayu_dismissed_alerts');
      return raw ? JSON.parse(raw) : [];
    } catch {
      return [];
    }
  });
  const shortcutHandledRef = useRef(false);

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
      const sb = document.getElementById('apple-status-bar-style');
      if (sb) {
        sb.setAttribute('content', next ? 'black-translucent' : 'default');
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

  const loadCatalog = useCallback(async () => {
    try {
      const res = await fetch('/api/v2/catalog');
      if (!res.ok) {
        throw new Error(`HTTP ${res.status}`);
      }
      const data: CatalogResponse = await res.json();
      setCatalog(data);
      if (data.recent_jobs && data.recent_jobs.length > 0) {
        setJobLogs((prev) => (prev.length === 0 ? data.recent_jobs : prev));
      }
      setCatalogError(null);
    } catch (err) {
      setCatalogError(err instanceof Error ? err.message : 'Gagal memuat katalog.');
    } finally {
      setCatalogLoading(false);
    }
  }, []);

  const syncCatalog = useCallback(async () => {
    const res = await fetch('/api/v2/catalog/sync', { method: 'POST' });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    const data: CatalogResponse = await res.json();
    setCatalog(data);
    setCatalogError(null);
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
    loadCatalog();
  }, [loadData, loadCatalog]);

  useEffect(() => {
    if (!autoRefresh) return;
    const timer = setInterval(refreshTelemetryOnly, 10000);
    return () => clearInterval(timer);
  }, [autoRefresh, refreshTelemetryOnly]);

  // Real-time SSE listener for install/update/self-update progress jobs
  useEffect(() => {
    if (typeof EventSource === 'undefined') return;
    const es = new EventSource('/api/v1/events');
    const onJob = (ev: MessageEvent) => {
      try {
        const parsed: JobEvent = JSON.parse(ev.data);
        setJobLogs((prev) => [...prev.slice(-79), parsed]);
        if (parsed.done) {
          loadCatalog();
          loadData();
        }
      } catch {}
    };
    es.addEventListener('job', onJob as EventListener);
    return () => {
      es.removeEventListener('job', onJob as EventListener);
      es.close();
    };
  }, [loadCatalog, loadData]);

  // Escape closes Eviction Confirmation dialog
  useEffect(() => {
    if (!pendingEvictTile) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setPendingEvictTile(null);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [pendingEvictTile]);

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
      await loadCatalog();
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
    await loadCatalog();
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
  const defaultOpenMode =
    config?.office?.default_open_mode ?? dashboard?.office?.default_open_mode ?? 'office';
  const maxOfficeSessions = liteMode
    ? config?.office?.max_active_lite ?? dashboard?.office?.max_active_lite ?? 2
    : config?.office?.max_active_normal ?? dashboard?.office?.max_active_normal ?? 3;

  const createOfficeSession = (tile: DashboardTile): OfficeSession => {
    const resolved = resolveAppUrl(tile, activeReverseProxy);
    const mixedContent =
      typeof window !== 'undefined' &&
      window.location.protocol === 'https:' &&
      resolved.href.startsWith('http://');
    const now = Date.now();
    return {
      slug: tile.slug,
      tile,
      url: resolved.href,
      modeLabel:
        resolved.mode === 'subdomain'
          ? 'Subdomain'
          : resolved.mode === 'custom'
          ? 'URL Kustom'
          : 'Direct Port',
      openedAt: now,
      lastFocusedAt: now,
      mixedContent,
      hintDismissed: false,
    };
  };

  const handleOpenApp = (tile: DashboardTile, forceReload = false) => {
    const resolved = resolveAppUrl(tile, activeReverseProxy);
    const effectiveMode = tile.open_mode || defaultOpenMode || 'office';
    if (effectiveMode === 'new_tab') {
      window.open(resolved.href, '_blank', 'noopener,noreferrer');
      return;
    }

    const exists = officeSessions.some((s) => s.slug === tile.slug);
    if (exists) {
      setOfficeSessions((prev) =>
        prev.map((s) =>
          s.slug === tile.slug
            ? {
                ...s,
                lastFocusedAt: Date.now(),
                reloadNonce: forceReload ? (s.reloadNonce ?? 0) + 1 : s.reloadNonce,
              }
            : s
        )
      );
      setFocusedOfficeSlug(tile.slug);
      return;
    }

    if (officeSessions.length >= maxOfficeSessions) {
      setPendingEvictTile(tile);
      return;
    }

    const session = createOfficeSession(tile);
    setOfficeSessions((prev) => [...prev, session]);
    setFocusedOfficeSlug(tile.slug);
  };

  const handleOpenInstalledBySlug = (slug: string) => {
    const found = tiles.find((t) => t.slug === slug);
    if (found) {
      handleOpenApp(found);
      return;
    }
    const catApp = catalog?.apps.find((a) => a.slug === slug);
    if (catApp) {
      const synthetic: DashboardTile = {
        id: `${catApp.slug}-hall`,
        name: catApp.name,
        slug: catApp.slug,
        target_url: `http://127.0.0.1:${catApp.port}`,
        icon: 'app',
        color: catApp.color,
        size: 'medium',
        category: catApp.category,
        open_mode: catApp.embeddable ? 'office' : 'new_tab',
        managed_by: catApp.managed_by || 'hall',
        status: catApp.running ? 'Live' : 'Stopped',
      };
      handleOpenApp(synthetic);
    }
  };

  const oldestSession = officeSessions.reduce<OfficeSession | null>(
    (acc, cur) => (!acc || cur.lastFocusedAt < acc.lastFocusedAt ? cur : acc),
    null
  );

  const handleConfirmEvictAndOpen = () => {
    if (!pendingEvictTile) return;
    const nextSession = createOfficeSession(pendingEvictTile);
    setOfficeSessions((prev) => {
      const sorted = [...prev].sort((a, b) => a.lastFocusedAt - b.lastFocusedAt);
      const dropSlug = sorted[0]?.slug;
      const kept = prev.filter((s) => s.slug !== dropSlug);
      return [...kept, nextSession];
    });
    setFocusedOfficeSlug(pendingEvictTile.slug);
    setPendingEvictTile(null);
  };

  const handleCloseOfficeSession = (slug: string) => {
    setOfficeSessions((prev) => prev.filter((s) => s.slug !== slug));
    setFocusedOfficeSlug((prev) => (prev === slug ? null : prev));
  };

  const handleRestoreOfficeSession = (slug: string) => {
    setOfficeSessions((prev) =>
      prev.map((s) => (s.slug === slug ? { ...s, lastFocusedAt: Date.now() } : s))
    );
    setFocusedOfficeSlug(slug);
  };

  const handleDismissHintForever = () => {
    setHintGloballyDismissed(true);
    try {
      localStorage.setItem('bumiayu_office_hint_dismissed', 'true');
    } catch {}
  };

  const handleResetOfficeHint = () => {
    setHintGloballyDismissed(false);
    try {
      localStorage.removeItem('bumiayu_office_hint_dismissed');
    } catch {}
  };

  const handleDismissAlert = (id: string) => {
    setDismissedAlerts((prev) => {
      if (prev.includes(id)) return prev;
      const next = [...prev, id];
      try {
        sessionStorage.setItem('bumiayu_dismissed_alerts', JSON.stringify(next));
      } catch {}
      return next;
    });
  };

  const serverAlerts = useMemo(
    () => computeServerAlerts(capsule, perf, tiles),
    [capsule, perf, tiles]
  );
  const visibleAlertCount = serverAlerts.filter(
    (a) => !dismissedAlerts.includes(a.id)
  ).length;

  useEffect(() => {
    if (loading || shortcutHandledRef.current) return;
    const params = new URLSearchParams(window.location.search);
    const tabParam = params.get('tab');
    const openParam = params.get('open');
    if (!tabParam && !openParam) {
      shortcutHandledRef.current = true;
      return;
    }

    if (tabParam && ['home', 'catalog', 'perf', 'settings'].includes(tabParam)) {
      setActiveTab(tabParam as BottomTab);
    }

    if (openParam) {
      const targetTile = tiles.find(
        (t) => t.slug.toLowerCase() === openParam.trim().toLowerCase()
      );
      if (targetTile) {
        setActiveTab('home');
        handleOpenApp(targetTile);
      } else {
        setActiveTab('catalog');
      }
    }

    shortcutHandledRef.current = true;
    try {
      window.history.replaceState({}, '', window.location.pathname);
    } catch {}
  }, [loading, tiles]);

  const dockVisible = officeSessions.length > 0 && focusedOfficeSlug === null;
  const shellHidden = focusedOfficeSlug !== null;

  return (
    <>
      <div
        aria-hidden={shellHidden}
        className={`min-h-screen w-full max-w-md md:max-w-2xl lg:max-w-4xl mx-auto flex flex-col pt-[calc(env(safe-area-inset-top)+16px)] pl-[calc(env(safe-area-inset-left)+16px)] pr-[calc(env(safe-area-inset-right)+16px)] ${
          dockVisible ? 'pb-36' : 'pb-bottom-clearance'
        } gap-section-gap ${shellHidden ? 'invisible pointer-events-none' : ''}`}
      >
        <TopHeader
          title={config?.title ?? 'Bumiayu Hall'}
          userName={userName}
          avatarUrl={avatarUrl}
          hostDisplay={hostDisplay}
          ipDisplay={ipDisplay}
          isAdmin={isAdmin}
          isDark={isDark}
          isOnline={!loadError}
          alertCount={visibleAlertCount}
          activeTab={activeTab}
          onToggleTheme={toggleTheme}
          onOpenSettings={() => setActiveTab('settings')}
        />

        <div key={activeTab} className="animate-ios-tab-enter flex flex-col gap-section-gap">
          {(activeTab === 'home' || activeTab === 'perf') && (
            <AlertBanner
              alerts={serverAlerts}
              dismissedIds={dismissedAlerts}
              onDismiss={handleDismissAlert}
            />
          )}

          {activeTab === 'home' && (
            <HomeTab
              userName={userName}
              tiles={tiles}
              capsule={capsule}
              reverseProxy={activeReverseProxy}
              defaultOpenMode={defaultOpenMode}
              officeSlugs={officeSessions.map((s) => s.slug)}
              focusedOfficeSlug={focusedOfficeSlug}
              isAdmin={isAdmin}
              serviceStates={serviceStates}
              iconCacheBust={iconCacheBust}
              loading={loading}
              loadError={loadError}
              chatAiEnabled={dashboard?.chat_ai_enabled ?? true}
              onRetry={loadData}
              onOpenApp={handleOpenApp}
              onToggleService={toggleService}
              onOpenCatalog={() => setActiveTab('catalog')}
              onOpenSettings={() => setActiveTab('settings')}
              onOpenChat={() => setChatOpen(true)}
            />
          )}

          {activeTab === 'catalog' && (
            <CatalogTab
              catalog={catalog}
              loading={catalogLoading}
              error={catalogError}
              isAdmin={isAdmin}
              adminToken={adminToken}
              jobLogs={jobLogs}
              onRefresh={loadCatalog}
              onSync={syncCatalog}
              onReloadDashboard={loadData}
              onOpenSettingsAdmin={() => setActiveTab('settings')}
              onOpenInstalledApp={handleOpenInstalledBySlug}
            />
          )}

          {activeTab === 'perf' && (
            <PerformaTab
              perf={perf}
              capsule={capsule}
              tiles={tiles}
              reverseProxy={activeReverseProxy}
              systemInfo={systemInfo}
              loading={loading}
              loadError={loadError}
              onRefresh={refreshTelemetryOnly}
            />
          )}

          {activeTab === 'settings' && (
            config ? (
              <SettingsTab
                config={config}
                capsule={capsule}
                systemInfo={systemInfo}
                mastermindStatus={dashboard?.mastermind ?? null}
                aiBindMode={dashboard?.ai_bind_mode}
                adminToken={adminToken}
                jobLogs={jobLogs}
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
                onReplayGuide={() => {
                  handleResetOfficeHint();
                  setGuideOpen(true);
                }}
                onAdminLogin={handleAdminLogin}
                onLockAdmin={handleLockAdmin}
              />
            ) : (
              <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-xl text-center space-y-md">
                <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {loadError ? `Gagal memuat konfigurasi: ${loadError}` : 'Memuat konfigurasi server...'}
                </p>
                {loadError && (
                  <button
                    type="button"
                    onClick={loadData}
                    className="ios-tap cel-card min-h-[44px] px-lg py-1.5 rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                  >
                    Coba Lagi
                  </button>
                )}
              </div>
            )
          )}
        </div>

        <ActiveAppsDock
          sessions={officeSessions}
          maxSessions={maxOfficeSessions}
          visible={dockVisible}
          onRestore={handleRestoreOfficeSession}
          onClose={handleCloseOfficeSession}
        />

        <BottomNav
          activeTab={activeTab}
          updatesCount={catalog?.updates_count ?? 0}
          onSelectTab={setActiveTab}
        />

        <OnboardingGuide
          open={guideOpen}
          onClose={() => setGuideOpen(false)}
          onNavigateTab={setActiveTab}
        />
      </div>

      <ChatOverlay
        open={chatOpen}
        userName={userName}
        iconCacheBust={iconCacheBust}
        onClose={() => setChatOpen(false)}
        onOpenSavedApp={async (slug: string) => {
          try {
            await fetch(`/api/v2/apps/${encodeURIComponent(slug)}/ensure-running`, {
              method: 'POST',
            });
          } catch {}
          setChatOpen(false);
          const found = tiles.find(
            (t) => t.slug.toLowerCase() === slug.toLowerCase()
          );
          if (found) {
            handleOpenApp(found, true);
          } else {
            const catApp = catalog?.apps.find(
              (a) => a.slug.toLowerCase() === slug.toLowerCase()
            );
            const synthetic: DashboardTile = {
              id: `${slug}-saved`,
              name: catApp?.name || (slug === 'dompetmungil' ? 'DompetMungil' : 'Bugar'),
              slug,
              target_url:
                catApp
                  ? `http://127.0.0.1:${catApp.port}`
                  : slug === 'dompetmungil'
                  ? 'http://127.0.0.1:1100'
                  : 'http://127.0.0.1:8080',
              icon: 'app',
              color: catApp?.color || '#256041',
              size: 'medium',
              category: catApp?.category || 'Productivity',
              open_mode: 'office',
              managed_by: catApp?.managed_by || 'hall',
              status: catApp?.running ? 'Live' : 'Stopped',
            };
            handleOpenApp(synthetic, true);
          }
        }}
        onLaunchApp={async (card: AppLaunchCard) => {
          try {
            await fetch(`/api/v2/apps/${encodeURIComponent(card.slug)}/ensure-running`, {
              method: 'POST',
            });
          } catch {}
          setChatOpen(false);
          const found = tiles.find(
            (t) => t.slug.toLowerCase() === card.slug.toLowerCase()
          );
          if (found) {
            handleOpenApp(found);
          } else {
            const synthetic: DashboardTile = {
              id: `${card.slug}-chat`,
              name: card.name,
              slug: card.slug,
              target_url: card.target_url,
              icon: 'app',
              icon_url: card.icon_url,
              color: card.color,
              size: 'medium',
              category: card.category,
              open_mode: 'office',
              managed_by: 'hall',
              status: card.running ? 'Live' : 'Stopped',
            };
            handleOpenApp(synthetic);
          }
        }}
      />

      <OfficeWorkspace
        sessions={officeSessions}
        focusedSlug={focusedOfficeSlug}
        capsule={capsule}
        iconCacheBust={iconCacheBust}
        hintGloballyDismissed={hintGloballyDismissed}
        onFocusSession={handleRestoreOfficeSession}
        onMinimize={() => setFocusedOfficeSlug(null)}
        onCloseSession={handleCloseOfficeSession}
        onDismissHintForever={handleDismissHintForever}
      />

      {pendingEvictTile && oldestSession && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="evict-dialog-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-lg bg-black/60"
        >
          <div className="animate-ios-modal-in w-full max-w-md cel-card bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline rounded-card p-lg space-y-md">
            <div className="flex items-start justify-between gap-sm">
              <h3
                id="evict-dialog-title"
                className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface"
              >
                Batas Kantor Aktif Penuh ({officeSessions.length}/{maxOfficeSessions})
              </h3>
              <button
                type="button"
                onClick={() => setPendingEvictTile(null)}
                aria-label="Tutup dialog batas aplikasi aktif"
                className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
              >
                <X className="w-5 h-5" aria-hidden="true" />
              </button>
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant leading-relaxed">
              Untuk menjaga memori browser tetap ringan, tutup aplikasi paling lama ({oldestSession.tile.name}) agar dapat membuka {pendingEvictTile.name} di Mode Kantor, atau buka langsung di Tab Baru.
            </p>
            <div className="flex flex-wrap justify-end gap-sm">
              <button
                type="button"
                onClick={() => setPendingEvictTile(null)}
                className="min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
              >
                Batal
              </button>
              <a
                href={resolveAppUrl(pendingEvictTile, activeReverseProxy).href}
                target="_blank"
                rel="noopener noreferrer"
                onClick={() => setPendingEvictTile(null)}
                className="inline-flex items-center justify-center min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary font-label text-label-sm text-light-primary dark:text-dark-primary"
              >
                Buka di Tab Baru
              </a>
              <button
                type="button"
                onClick={handleConfirmEvictAndOpen}
                className="min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Tutup {oldestSession.tile.name} &amp; Buka
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
