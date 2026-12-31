import { useCallback, useEffect, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  Check,
  Download,
  Plus,
  RefreshCw,
  Save,
  Shield,
  Trash2,
} from 'lucide-react';
import {
  AiAdminOverview,
  AiModelView,
  DependencyScanReport,
  JobEvent,
  MedicalKbItem,
  MedicalWhitelistItem,
  ServerAccessStatus,
} from '../types';

type AdminSubTab = 'ai' | 'privacy' | 'access' | 'deps';

interface AdminAiSettingsProps {
  adminToken: string | null;
  jobLogs: JobEvent[];
  onReloadAll: () => Promise<void>;
  onNotify: (msg: string) => void;
}

export function AdminAiSettings({
  adminToken,
  jobLogs,
  onReloadAll,
  onNotify,
}: AdminAiSettingsProps) {
  const [subTab, setSubTab] = useState<AdminSubTab>('ai');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  // Overview state
  const [overview, setOverview] = useState<AiAdminOverview | null>(null);
  const [routerUrl, setRouterUrl] = useState('http://127.0.0.1:20130/v1');
  const [routerKey, setRouterKey] = useState('');
  const [hybridFallback, setHybridFallback] = useState(true);
  const [thresholdPct, setThresholdPct] = useState(90);
  const [rpmLimit, setRpmLimit] = useState(20);
  const [zeroIdEnabled, setZeroIdEnabled] = useState(true);
  const [medicalWebEnabled, setMedicalWebEnabled] = useState(true);
  const [accessMode, setAccessMode] = useState<'private' | 'publish'>('private');
  const [publishDomain, setPublishDomain] = useState('');

  // Add model form
  const [newModelId, setNewModelId] = useState('');
  const [newModelName, setNewModelName] = useState('');
  const [newModelProvider, setNewModelProvider] = useState('9router-go');
  const [newModelRoute, setNewModelRoute] = useState<'9router_go' | 'direct_openai'>(
    '9router_go'
  );
  const [newModelBaseUrl, setNewModelBaseUrl] = useState('');
  const [newModelCode, setNewModelCode] = useState('');
  const [newModelKey, setNewModelKey] = useState('');
  const [newModelDailyCap, setNewModelDailyCap] = useState(100000);
  const [newModelMonthlyCap, setNewModelMonthlyCap] = useState(2000000);

  // Privacy & RAG
  const [maskSample, setMaskSample] = useState(
    'Nama saya Budi, nomor 0812-3456-7890, email budi@contoh.id'
  );
  const [maskOutput, setMaskOutput] = useState('');
  const [kbItems, setKbItems] = useState<MedicalKbItem[]>([]);
  const [whitelist, setWhitelist] = useState<MedicalWhitelistItem[]>([]);
  const [kbTitle, setKbTitle] = useState('');
  const [kbKeywords, setKbKeywords] = useState('');
  const [kbContent, setKbContent] = useState('');
  const [kbDomain, setKbDomain] = useState('kemkes.go.id');
  const [kbRedFlag, setKbRedFlag] = useState(false);
  const [wlDomain, setWlDomain] = useState('');
  const [wlLabel, setWlLabel] = useState('');

  // Access status
  const [accessStatus, setAccessStatus] = useState<ServerAccessStatus | null>(null);

  // Smart Deps (apt-style)
  const [depsReport, setDepsReport] = useState<DependencyScanReport | null>(null);
  const [selectedPkgs, setSelectedPkgs] = useState<string[]>([]);
  const [confirmInstallOpen, setConfirmInstallOpen] = useState(false);
  const [installingDeps, setInstallingDeps] = useState(false);

  const authHeaders = useCallback(
    (json = true): Record<string, string> => ({
      ...(json ? { 'Content-Type': 'application/json' } : {}),
      ...(adminToken ? { 'X-Admin-Token': adminToken } : {}),
    }),
    [adminToken]
  );

  const loadOverview = useCallback(async () => {
    if (!adminToken) return;
    setLoading(true);
    setError('');
    try {
      const res = await fetch('/api/v2/admin/ai/overview', {
        headers: authHeaders(false),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data: AiAdminOverview = await res.json();
      setOverview(data);
      setRouterUrl(data.settings.router_base_url);
      setHybridFallback(data.settings.hybrid_direct_fallback);
      setThresholdPct(data.settings.auto_switch_threshold_pct);
      setRpmLimit(data.settings.per_user_rpm_limit);
      setZeroIdEnabled(data.settings.zero_id_enabled);
      setMedicalWebEnabled(data.settings.medical_web_search_enabled);
      setAccessMode(data.settings.server_access_mode === 'publish' ? 'publish' : 'private');
      setPublishDomain(data.settings.publish_domain || '');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Gagal memuat konfigurasi AI.');
    } finally {
      setLoading(false);
    }
  }, [adminToken, authHeaders]);

  const loadRagData = useCallback(async () => {
    if (!adminToken) return;
    try {
      const [kbRes, wlRes] = await Promise.all([
        fetch('/api/v2/admin/rag/kb', { headers: authHeaders(false) }),
        fetch('/api/v2/admin/rag/whitelist', { headers: authHeaders(false) }),
      ]);
      if (kbRes.ok) {
        const d = await kbRes.json();
        setKbItems(d.items || []);
      }
      if (wlRes.ok) {
        const d = await wlRes.json();
        setWhitelist(d.items || []);
      }
    } catch {}
  }, [adminToken, authHeaders]);

  const loadAccessStatus = useCallback(async () => {
    if (!adminToken) return;
    try {
      const res = await fetch('/api/v2/admin/access/status', {
        headers: authHeaders(false),
      });
      if (res.ok) {
        setAccessStatus(await res.json());
      }
    } catch {}
  }, [adminToken, authHeaders]);

  const scanDeps = useCallback(async () => {
    if (!adminToken) return;
    setLoading(true);
    setError('');
    try {
      const res = await fetch('/api/v2/admin/deps/scan', {
        headers: authHeaders(false),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const report: DependencyScanReport = await res.json();
      setDepsReport(report);
      setSelectedPkgs(report.items.filter((i) => !i.installed).map((i) => i.name));
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Gagal memindai dependensi.');
    } finally {
      setLoading(false);
    }
  }, [adminToken, authHeaders]);

  useEffect(() => {
    if (!adminToken) return;
    loadOverview();
    if (subTab === 'privacy') loadRagData();
    if (subTab === 'access') loadAccessStatus();
    if (subTab === 'deps' && !depsReport) scanDeps();
  }, [adminToken, subTab, loadOverview, loadRagData, loadAccessStatus, scanDeps, depsReport]);

  const saveSettings = async (override?: {
    server_access_mode?: 'private' | 'publish';
    publish_domain?: string;
    zero_id_enabled?: boolean;
    medical_web_search_enabled?: boolean;
  }) => {
    const res = await fetch('/api/v2/admin/ai/settings', {
      method: 'PUT',
      headers: authHeaders(true),
      body: JSON.stringify({
        router_base_url: routerUrl,
        ...(routerKey.trim() ? { router_api_key: routerKey.trim() } : {}),
        hybrid_direct_fallback: hybridFallback,
        auto_switch_threshold_pct: Number(thresholdPct),
        per_user_rpm_limit: Number(rpmLimit),
        zero_id_enabled: override?.zero_id_enabled ?? zeroIdEnabled,
        medical_web_search_enabled:
          override?.medical_web_search_enabled ?? medicalWebEnabled,
        server_access_mode: override?.server_access_mode ?? accessMode,
        publish_domain: override?.publish_domain ?? publishDomain,
      }),
    });
    const data = await res.json();
    if (res.ok && data.ok) {
      setRouterKey('');
      onNotify('Pengaturan terpusat berhasil disimpan (sinkron dengan TUI).');
      await loadOverview();
      await loadAccessStatus();
      await onReloadAll();
    } else {
      onNotify(data.error || 'Gagal menyimpan pengaturan.');
    }
  };

  const handleControlRouter = async (action: 'start' | 'restart' | 'stop') => {
    const res = await fetch('/api/v2/admin/9router/control', {
      method: 'POST',
      headers: authHeaders(true),
      body: JSON.stringify({ action }),
    });
    const data = await res.json();
    onNotify(data.message || data.error || 'Perintah selesai.');
    await loadOverview();
  };

  const handleAddModel = async () => {
    if (!newModelId.trim() || !newModelCode.trim()) {
      onNotify('ID lokal dan kode model wajib diisi.');
      return;
    }
    const res = await fetch('/api/v2/admin/ai/models', {
      method: 'POST',
      headers: authHeaders(true),
      body: JSON.stringify({
        id: newModelId.trim().toLowerCase(),
        display_name: newModelName.trim() || newModelId.trim(),
        provider_name: newModelProvider.trim() || '9router-go',
        route_mode: newModelRoute,
        base_url: newModelBaseUrl.trim(),
        model_id: newModelCode.trim(),
        api_key: newModelKey.trim() || undefined,
        tier: 'free',
        daily_token_cap: Number(newModelDailyCap),
        monthly_token_cap: Number(newModelMonthlyCap),
        enabled: true,
      }),
    });
    const data = await res.json();
    if (res.ok && data.ok) {
      setNewModelId('');
      setNewModelName('');
      setNewModelCode('');
      setNewModelKey('');
      onNotify('Model gratis ditambahkan ke antrean fallback.');
      await loadOverview();
    } else {
      onNotify(data.error || 'Gagal menambah model.');
    }
  };

  const handleToggleModel = async (m: AiModelView) => {
    const res = await fetch(`/api/v2/admin/ai/models/${encodeURIComponent(m.id)}`, {
      method: 'PUT',
      headers: authHeaders(true),
      body: JSON.stringify({
        id: m.id,
        priority: m.priority,
        display_name: m.display_name,
        provider_name: m.provider_name,
        route_mode: m.route_mode,
        base_url: m.base_url,
        model_id: m.model_id,
        tier: 'free',
        daily_token_cap: m.daily_token_cap,
        monthly_token_cap: m.monthly_token_cap,
        enabled: !m.enabled,
      }),
    });
    if (res.ok) await loadOverview();
  };

  const handleMoveModel = async (idx: number, delta: number) => {
    if (!overview) return;
    const list = [...overview.models];
    const target = idx + delta;
    if (target < 0 || target >= list.length) return;
    const tmp = list[idx];
    list[idx] = list[target];
    list[target] = tmp;
    const res = await fetch('/api/v2/admin/ai/models/reorder', {
      method: 'POST',
      headers: authHeaders(true),
      body: JSON.stringify({ ordered_ids: list.map((m) => m.id) }),
    });
    if (res.ok) await loadOverview();
  };

  const handleDeleteModel = async (id: string) => {
    const res = await fetch(`/api/v2/admin/ai/models/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      headers: authHeaders(false),
    });
    if (res.ok) {
      onNotify(`Model ${id} dihapus.`);
      await loadOverview();
    }
  };

  const handleUpdateBridgeUrl = async (
    slug: string,
    display_name: string,
    app_type: string,
    local_url: string,
    enabled: boolean,
    aliases: string
  ) => {
    const res = await fetch(`/api/v2/admin/bridge/apps/${encodeURIComponent(slug)}`, {
      method: 'PUT',
      headers: authHeaders(true),
      body: JSON.stringify({ display_name, app_type, local_url, enabled, aliases }),
    });
    if (res.ok) {
      onNotify(`Bridge ${display_name} diperbarui.`);
      await loadOverview();
    }
  };

  const handleTestMask = async () => {
    const res = await fetch('/api/v2/admin/privacy/test-mask', {
      method: 'POST',
      headers: authHeaders(true),
      body: JSON.stringify({ text: maskSample }),
    });
    if (res.ok) {
      const d = await res.json();
      setMaskOutput(`${d.masked_text} (${d.redactions_count} sensor aktif)`);
    }
  };

  const handleAddKb = async () => {
    if (!kbTitle.trim() || !kbContent.trim()) return;
    const res = await fetch('/api/v2/admin/rag/kb', {
      method: 'POST',
      headers: authHeaders(true),
      body: JSON.stringify({
        title: kbTitle,
        keywords: kbKeywords,
        content: kbContent,
        source_domain: kbDomain,
        is_red_flag: kbRedFlag,
      }),
    });
    if (res.ok) {
      setKbTitle('');
      setKbKeywords('');
      setKbContent('');
      setKbRedFlag(false);
      onNotify('Entri kamus FTS5 ditambahkan.');
      await loadRagData();
    }
  };

  const handleInstallSelectedDeps = async () => {
    if (selectedPkgs.length === 0) return;
    setConfirmInstallOpen(false);
    setInstallingDeps(true);
    try {
      const res = await fetch('/api/v2/admin/deps/install-batch', {
        method: 'POST',
        headers: authHeaders(true),
        body: JSON.stringify({
          packages: selectedPkgs,
          dry_run: !depsReport?.can_mutate,
        }),
      });
      const data = await res.json();
      if (res.ok) {
        onNotify(
          data.dry_run
            ? 'Simulasi rencana instalasi dijalankan (mode baca-saja).'
            : 'Instalasi dependensi sedang berjalan.'
        );
      } else {
        onNotify(data.error || 'Gagal menjalankan instalasi.');
      }
    } finally {
      setInstallingDeps(false);
    }
  };

  const inputCls =
    'w-full min-h-[44px] px-md py-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-body text-body-md text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary';

  const depsLogs = jobLogs.filter(
    (j) =>
      j.action === 'install_deps' ||
      j.slug === 'system-deps' ||
      selectedPkgs.includes(j.slug)
  );

  const selectedDownloadMb = (depsReport?.items || [])
    .filter((i) => selectedPkgs.includes(i.name))
    .reduce((acc, i) => acc + i.estimated_size_mb, 0);

  return (
    <section
      aria-label="Pengaturan Asisten, Bridge, Privasi, Akses, dan Dependensi"
      className="space-y-md pt-md border-t border-light-outline-variant dark:border-dark-outline-variant"
    >
      <div className="flex flex-wrap items-center justify-between gap-sm">
        <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
          Kontrol Asisten, Bridge &amp; Dependensi (Sinkron TUI)
        </h3>
        <span className="inline-flex items-center gap-1 px-sm py-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
          <Shield className="w-3.5 h-3.5" aria-hidden="true" />
          <span>Rp0 Free-Only Lock</span>
        </span>
      </div>

      <div
        role="tablist"
        aria-label="Sub-menu Admin v2.2"
        className="flex flex-wrap gap-sm"
      >
        {(
          [
            ['ai', 'Bridge & AI'],
            ['privacy', 'Privasi & RAG'],
            ['access', 'Akses Server'],
            ['deps', 'Update & Dependensi'],
          ] as [AdminSubTab, string][]
        ).map(([key, label]) => (
          <button
            key={key}
            type="button"
            role="tab"
            aria-selected={subTab === key}
            onClick={() => setSubTab(key)}
            className={`min-h-[44px] px-md py-xs rounded-pill border font-label text-label-sm transition-colors ${
              subTab === key
                ? 'bg-light-primary text-light-on-primary border-light-primary dark:bg-dark-primary dark:text-dark-on-primary dark:border-dark-primary'
                : 'bg-light-surface-container-low text-light-on-surface border-light-outline dark:bg-dark-surface-container dark:text-dark-on-surface dark:border-dark-outline'
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {error && (
        <p role="alert" className="font-body text-card-subtitle text-light-danger dark:text-dark-danger">
          {error}
        </p>
      )}

      {subTab === 'ai' && (
        <div className="space-y-lg">
          {/* Router status & config */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <div>
                <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                  Endpoint 9router-go Lokal
                </p>
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Status: {overview?.router_health.reachable ? 'Terjangkau' : 'Belum Terjangkau'} | Service:{' '}
                  {overview?.router_health.service_active ? 'Aktif' : 'Nonaktif / Read-Only'}
                </p>
              </div>
              <div className="flex gap-xs">
                <button
                  type="button"
                  onClick={() => handleControlRouter('restart')}
                  className="min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm"
                >
                  Restart
                </button>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <div>
                <label htmlFor="ai-router-url" className="block font-label text-label-sm mb-xs">
                  Alamat 9router-go
                </label>
                <input
                  id="ai-router-url"
                  type="url"
                  value={routerUrl}
                  onChange={(e) => setRouterUrl(e.target.value)}
                  className={inputCls}
                />
              </div>
              <div>
                <label htmlFor="ai-router-key" className="block font-label text-label-sm mb-xs">
                  API Key Gateway{' '}
                  {overview?.settings.router_api_key_set ? '(Tersimpan terenkripsi)' : ''}
                </label>
                <input
                  id="ai-router-key"
                  type="password"
                  value={routerKey}
                  onChange={(e) => setRouterKey(e.target.value)}
                  placeholder="Biarkan kosong jika tidak diubah"
                  className={inputCls}
                />
              </div>
              <div>
                <label htmlFor="ai-threshold" className="block font-label text-label-sm mb-xs">
                  Ambang Auto-Switch (%)
                </label>
                <input
                  id="ai-threshold"
                  type="number"
                  min={10}
                  max={100}
                  value={thresholdPct}
                  onChange={(e) => setThresholdPct(Number(e.target.value))}
                  className={inputCls}
                />
              </div>
              <div>
                <label htmlFor="ai-rpm" className="block font-label text-label-sm mb-xs">
                  Batas Pesan / Menit / Sesi
                </label>
                <input
                  id="ai-rpm"
                  type="number"
                  min={1}
                  max={240}
                  value={rpmLimit}
                  onChange={(e) => setRpmLimit(Number(e.target.value))}
                  className={inputCls}
                />
              </div>
            </div>

            <label className="flex items-center gap-sm min-h-[44px] cursor-pointer">
              <input
                type="checkbox"
                checked={hybridFallback}
                onChange={(e) => setHybridFallback(e.target.checked)}
                className="w-4 h-4"
              />
              <span className="font-body text-body-md text-light-on-surface dark:text-dark-on-surface">
                Aktifkan Mode Hybrid (cadangan langsung ke provider gratis jika 9router-go offline)
              </span>
            </label>

            <button
              type="button"
              onClick={() => saveSettings()}
              className="cel-card inline-flex items-center gap-xs min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
            >
              <Save className="w-4 h-4" aria-hidden="true" />
              <span>Simpan Pengaturan AI</span>
            </button>
          </div>

          {/* Token metrics & chart */}
          {overview?.usage_summary && (
            <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
              <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                Pemakaian Token Gratis per Model (Hari Ini vs Batas Harian)
              </h4>
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-sm">
                <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant">
                  <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Hari Ini
                  </p>
                  <p className="font-mono text-telemetry-value tabular-nums">
                    {overview.usage_summary.today_total_tokens.toLocaleString('id-ID')}
                  </p>
                </div>
                <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant">
                  <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Bulan Ini
                  </p>
                  <p className="font-mono text-telemetry-value tabular-nums">
                    {overview.usage_summary.month_total_tokens.toLocaleString('id-ID')}
                  </p>
                </div>
                <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant">
                  <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Prompt / Selesai
                  </p>
                  <p className="font-mono text-telemetry-mono-sm tabular-nums">
                    {overview.usage_summary.today_prompt_tokens} /{' '}
                    {overview.usage_summary.today_completion_tokens}
                  </p>
                </div>
                <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant">
                  <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Blokir Guardrail
                  </p>
                  <p className="font-mono text-telemetry-value tabular-nums text-light-primary dark:text-dark-primary">
                    {overview.usage_summary.blocked_events_today} (Rp0)
                  </p>
                </div>
              </div>

              <div className="space-y-sm pt-xs">
                {overview.models.map((m) => (
                  <div key={m.id} className="space-y-1">
                    <div className="flex flex-wrap justify-between gap-xs font-mono text-telemetry-mono-sm">
                      <span>
                        #{m.priority} {m.display_name} ({m.provider_name})
                      </span>
                      <span className="tabular-nums">
                        {m.daily_used_tokens.toLocaleString('id-ID')} /{' '}
                        {m.daily_token_cap.toLocaleString('id-ID')} ({m.daily_pct}%)
                      </span>
                    </div>
                    <div className="w-full h-2.5 rounded-full bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden">
                      <div
                        className={`h-full rounded-full ${
                          m.daily_pct >= thresholdPct
                            ? 'bg-light-tertiary dark:bg-dark-tertiary'
                            : 'bg-light-primary dark:bg-dark-primary'
                        }`}
                        style={{ width: `${Math.min(100, m.daily_pct)}%` }}
                      />
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Free models fallback queue */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Urutan Fallback Model Gratis (tier: free)
            </h4>
            <div className="space-y-sm">
              {(overview?.models || []).map((m, idx) => (
                <div
                  key={m.id}
                  className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-sm"
                >
                  <div className="min-w-0">
                    <p className="font-card text-card-title">
                      #{m.priority} {m.display_name}
                    </p>
                    <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant break-all">
                      {m.route_mode} | {m.model_id} | {m.guard_status}
                      {m.api_key_set ? ' | key tersimpan' : ''}
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-xs">
                    <button
                      type="button"
                      aria-label={`Naikkan prioritas ${m.display_name}`}
                      onClick={() => handleMoveModel(idx, -1)}
                      disabled={idx === 0}
                      className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm border border-light-outline dark:border-dark-outline disabled:opacity-40"
                    >
                      <ArrowUp className="w-4 h-4" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      aria-label={`Turunkan prioritas ${m.display_name}`}
                      onClick={() => handleMoveModel(idx, 1)}
                      disabled={idx === (overview?.models.length || 1) - 1}
                      className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm border border-light-outline dark:border-dark-outline disabled:opacity-40"
                    >
                      <ArrowDown className="w-4 h-4" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      onClick={() => handleToggleModel(m)}
                      className="min-h-[44px] px-sm rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
                    >
                      {m.enabled ? 'Aktif' : 'Nonaktif'}
                    </button>
                    <button
                      type="button"
                      aria-label={`Hapus ${m.display_name}`}
                      onClick={() => handleDeleteModel(m.id)}
                      className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm border border-light-danger dark:border-dark-danger text-light-danger dark:text-dark-danger"
                    >
                      <Trash2 className="w-4 h-4" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              ))}
            </div>

            <div className="pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
              <p className="font-label text-label-sm">Tambah Model Gratis Baru</p>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
                <input
                  aria-label="ID unik model"
                  placeholder="ID unik (mis. groq-cadangan)"
                  value={newModelId}
                  onChange={(e) => setNewModelId(e.target.value)}
                  className={inputCls}
                />
                <input
                  aria-label="Nama tampilan model"
                  placeholder="Nama tampilan"
                  value={newModelName}
                  onChange={(e) => setNewModelName(e.target.value)}
                  className={inputCls}
                />
                <input
                  aria-label="Nama provider gratis"
                  placeholder="Provider (mis. 9router-go / groq-free)"
                  value={newModelProvider}
                  onChange={(e) => setNewModelProvider(e.target.value)}
                  className={inputCls}
                />
                <select
                  aria-label="Jalur routing"
                  value={newModelRoute}
                  onChange={(e) =>
                    setNewModelRoute(
                      e.target.value === 'direct_openai' ? 'direct_openai' : '9router_go'
                    )
                  }
                  className={inputCls}
                >
                  <option value="9router_go">Melalui 9router-go</option>
                  <option value="direct_openai">Direct OpenAI-compatible (Gratis)</option>
                </select>
                <input
                  aria-label="Kode model"
                  placeholder="Kode model (mis. llama-3.1-8b-instant)"
                  value={newModelCode}
                  onChange={(e) => setNewModelCode(e.target.value)}
                  className={inputCls}
                />
                <input
                  aria-label="Base URL (untuk direct)"
                  placeholder="Base URL (wajib bila direct)"
                  value={newModelBaseUrl}
                  onChange={(e) => setNewModelBaseUrl(e.target.value)}
                  className={inputCls}
                />
                <input
                  aria-label="API key gratis opsional"
                  type="password"
                  placeholder="API Key provider gratis (terenkripsi)"
                  value={newModelKey}
                  onChange={(e) => setNewModelKey(e.target.value)}
                  className={inputCls}
                />
                <div className="grid grid-cols-2 gap-xs">
                  <input
                    aria-label="Batas token harian"
                    type="number"
                    placeholder="Cap harian"
                    value={newModelDailyCap}
                    onChange={(e) => setNewModelDailyCap(Number(e.target.value))}
                    className={inputCls}
                  />
                  <input
                    aria-label="Batas token bulanan"
                    type="number"
                    placeholder="Cap bulanan"
                    value={newModelMonthlyCap}
                    onChange={(e) => setNewModelMonthlyCap(Number(e.target.value))}
                    className={inputCls}
                  />
                </div>
              </div>
              <button
                type="button"
                onClick={handleAddModel}
                className="cel-card inline-flex items-center gap-xs min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                <Plus className="w-4 h-4" aria-hidden="true" />
                <span>Tambah Model Gratis</span>
              </button>
            </div>
          </div>

          {/* Connected Bridge Apps (No credentials stored) */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Aplikasi Bridge Terhubung
            </h4>
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Kredensial Bugar dan DompetMungil tidak disimpan di server. Pengguna diminta memasukkannya saat menekan Konfirmasi &amp; Simpan.
            </p>
            <div className="space-y-sm">
              {(overview?.bridge_apps || []).map((b) => (
                <div
                  key={b.slug}
                  className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex flex-col sm:flex-row sm:items-center gap-sm"
                >
                  <div className="min-w-0 sm:w-40">
                    <p className="font-card text-card-title">{b.display_name}</p>
                    <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {b.slug}
                    </p>
                  </div>
                  <input
                    aria-label={`URL lokal ${b.display_name}`}
                    defaultValue={b.local_url}
                    onBlur={(e) => {
                      if (e.target.value !== b.local_url) {
                        handleUpdateBridgeUrl(
                          b.slug,
                          b.display_name,
                          b.app_type,
                          e.target.value,
                          b.enabled,
                          b.aliases
                        );
                      }
                    }}
                    className={`${inputCls} flex-1`}
                  />
                  <button
                    type="button"
                    onClick={() =>
                      handleUpdateBridgeUrl(
                        b.slug,
                        b.display_name,
                        b.app_type,
                        b.local_url,
                        !b.enabled,
                        b.aliases
                      )
                    }
                    className="min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
                  >
                    {b.enabled ? 'Aktif' : 'Mati'}
                  </button>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {subTab === 'privacy' && (
        <div className="space-y-lg">
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <h4 className="font-card text-card-title">Status Sensor Zero-ID (PII Masking)</h4>
            <label className="flex items-center gap-sm min-h-[44px] cursor-pointer">
              <input
                type="checkbox"
                checked={zeroIdEnabled}
                onChange={(e) => {
                  setZeroIdEnabled(e.target.checked);
                  saveSettings({ zero_id_enabled: e.target.checked });
                }}
                className="w-4 h-4"
              />
              <span className="font-body text-body-md">
                Sensor otomatis nama, nomor HP, email, NIK, dan alamat sebelum keluar ke layanan AI
              </span>
            </label>
            <label className="flex items-center gap-sm min-h-[44px] cursor-pointer">
              <input
                type="checkbox"
                checked={medicalWebEnabled}
                onChange={(e) => {
                  setMedicalWebEnabled(e.target.checked);
                  saveSettings({ medical_web_search_enabled: e.target.checked });
                }}
                className="w-4 h-4"
              />
              <span className="font-body text-body-md">
                Izinkan pencarian web medis live khusus domain whitelist (fallback otomatis ke FTS5 saat offline)
              </span>
            </label>
            <div className="space-y-xs pt-xs">
              <label htmlFor="mask-test-input" className="block font-label text-label-sm">
                Uji Sensor Privasi
              </label>
              <input
                id="mask-test-input"
                type="text"
                value={maskSample}
                onChange={(e) => setMaskSample(e.target.value)}
                className={inputCls}
              />
              <button
                type="button"
                onClick={handleTestMask}
                className="min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
              >
                Jalankan Uji Sensor
              </button>
              {maskOutput && (
                <p className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
                  Hasil: {maskOutput}
                </p>
              )}
            </div>
          </div>

          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <h4 className="font-card text-card-title">
              Kamus Kesehatan Lokal (SQLite FTS5) ({kbItems.length} entri)
            </h4>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <input
                aria-label="Judul entri medis"
                placeholder="Judul"
                value={kbTitle}
                onChange={(e) => setKbTitle(e.target.value)}
                className={inputCls}
              />
              <input
                aria-label="Domain sumber medis"
                placeholder="Sumber domain (mis. kemkes.go.id)"
                value={kbDomain}
                onChange={(e) => setKbDomain(e.target.value)}
                className={inputCls}
              />
            </div>
            <input
              aria-label="Kata kunci pencarian"
              placeholder="Kata kunci dipisah spasi"
              value={kbKeywords}
              onChange={(e) => setKbKeywords(e.target.value)}
              className={inputCls}
            />
            <textarea
              aria-label="Isi edukasi medis"
              rows={2}
              placeholder="Ringkasan edukasi medis..."
              value={kbContent}
              onChange={(e) => setKbContent(e.target.value)}
              className={`${inputCls} min-h-[72px]`}
            />
            <div className="flex flex-wrap items-center gap-md">
              <label className="flex items-center gap-xs min-h-[44px] cursor-pointer">
                <input
                  type="checkbox"
                  checked={kbRedFlag}
                  onChange={(e) => setKbRedFlag(e.target.checked)}
                />
                <span className="font-body text-card-subtitle">Tanda Bahaya (Red Flag)</span>
              </label>
              <button
                type="button"
                onClick={handleAddKb}
                className="cel-card inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                <Plus className="w-4 h-4" aria-hidden="true" />
                <span>Tambah Entri</span>
              </button>
            </div>

            <div className="space-y-xs max-h-60 overflow-y-auto">
              {kbItems.map((item) => (
                <div
                  key={item.id}
                  className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex items-start justify-between gap-sm"
                >
                  <div className="min-w-0">
                    <p className="font-card text-card-title">
                      {item.title}{' '}
                      {item.is_red_flag ? '(Red Flag)' : ''}
                    </p>
                    <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {item.source_domain}: {item.content}
                    </p>
                  </div>
                  <button
                    type="button"
                    aria-label={`Hapus ${item.title}`}
                    onClick={async () => {
                      await fetch(`/api/v2/admin/rag/kb/${item.id}`, {
                        method: 'DELETE',
                        headers: authHeaders(false),
                      });
                      await loadRagData();
                    }}
                    className="min-w-[44px] min-h-[44px] inline-flex items-center justify-center text-light-danger dark:text-dark-danger"
                  >
                    <Trash2 className="w-4 h-4" aria-hidden="true" />
                  </button>
                </div>
              ))}
            </div>
          </div>

          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <h4 className="font-card text-card-title">Domain Whitelist Medis Terverifikasi</h4>
            <div className="flex flex-col sm:flex-row gap-sm">
              <input
                aria-label="Domain whitelist baru"
                placeholder="mis. sehatnegeriku.kemkes.go.id"
                value={wlDomain}
                onChange={(e) => setWlDomain(e.target.value)}
                className={`${inputCls} flex-1`}
              />
              <input
                aria-label="Label domain"
                placeholder="Label instansi"
                value={wlLabel}
                onChange={(e) => setWlLabel(e.target.value)}
                className={`${inputCls} flex-1`}
              />
              <button
                type="button"
                onClick={async () => {
                  if (!wlDomain.trim()) return;
                  const res = await fetch('/api/v2/admin/rag/whitelist', {
                    method: 'POST',
                    headers: authHeaders(true),
                    body: JSON.stringify({ domain: wlDomain, label: wlLabel, enabled: true }),
                  });
                  if (res.ok) {
                    setWlDomain('');
                    setWlLabel('');
                    await loadRagData();
                  }
                }}
                className="min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Tambah
              </button>
            </div>
            <div className="space-y-xs">
              {whitelist.map((w) => (
                <div
                  key={w.domain}
                  className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-sm"
                >
                  <div>
                    <p className="font-mono text-telemetry-mono-sm">{w.domain}</p>
                    <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {w.label}
                    </p>
                  </div>
                  <div className="flex gap-xs">
                    <button
                      type="button"
                      onClick={async () => {
                        await fetch('/api/v2/admin/rag/whitelist', {
                          method: 'POST',
                          headers: authHeaders(true),
                          body: JSON.stringify({
                            domain: w.domain,
                            label: w.label,
                            enabled: !w.enabled,
                          }),
                        });
                        await loadRagData();
                      }}
                      className="min-h-[44px] px-sm rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
                    >
                      {w.enabled ? 'Aktif' : 'Nonaktif'}
                    </button>
                    <button
                      type="button"
                      aria-label={`Hapus domain ${w.domain}`}
                      onClick={async () => {
                        await fetch(
                          `/api/v2/admin/rag/whitelist/${encodeURIComponent(w.domain)}`,
                          { method: 'DELETE', headers: authHeaders(false) }
                        );
                        await loadRagData();
                      }}
                      className="min-w-[44px] min-h-[44px] inline-flex items-center justify-center text-light-danger dark:text-dark-danger"
                    >
                      <Trash2 className="w-4 h-4" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {subTab === 'access' && (
        <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-md">
          <h4 className="font-card text-card-title">Kontrol Akses Server</h4>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
            <button
              type="button"
              onClick={() => setAccessMode('private')}
              className={`min-h-[56px] p-md rounded-sm border text-left ${
                accessMode === 'private'
                  ? 'border-light-primary bg-light-surface-container-low dark:border-dark-primary dark:bg-dark-surface-container-low'
                  : 'border-light-outline-variant dark:border-dark-outline-variant'
              }`}
            >
              <p className="font-card text-card-title">Privat (Tailscale / LAN)</p>
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Akses terbatas jaringan rumah atau VPN Tailscale.
              </p>
            </button>
            <button
              type="button"
              onClick={() => setAccessMode('publish')}
              className={`min-h-[56px] p-md rounded-sm border text-left ${
                accessMode === 'publish'
                  ? 'border-light-primary bg-light-surface-container-low dark:border-dark-primary dark:bg-dark-surface-container-low'
                  : 'border-light-outline-variant dark:border-dark-outline-variant'
              }`}
            >
              <p className="font-card text-card-title">Publish (Domain Admin)</p>
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Terintegrasi dengan konfigurasi Reverse Proxy domain Anda.
              </p>
            </button>
          </div>

          <div>
            <label htmlFor="access-publish-domain" className="block font-label text-label-sm mb-xs">
              Domain Publish (opsional, disinkronkan ke reverse_proxy)
            </label>
            <input
              id="access-publish-domain"
              type="text"
              placeholder="hall.domainanda.id"
              value={publishDomain}
              onChange={(e) => setPublishDomain(e.target.value)}
              className={inputCls}
            />
          </div>

          {accessStatus && (
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-sm">
              {Object.entries(accessStatus.detected_tools).map(([tool, present]) => (
                <div
                  key={tool}
                  className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant"
                >
                  <p className="font-mono text-telemetry-mono-sm">{tool}</p>
                  <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {present ? 'Terdeteksi' : 'Belum ada'}
                  </p>
                </div>
              ))}
            </div>
          )}

          <button
            type="button"
            onClick={() =>
              saveSettings({ server_access_mode: accessMode, publish_domain: publishDomain })
            }
            className="cel-card inline-flex items-center gap-xs min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
          >
            <Save className="w-4 h-4" aria-hidden="true" />
            <span>Terapkan Mode Akses</span>
          </button>
        </div>
      )}

      {subTab === 'deps' && (
        <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-md">
          <div className="flex flex-wrap items-center justify-between gap-sm">
            <div>
              <h4 className="font-card text-card-title">
                Smart Installer &amp; Dependensi (gaya apt)
              </h4>
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                {depsReport
                  ? `${depsReport.installed_count} terpasang, ${depsReport.missing_count} belum terpasang (~${depsReport.total_missing_mb} MB). Mode: ${depsReport.mode}`
                  : 'Memindai paket sistem...'}
              </p>
            </div>
            <button
              type="button"
              onClick={scanDeps}
              disabled={loading}
              className="inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
            >
              <RefreshCw className="w-4 h-4" aria-hidden="true" />
              <span>Pindai Ulang</span>
            </button>
          </div>

          {depsReport && (
            <div className="space-y-xs">
              {depsReport.items.map((item) => {
                const checked = selectedPkgs.includes(item.name);
                return (
                  <label
                    key={item.name}
                    className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex items-start gap-sm cursor-pointer"
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setSelectedPkgs((prev) =>
                          prev.includes(item.name)
                            ? prev.filter((x) => x !== item.name)
                            : [...prev, item.name]
                        )
                      }
                      className="mt-1 w-4 h-4"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center justify-between gap-xs">
                        <span className="font-mono text-telemetry-mono-sm font-semibold">
                          {item.name}{' '}
                          {item.required ? '(Utama)' : '(Opsional)'}
                        </span>
                        <span className="font-mono text-telemetry-mono-sm">
                          {item.installed ? 'Terpasang' : 'Kurang'} · {item.estimated_size_mb} MB
                        </span>
                      </div>
                      <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        {item.purpose}
                      </p>
                      {item.version && (
                        <p className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary truncate">
                          {item.version}
                        </p>
                      )}
                    </div>
                  </label>
                );
              })}
            </div>
          )}

          {confirmInstallOpen ? (
            <div className="p-sm rounded-sm border border-light-tertiary dark:border-dark-tertiary space-y-sm">
              <p className="font-body text-body-md">
                Konfirmasi {depsReport?.can_mutate ? 'pemasangan' : 'simulasi rencana'}{' '}
                {selectedPkgs.length} paket ({selectedPkgs.join(', ')}) dengan estimasi unduhan{' '}
                {selectedDownloadMb.toFixed(1)} MB?
              </p>
              <div className="flex flex-wrap gap-sm">
                <button
                  type="button"
                  onClick={handleInstallSelectedDeps}
                  className="cel-card inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                >
                  <Check className="w-4 h-4" aria-hidden="true" />
                  <span>Ya, Lanjutkan</span>
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmInstallOpen(false)}
                  className="min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
                >
                  Batal
                </button>
              </div>
            </div>
          ) : (
            <button
              type="button"
              disabled={selectedPkgs.length === 0 || installingDeps}
              onClick={() => setConfirmInstallOpen(true)}
              className="cel-card inline-flex items-center gap-xs min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-50"
            >
              <Download className="w-4 h-4" aria-hidden="true" />
              <span>
                Pasang / Perbarui Terpilih ({selectedPkgs.length} paket · ~
                {selectedDownloadMb.toFixed(1)} MB)
              </span>
            </button>
          )}

          {depsLogs.length > 0 && (
            <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant space-y-1 max-h-48 overflow-y-auto">
              <p className="font-label text-label-sm">Checklist Progres Real-Time</p>
              {depsLogs.slice(-12).map((j, i) => (
                <p key={`${j.job_id}-${i}`} className="font-mono text-telemetry-mono-sm">
                  [{j.progress_pct}%] {j.slug}: {j.message}
                </p>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  );
}
