import { useCallback, useEffect, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  Check,
  Download,
  Eye,
  EyeOff,
  KeyRound,
  Plus,
  RefreshCw,
  Save,
  Shield,
  Smartphone,
  Trash2,
  UserCheck,
} from 'lucide-react';
import {
  AiAdminOverview,
  AiModelView,
  BridgeDeviceSessionView,
  BridgeMasterStatusView,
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
  const [chatAiEnabled, setChatAiEnabled] = useState(true);
  const [aiEngineKind, setAiEngineKind] = useState('9router_go');
  const [aiBindMode, setAiBindMode] = useState<'local' | 'tailscale' | 'publish'>('local');
  const [aiBindHost, setAiBindHost] = useState('127.0.0.1');
  const [routerUrl, setRouterUrl] = useState('http://127.0.0.1:20130/v1');
  const [routerKey, setRouterKey] = useState('');
  const [showRouterKey, setShowRouterKey] = useState(false);

  // Master Bridge Token (1 token per app) & linked devices
  const [masterDraftTokens, setMasterDraftTokens] = useState<Record<string, string>>({
    bugar: '',
    dompetmungil: '',
  });
  const [masterShowToken, setMasterShowToken] = useState<Record<string, boolean>>({});
  const [masterSavingSlug, setMasterSavingSlug] = useState<string | null>(null);
  const [masterTestingSlug, setMasterTestingSlug] = useState<string | null>(null);
  const [masterMessages, setMasterMessages] = useState<
    Record<string, { ok: boolean; text: string }>
  >({});
  const [revokingDeviceId, setRevokingDeviceId] = useState<string | null>(null);
  const [deviceMessage, setDeviceMessage] = useState('');
  const [hybridFallback, setHybridFallback] = useState(true);
  const [thresholdPct, setThresholdPct] = useState(90);
  const [rpmLimit, setRpmLimit] = useState(20);
  const [zeroIdEnabled, setZeroIdEnabled] = useState(true);
  const [medicalWebEnabled, setMedicalWebEnabled] = useState(true);
  const [accessMode, setAccessMode] = useState<'private' | 'publish'>('private');
  const [publishDomain, setPublishDomain] = useState('');
  const [testingConn, setTestingConn] = useState(false);
  const [connResult, setConnResult] = useState<{ ok: boolean; text: string } | null>(null);
  const [connMeta, setConnMeta] = useState<{
    reachable: boolean;
    auth_ok: boolean;
    status_code: number;
    models_count: number;
  } | null>(null);
  const [discoveredModels, setDiscoveredModels] = useState<string[]>([]);
  const [applyingModelCode, setApplyingModelCode] = useState<string | null>(null);
  const [resettingCooldowns, setResettingCooldowns] = useState(false);
  const [editingModelId, setEditingModelId] = useState<string | null>(null);
  const [editingModelCode, setEditingModelCode] = useState('');
  const [applyingBind, setApplyingBind] = useState(false);
  const [bindResult, setBindResult] = useState<string>('');
  const [computedDashboardUrl, setComputedDashboardUrl] = useState<string>('');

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
      setChatAiEnabled(data.settings.chat_ai_enabled ?? true);
      setAiEngineKind(data.settings.ai_engine_kind || '9router_go');
      const bm = data.settings.ai_bind_mode;
      setAiBindMode(bm === 'tailscale' || bm === 'publish' ? bm : 'local');
      setAiBindHost(data.settings.ai_bind_host || '127.0.0.1');
      setRouterUrl(data.settings.router_base_url);
      setHybridFallback(data.settings.hybrid_direct_fallback);
      setThresholdPct(data.settings.auto_switch_threshold_pct);
      setRpmLimit(data.settings.per_user_rpm_limit);
      setZeroIdEnabled(data.settings.zero_id_enabled);
      setMedicalWebEnabled(data.settings.medical_web_search_enabled);
      setAccessMode(data.settings.server_access_mode === 'publish' ? 'publish' : 'private');
      setPublishDomain(data.settings.publish_domain || '');
      setDiscoveredModels(data.router_health.models_found || []);
      if (typeof data.router_health.status_code === 'number') {
        setConnMeta({
          reachable: Boolean(data.router_health.reachable),
          auth_ok: Boolean(data.router_health.auth_ok),
          status_code: data.router_health.status_code,
          models_count: data.router_health.models_count ?? (data.router_health.models_found?.length || 0),
        });
      }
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
    loadAccessStatus();
    if (subTab === 'privacy') loadRagData();
    if (subTab === 'deps' && !depsReport) scanDeps();
  }, [adminToken, subTab, loadOverview, loadRagData, loadAccessStatus, scanDeps, depsReport]);

  const saveSettings = async (override?: {
    server_access_mode?: 'private' | 'publish';
    publish_domain?: string;
    zero_id_enabled?: boolean;
    medical_web_search_enabled?: boolean;
    chat_ai_enabled?: boolean;
    ai_engine_kind?: string;
    ai_bind_mode?: 'local' | 'tailscale' | 'publish';
    ai_bind_host?: string;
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
        chat_ai_enabled: override?.chat_ai_enabled ?? chatAiEnabled,
        ai_engine_kind: override?.ai_engine_kind ?? aiEngineKind,
        ai_bind_mode: override?.ai_bind_mode ?? aiBindMode,
        ai_bind_host: override?.ai_bind_host ?? aiBindHost,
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

  const handleTestConnection = async () => {
    setTestingConn(true);
    setConnResult(null);
    try {
      const res = await fetch('/api/v2/admin/ai/test-connection', {
        method: 'POST',
        headers: authHeaders(true),
        body: JSON.stringify({
          endpoint: routerUrl,
          ...(routerKey.trim() ? { api_key: routerKey.trim() } : {}),
        }),
      });
      const data = await res.json();
      const found: string[] = Array.isArray(data.models_found) ? data.models_found : [];
      setDiscoveredModels(found);
      setConnMeta({
        reachable: Boolean(data.reachable),
        auth_ok: Boolean(data.auth_ok),
        status_code: Number(data.status_code || 0),
        models_count: Number(data.models_count ?? found.length),
      });
      setConnResult({
        ok: Boolean(data.ok),
        text: `${data.status_code ? `HTTP ${data.status_code}: ` : ''}${data.message || 'Selesai.'}`,
      });
    } catch {
      setConnResult({
        ok: false,
        text: 'Gagal menghubungi server Bumiayu Hall untuk menguji endpoint.',
      });
    } finally {
      setTestingConn(false);
    }
  };

  const handleResetCooldowns = async () => {
    setResettingCooldowns(true);
    try {
      const res = await fetch('/api/v2/admin/ai/models/reset-cooldown', {
        method: 'POST',
        headers: authHeaders(false),
      });
      const data = await res.json();
      if (res.ok && data.ok) {
        onNotify(data.message || 'Cooldown model berhasil direset.');
        await loadOverview();
      } else {
        onNotify(data.error || 'Gagal mereset cooldown model.');
      }
    } catch {
      onNotify('Tidak dapat menghubungi server untuk mereset cooldown.');
    } finally {
      setResettingCooldowns(false);
    }
  };

  const handleApplyDiscoveredModel = async (modelCode: string) => {
    if (!overview) return;
    const target =
      overview.models.find((m) => m.id === '9router-free-primary') ||
      overview.models.find((m) => m.route_mode === '9router_go');
    if (!target) {
      setNewModelCode(modelCode);
      onNotify(`Model ${modelCode} disalin ke form tambah model.`);
      return;
    }
    setApplyingModelCode(modelCode);
    try {
      const res = await fetch(`/api/v2/admin/ai/models/${encodeURIComponent(target.id)}`, {
        method: 'PUT',
        headers: authHeaders(true),
        body: JSON.stringify({
          id: target.id,
          priority: target.priority,
          display_name: target.display_name,
          provider_name: target.provider_name,
          route_mode: target.route_mode,
          base_url: target.base_url,
          model_id: modelCode,
          tier: 'free',
          daily_token_cap: target.daily_token_cap,
          monthly_token_cap: target.monthly_token_cap,
          enabled: true,
        }),
      });
      const data = await res.json();
      if (res.ok && data.ok) {
        onNotify(`Model utama (${target.display_name}) diubah ke ${modelCode} dan cooldown direset.`);
        await loadOverview();
      } else {
        onNotify(data.error || 'Gagal menerapkan model terpilih.');
      }
    } finally {
      setApplyingModelCode(null);
    }
  };

  const handleSaveEditedModelCode = async (m: AiModelView) => {
    const trimmed = editingModelCode.trim();
    if (!trimmed) {
      onNotify('Kode model tidak boleh kosong.');
      return;
    }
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
        model_id: trimmed,
        tier: 'free',
        daily_token_cap: m.daily_token_cap,
        monthly_token_cap: m.monthly_token_cap,
        enabled: m.enabled,
      }),
    });
    const data = await res.json();
    if (res.ok && data.ok) {
      setEditingModelId(null);
      setEditingModelCode('');
      onNotify(`Kode model ${m.display_name} diperbarui ke ${trimmed} (cooldown direset).`);
      await loadOverview();
    } else {
      onNotify(data.error || 'Gagal memperbarui kode model.');
    }
  };

  const handleApplyBind = async () => {
    setApplyingBind(true);
    setBindResult('');
    try {
      const res = await fetch('/api/v2/admin/ai/apply-bind', {
        method: 'POST',
        headers: authHeaders(true),
        body: JSON.stringify({
          ai_bind_mode: aiBindMode,
          ai_bind_host: aiBindMode === 'tailscale' ? aiBindHost : '127.0.0.1',
          ai_engine_kind: aiEngineKind,
        }),
      });
      const data = await res.json();
      if (data.dashboard_url) {
        setComputedDashboardUrl(data.dashboard_url);
      }
      setBindResult(data.message || data.error || 'Binding selesai.');
      onNotify(data.message || 'Mode akses router diperbarui.');
      await loadOverview();
      await onReloadAll();
    } catch {
      setBindResult('Gagal menerapkan binding router AI.');
    } finally {
      setApplyingBind(false);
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

  const handleSaveMasterToken = async (slug: 'bugar' | 'dompetmungil') => {
    const raw = (masterDraftTokens[slug] || '').trim();
    if (!raw) {
      setMasterMessages((prev) => ({
        ...prev,
        [slug]: { ok: false, text: 'Tempel Token Master bhb_... terlebih dahulu.' },
      }));
      return;
    }
    if (raw.includes('\u2022')) {
      setMasterMessages((prev) => ({
        ...prev,
        [slug]: {
          ok: false,
          text: 'Token mengandung karakter sensor (•). Salin ulang token asli bhb_...',
        },
      }));
      return;
    }
    setMasterSavingSlug(slug);
    setMasterMessages((prev) => ({ ...prev, [slug]: { ok: true, text: '' } }));
    try {
      const res = await fetch('/api/v2/admin/bridge/master', {
        method: 'PUT',
        headers: authHeaders(true),
        body: JSON.stringify({ app_slug: slug, token: raw }),
      });
      const data = await res.json();
      if (res.ok && data.ok) {
        setMasterDraftTokens((prev) => ({ ...prev, [slug]: '' }));
        setMasterMessages((prev) => ({
          ...prev,
          [slug]: {
            ok: true,
            text: 'Token Master tersimpan terenkripsi. Klik Uji Koneksi untuk memverifikasi scope admin.',
          },
        }));
        onNotify(`Token Master ${slug === 'bugar' ? 'Bugar' : 'DompetMungil'} disimpan.`);
        await loadOverview();
      } else {
        setMasterMessages((prev) => ({
          ...prev,
          [slug]: { ok: false, text: data.error || 'Gagal menyimpan Token Master.' },
        }));
      }
    } catch {
      setMasterMessages((prev) => ({
        ...prev,
        [slug]: { ok: false, text: 'Tidak dapat menghubungi server Bumiayu Hall.' },
      }));
    } finally {
      setMasterSavingSlug(null);
    }
  };

  const handleClearMasterToken = async (slug: 'bugar' | 'dompetmungil') => {
    setMasterSavingSlug(slug);
    try {
      const res = await fetch('/api/v2/admin/bridge/master', {
        method: 'PUT',
        headers: authHeaders(true),
        body: JSON.stringify({ app_slug: slug, clear_token: true }),
      });
      const data = await res.json();
      if (res.ok && data.ok) {
        setMasterMessages((prev) => ({
          ...prev,
          [slug]: { ok: true, text: 'Token Master dihapus.' },
        }));
        onNotify(`Token Master ${slug === 'bugar' ? 'Bugar' : 'DompetMungil'} dihapus.`);
        await loadOverview();
      } else {
        setMasterMessages((prev) => ({
          ...prev,
          [slug]: { ok: false, text: data.error || 'Gagal menghapus Token Master.' },
        }));
      }
    } catch {
      setMasterMessages((prev) => ({
        ...prev,
        [slug]: { ok: false, text: 'Gagal menghubungi server.' },
      }));
    } finally {
      setMasterSavingSlug(null);
    }
  };

  const handleTestMasterToken = async (slug: 'bugar' | 'dompetmungil') => {
    setMasterTestingSlug(slug);
    try {
      const res = await fetch(`/api/v2/admin/bridge/master/${slug}/test`, {
        method: 'POST',
        headers: authHeaders(false),
      });
      const data = await res.json();
      const probeMsg = data.probe?.message || data.error || 'Hasil uji tidak diketahui.';
      setMasterMessages((prev) => ({
        ...prev,
        [slug]: { ok: Boolean(data.ok), text: probeMsg },
      }));
      if (data.ok) {
        onNotify(`Master Bridge ${slug === 'bugar' ? 'Bugar' : 'DompetMungil'} terverifikasi.`);
      }
      await loadOverview();
    } catch {
      setMasterMessages((prev) => ({
        ...prev,
        [slug]: { ok: false, text: 'Tidak dapat menghubungi server saat menguji koneksi.' },
      }));
    } finally {
      setMasterTestingSlug(null);
    }
  };

  const handleRevokeDevice = async (id: string) => {
    setRevokingDeviceId(id);
    setDeviceMessage('');
    try {
      const res = await fetch(`/api/v2/admin/bridge/devices/${encodeURIComponent(id)}`, {
        method: 'DELETE',
        headers: authHeaders(false),
      });
      const data = await res.json();
      if (res.ok && data.ok) {
        setDeviceMessage('Sesi perangkat berhasil dicabut.');
        onNotify('Sesi perangkat dicabut.');
        await loadOverview();
      } else {
        setDeviceMessage(data.error || 'Gagal mencabut sesi perangkat.');
      }
    } catch {
      setDeviceMessage('Tidak dapat menghubungi server saat mencabut perangkat.');
    } finally {
      setRevokingDeviceId(null);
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
            className={`ios-tap min-h-[44px] px-md py-xs rounded-pill border font-label text-label-sm transition-colors ${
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
        <div key="tab-ai" className="animate-ios-tab-enter space-y-lg">
          {/* Chat AI opt-in, engine, binding & setup guide */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-md">
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <div>
                <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                  Asisten Chat AI &amp; Gateway Lokal
                </p>
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Endpoint: {overview?.router_health.endpoint || routerUrl}
                </p>
              </div>
              <button
                type="button"
                onClick={() => handleControlRouter('restart')}
                className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm"
              >
                Restart Router
              </button>
            </div>

            {(() => {
              const effReachable = connMeta?.reachable ?? overview?.router_health.reachable ?? false;
              const effAuthOk = connMeta?.auth_ok ?? overview?.router_health.auth_ok ?? false;
              const effCode = connMeta?.status_code ?? overview?.router_health.status_code ?? 0;
              const effModelsCount = connMeta?.models_count ?? overview?.router_health.models_count ?? discoveredModels.length;
              const hasDirectReady =
                hybridFallback &&
                (overview?.models || []).some(
                  (m) => m.enabled && m.route_mode === 'direct_openai' && m.api_key_set && m.guard_status === 'Siap (Rp0)'
                );
              const hasCooldownOrErr = (overview?.models || []).some(
                (m) => m.enabled && (m.cooldown_active || Boolean(m.last_error))
              );
              const hasRouterEnabled = (overview?.models || []).some(
                (m) => m.enabled && m.route_mode === '9router_go'
              );
              const lamps: { label: string; value: string; tone: 'ok' | 'warn' | 'err' }[] = [
                {
                  label: '1. Gateway & Service',
                  value: `${effReachable ? 'Terjangkau' : 'Belum Terjangkau'} (service: ${
                    overview?.router_health.service_active ? 'Aktif' : 'Nonaktif / Read-Only'
                  })`,
                  tone: effReachable ? 'ok' : 'err',
                },
                {
                  label: '2. API Key Gateway',
                  value: effAuthOk
                    ? 'Diterima'
                    : effCode === 401 || effCode === 403
                    ? 'Ditolak (401/403)'
                    : effReachable && effCode > 0
                    ? `HTTP ${effCode}`
                    : 'Belum Diuji',
                  tone: effAuthOk ? 'ok' : effCode === 401 || effCode === 403 ? 'err' : 'warn',
                },
                {
                  label: '3. Model di Gateway',
                  value:
                    effModelsCount > 0
                      ? `${effModelsCount} model siap`
                      : '0 model (hubungkan provider di dashboard 9router)',
                  tone: effModelsCount > 0 ? 'ok' : 'warn',
                },
                {
                  label: '4. Status Chat AI',
                  value:
                    !chatAiEnabled || aiEngineKind === 'none'
                      ? 'Nonaktif'
                      : hasDirectReady || (hasRouterEnabled && effAuthOk && effModelsCount > 0 && !hasCooldownOrErr)
                      ? 'Siap'
                      : hasCooldownOrErr
                      ? 'Cooldown / Periksa Error'
                      : 'Belum Siap',
                  tone:
                    !chatAiEnabled || aiEngineKind === 'none'
                      ? 'warn'
                      : hasDirectReady || (hasRouterEnabled && effAuthOk && effModelsCount > 0 && !hasCooldownOrErr)
                      ? 'ok'
                      : hasCooldownOrErr
                      ? 'err'
                      : 'warn',
                },
              ];

              return (
                <div
                  aria-label="Checklist diagnostik 4 status koneksi AI"
                  className="grid grid-cols-1 sm:grid-cols-2 gap-sm"
                >
                  {lamps.map((lamp) => (
                    <div
                      key={lamp.label}
                      className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex items-start gap-sm"
                    >
                      <span
                        aria-hidden="true"
                        className={`mt-1.5 w-2.5 h-2.5 rounded-full shrink-0 ${
                          lamp.tone === 'ok'
                            ? 'bg-light-primary dark:bg-status-live'
                            : lamp.tone === 'err'
                            ? 'bg-light-danger dark:bg-dark-danger'
                            : 'bg-light-tertiary dark:bg-status-warn'
                        }`}
                      />
                      <div className="min-w-0">
                        <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                          {lamp.label}
                        </p>
                        <p className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface break-words">
                          {lamp.value}
                        </p>
                      </div>
                    </div>
                  ))}
                </div>
              );
            })()}

            <label className="flex items-center gap-sm min-h-[44px] cursor-pointer">
              <input
                type="checkbox"
                checked={chatAiEnabled}
                onChange={(e) => {
                  const next = e.target.checked;
                  setChatAiEnabled(next);
                  const nextEngine = next && aiEngineKind === 'none' ? '9router_go' : aiEngineKind;
                  if (nextEngine !== aiEngineKind) setAiEngineKind(nextEngine);
                  saveSettings({ chat_ai_enabled: next, ai_engine_kind: nextEngine });
                }}
                className="w-5 h-5 shrink-0"
              />
              <span className="font-body text-body-md text-light-on-surface dark:text-dark-on-surface">
                Aktifkan Asisten Chat AI (bila mati, kolom pencarian Home menjadi filter aplikasi lokal biasa)
              </span>
            </label>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <div>
                <label htmlFor="ai-engine-kind" className="block font-label text-label-sm mb-xs">
                  Engine AI
                </label>
                <select
                  id="ai-engine-kind"
                  value={aiEngineKind}
                  onChange={(e) => {
                    const next = e.target.value;
                    setAiEngineKind(next);
                    if (next === '9router_go') setRouterUrl('http://127.0.0.1:20130/v1');
                    if (next === '9routerx') setRouterUrl('http://127.0.0.1:20128/v1');
                    if (next === 'ollama') setRouterUrl('http://127.0.0.1:11434/v1');
                    if (next === 'none') setChatAiEnabled(false);
                  }}
                  className={inputCls}
                >
                  <option value="9router_go">9router-go (rekomendasi ARM64, port 20130)</option>
                  <option value="9routerx">9routerx (alternatif Go, port 20128)</option>
                  <option value="ollama">Ollama lokal (OpenAI-compatible, port 11434)</option>
                  <option value="manual_openai">Manual OpenAI-compatible (Groq / OpenRouter / Gemini)</option>
                  <option value="none">Nonaktif (tanpa Chat AI)</option>
                </select>
              </div>
              <div>
                <label htmlFor="ai-router-url" className="block font-label text-label-sm mb-xs">
                  Alamat Endpoint AI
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
                <div className="flex items-center gap-xs">
                  <input
                    id="ai-router-key"
                    type={showRouterKey ? 'text' : 'password'}
                    autoComplete="off"
                    value={routerKey}
                    onChange={(e) => setRouterKey(e.target.value)}
                    placeholder="Biarkan kosong jika tidak diubah"
                    className={`${inputCls} flex-1 font-mono`}
                  />
                  <button
                    type="button"
                    onClick={() => setShowRouterKey((prev) => !prev)}
                    aria-label={showRouterKey ? 'Sembunyikan API Key Gateway' : 'Tampilkan API Key Gateway'}
                    className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface shrink-0"
                  >
                    {showRouterKey ? (
                      <EyeOff className="w-4 h-4" aria-hidden="true" />
                    ) : (
                      <Eye className="w-4 h-4" aria-hidden="true" />
                    )}
                  </button>
                </div>
                {routerKey.includes('\u2022') && (
                  <p role="alert" className="mt-1 font-body text-card-subtitle text-light-danger dark:text-dark-danger">
                    Terdeteksi karakter sensor (•). Jangan salin teks yang disensor, gunakan tombol salin atau kunci asli dari dashboard 9router.
                  </p>
                )}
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

            <div className="space-y-sm pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant">
              <p className="font-label text-label-sm">
                Mode Akses Jaringan Router AI (bisa diakses non-lokal)
              </p>
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-sm">
                {(
                  [
                    ['local', 'Lokal Saja', 'Bind 127.0.0.1 (paling aman)'],
                    ['tailscale', 'Tailscale / LAN', 'Bind 0.0.0.0 atau IP VPN'],
                    ['publish', 'Publik Domain', 'Subdomain 9router.<domain>'],
                  ] as const
                ).map(([mode, title, desc]) => (
                  <button
                    key={mode}
                    type="button"
                    onClick={() => {
                      setAiBindMode(mode);
                      if (mode === 'tailscale' && aiBindHost === '127.0.0.1') {
                        setAiBindHost('0.0.0.0');
                      } else if (mode !== 'tailscale') {
                        setAiBindHost('127.0.0.1');
                      }
                    }}
                    className={`ios-tap min-h-[56px] p-sm rounded-sm border text-left ${
                      aiBindMode === mode
                        ? 'border-light-primary bg-light-surface-container-low dark:border-dark-primary dark:bg-dark-surface-container-low'
                        : 'border-light-outline-variant dark:border-dark-outline-variant'
                    }`}
                  >
                    <p className="font-card text-card-title">{title}</p>
                    <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {desc}
                    </p>
                  </button>
                ))}
              </div>
              {aiBindMode === 'tailscale' && (
                <div>
                  <label htmlFor="ai-bind-host" className="block font-label text-label-sm mb-xs">
                    IP Binding (kosongkan atau isi 0.0.0.0 untuk semua interface LAN/Tailscale)
                  </label>
                  <input
                    id="ai-bind-host"
                    type="text"
                    value={aiBindHost}
                    onChange={(e) => setAiBindHost(e.target.value)}
                    placeholder="0.0.0.0 atau 100.x.x.x"
                    className={inputCls}
                  />
                </div>
              )}
              <div className="flex flex-wrap gap-sm">
                <button
                  type="button"
                  disabled={applyingBind}
                  onClick={handleApplyBind}
                  className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-primary dark:border-dark-primary font-label text-label-sm text-light-primary dark:text-dark-primary disabled:opacity-60"
                >
                  {applyingBind ? 'Menerapkan...' : 'Terapkan Binding & Restart Router'}
                </button>
                <button
                  type="button"
                  disabled={testingConn}
                  onClick={handleTestConnection}
                  className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm disabled:opacity-60"
                >
                  {testingConn ? 'Menguji...' : 'Uji Koneksi Endpoint'}
                </button>
              </div>
              {bindResult && (
                <p role="status" className="font-body text-card-subtitle text-light-primary dark:text-dark-primary">
                  {bindResult}
                </p>
              )}
              {connResult && (
                <p
                  role="status"
                  className={`font-body text-card-subtitle ${
                    connResult.ok
                      ? 'text-light-primary dark:text-dark-primary'
                      : 'text-light-tertiary dark:text-dark-tertiary'
                  }`}
                >
                  {connResult.text}
                </p>
              )}
              {discoveredModels.length > 0 && (
                <div className="space-y-xs pt-xs">
                  <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Model Terdeteksi di Gateway (ketuk untuk langsung dipakai pada model utama):
                  </p>
                  <div className="flex flex-wrap gap-xs">
                    {discoveredModels.slice(0, 16).map((code) => (
                      <button
                        key={code}
                        type="button"
                        disabled={applyingModelCode !== null}
                        onClick={() => handleApplyDiscoveredModel(code)}
                        className="ios-tap min-h-[44px] px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary disabled:opacity-60"
                      >
                        {applyingModelCode === code ? 'Menerapkan...' : code}
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>

            {/* Panduan Setup Cepat */}
            {(() => {
              const port = aiEngineKind === '9routerx' ? 20128 : aiEngineKind === 'ollama' ? 11434 : 20130;
              const fallbackIp = accessStatus?.tailscale_ip || window.location.hostname || '127.0.0.1';
              const activeDashUrl =
                computedDashboardUrl ||
                (aiBindMode === 'publish' && publishDomain.trim()
                  ? `https://9router.${publishDomain.trim()}`
                  : aiBindMode === 'tailscale'
                  ? `http://${aiBindHost && aiBindHost !== '0.0.0.0' ? aiBindHost : fallbackIp}:${port}`
                  : `http://127.0.0.1:${port}`);
              return (
                <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant space-y-xs">
                  <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    Panduan Setup Cepat ({aiEngineKind})
                  </p>
                  {aiEngineKind !== 'none' && aiEngineKind !== 'manual_openai' && (
                    <p className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary break-all">
                      URL Dashboard: {activeDashUrl}
                    </p>
                  )}
                  {aiEngineKind === '9router_go' && (
                    <ol className="list-decimal list-inside space-y-1 font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      <li>Buka URL dashboard di atas (gunakan mode Tailscale atau Publik Domain bila membuka dari HP).</li>
                      <li>Login awal menggunakan sandi default <code className="font-mono">123456</code>, lalu segera ganti sandi di pengaturan 9router-go.</li>
                      <li>Wajib hubungkan minimal 1 provider gratis di dalam dashboard 9router-go (mis. Groq, Gemini free, OpenRouter :free, atau iFlow). Tanpa provider ini, <code className="font-mono">/v1/models</code> tetap kosong.</li>
                      <li>Buat API key gateway, tempel ke kolom API Key Gateway di atas, klik Simpan Pengaturan AI, lalu Uji Koneksi Endpoint sampai muncul minimal 1 model.</li>
                      <li>Kode <code className="font-mono">free/auto</code> otomatis memilih model pertama dari <code className="font-mono">/v1/models</code>, atau Anda dapat mengetuk salah satu chip model yang terdeteksi.</li>
                    </ol>
                  )}
                  {aiEngineKind === '9routerx' && (
                    <ol className="list-decimal list-inside space-y-1 font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      <li>Pastikan service <code className="font-mono">bumiayu-9routerx.service</code> aktif pada port 20128.</li>
                      <li>Buka URL dashboard di atas, sambungkan provider gratis pilihan Anda, dan salin API key.</li>
                      <li>Pastikan Alamat Endpoint AI mengarah ke <code className="font-mono">http://127.0.0.1:20128/v1</code> lalu tekan Uji Koneksi Endpoint.</li>
                    </ol>
                  )}
                  {aiEngineKind === 'ollama' && (
                    <ol className="list-decimal list-inside space-y-1 font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      <li>Pastikan Ollama aktif di server atau perangkat LAN yang memiliki RAM cukup.</li>
                      <li>Arahkan Alamat Endpoint AI ke <code className="font-mono">http://IP:11434/v1</code> dan tambahkan model lokal bertier <code className="font-mono">free</code> pada antrean fallback.</li>
                      <li>Tekan Uji Koneksi Endpoint untuk memastikan respons HTTP 200 dari <code className="font-mono">/v1/models</code>.</li>
                    </ol>
                  )}
                  {aiEngineKind === 'manual_openai' && (
                    <ol className="list-decimal list-inside space-y-1 font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      <li>Aktifkan Mode Hybrid di bawah agar request dapat langsung menuju endpoint provider gratis tanpa router lokal.</li>
                      <li>Tambahkan entri di bagian Urutan Fallback Model Gratis dengan jalur Direct OpenAI-compatible dan API key provider gratis.</li>
                      <li>Bumiayu Hall tetap mengunci tier gratis saja (Hard Rp0 Lock) dan menyensor identitas sebelum dikirim.</li>
                    </ol>
                  )}
                  {aiEngineKind === 'none' && (
                    <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      Chat AI sedang dinonaktifkan. Kolom pencarian di Home berubah menjadi filter cepat aplikasi lokal.
                    </p>
                  )}
                </div>
              );
            })()}

            <label className="flex items-center gap-sm min-h-[44px] cursor-pointer">
              <input
                type="checkbox"
                checked={hybridFallback}
                onChange={(e) => setHybridFallback(e.target.checked)}
                className="w-4 h-4 shrink-0"
              />
              <span className="font-body text-body-md text-light-on-surface dark:text-dark-on-surface">
                Aktifkan Mode Hybrid (cadangan langsung ke provider gratis jika router lokal offline)
              </span>
            </label>

            <button
              type="button"
              onClick={() => saveSettings()}
              className="ios-tap cel-card inline-flex items-center gap-xs min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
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
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                Urutan Fallback Model Gratis (tier: free)
              </h4>
              <button
                type="button"
                disabled={resettingCooldowns}
                onClick={handleResetCooldowns}
                className="ios-tap inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm disabled:opacity-60"
              >
                <RefreshCw className="w-4 h-4" aria-hidden="true" />
                <span>{resettingCooldowns ? 'Mereset...' : 'Reset Cooldown'}</span>
              </button>
            </div>
            <div className="space-y-sm">
              {(overview?.models || []).map((m, idx) => (
                <div
                  key={m.id}
                  className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant space-y-sm"
                >
                  <div className="flex flex-wrap items-center justify-between gap-sm">
                    <div className="min-w-0 flex-1">
                      <p className="font-card text-card-title">
                        #{m.priority} {m.display_name}
                      </p>
                      <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant break-all">
                        {m.route_mode} | {m.model_id} | {m.guard_status}
                        {m.api_key_set ? ' | key tersimpan' : ''}
                      </p>
                      {m.last_error && (
                        <p
                          role="alert"
                          className="mt-1 font-body text-card-subtitle text-light-danger dark:text-dark-danger break-words"
                        >
                          Error terakhir: {m.last_error}
                        </p>
                      )}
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
                        onClick={() => {
                          setEditingModelId(m.id);
                          setEditingModelCode(m.model_id);
                        }}
                        className="ios-tap min-h-[44px] px-sm rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
                      >
                        Edit Model ID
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
                  {editingModelId === m.id && (
                    <div className="pt-xs border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col sm:flex-row gap-sm">
                      <input
                        aria-label={`Kode model baru untuk ${m.display_name}`}
                        value={editingModelCode}
                        onChange={(e) => setEditingModelCode(e.target.value)}
                        placeholder="mis. groq/llama-3.1-8b-instant atau free/auto"
                        className={`${inputCls} flex-1 font-mono`}
                      />
                      <div className="flex gap-xs">
                        <button
                          type="button"
                          onClick={() => handleSaveEditedModelCode(m)}
                          className="ios-tap min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                        >
                          Simpan
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            setEditingModelId(null);
                            setEditingModelCode('');
                          }}
                          className="ios-tap min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
                        >
                          Batal
                        </button>
                      </div>
                    </div>
                  )}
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

          {/* Koneksi Bridge Master (1 Token per Aplikasi) */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-md">
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <div className="min-w-0">
                <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface flex items-center gap-xs">
                  <KeyRound className="w-4 h-4 text-light-primary dark:text-dark-primary shrink-0" aria-hidden="true" />
                  <span>Koneksi Bridge Master (1 Token per Aplikasi)</span>
                </h4>
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Admin cukup memasukkan 1 Token Master (<code className="font-mono">scope: read, write, admin</code>) per aplikasi yang dibuat lewat CLI terminal. Pengguna biasa cukup login sekali per perangkat di Chat AI. Pastikan <strong>Bugar (v0.1.9+)</strong> dan <strong>DompetMungil (V04.04.003+)</strong> sudah diperbarui lewat tab <strong>Katalog</strong> agar wrapper CLI dan flag terbaru terpasang.
                </p>
              </div>
              <span className="inline-flex items-center gap-1 px-sm py-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
                <UserCheck className="w-3.5 h-3.5" aria-hidden="true" />
                <span>
                  {(overview?.bridge_master || []).filter((m) => m.token_set).length} / 2 terpasang
                </span>
              </span>
            </div>

            {loading && !overview ? (
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Memuat status Bridge Master...
              </p>
            ) : (
              <div className="grid grid-cols-1 md:grid-cols-2 gap-md">
                {(['bugar', 'dompetmungil'] as const).map((slug) => {
                  const cfg: BridgeMasterStatusView | undefined = (
                    overview?.bridge_master || []
                  ).find((m) => m.app_slug === slug);
                  const appName = slug === 'bugar' ? 'Bugar' : 'DompetMungil';
                  const cliSetup =
                    slug === 'bugar'
                      ? 'sudo bugar --setup-admin && sudo bugar --bridge-master-create "Bumiayu Hall"'
                      : 'sudo dompetmungil -setup-admin && sudo dompetmungil -bridge-master-create "Bumiayu Hall"';
                  const tokenSet = Boolean(cfg?.token_set);
                  const verified = tokenSet && (cfg?.last_verified_at || 0) > 0 && !cfg?.last_error;
                  const statusText = !tokenSet
                    ? 'Belum Diatur'
                    : cfg?.last_error
                    ? 'Error'
                    : verified
                    ? 'Terhubung'
                    : 'Belum Diuji';
                  const statusClass = verified
                    ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                    : cfg?.last_error
                    ? 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-danger dark:text-dark-danger border border-light-danger dark:border-dark-danger'
                    : 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-tertiary dark:text-dark-tertiary';
                  const showTok = Boolean(masterShowToken[slug]);
                  const msg = masterMessages[slug];
                  return (
                    <div
                      key={slug}
                      className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant space-y-sm"
                    >
                      <div className="flex items-start justify-between gap-sm">
                        <div>
                          <h5 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                            {appName}
                          </h5>
                          <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                            {verified
                              ? `${cfg?.users_count || 0} akun terdaftar`
                              : tokenSet
                              ? 'Token tersimpan terenkripsi'
                              : 'Menunggu token Master'}
                          </p>
                        </div>
                        <span
                          className={`shrink-0 inline-flex items-center px-sm py-xs rounded-sm font-label text-label-sm ${statusClass}`}
                        >
                          {statusText}
                        </span>
                      </div>

                      <div className="space-y-xs">
                        <label
                          htmlFor={`master-token-${slug}`}
                          className="block font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
                        >
                          Token Master {appName} (bhb_...)
                        </label>
                        <div className="flex items-center gap-xs">
                          <input
                            id={`master-token-${slug}`}
                            type={showTok ? 'text' : 'password'}
                            autoComplete="off"
                            value={masterDraftTokens[slug] || ''}
                            onChange={(e) =>
                              setMasterDraftTokens((prev) => ({
                                ...prev,
                                [slug]: e.target.value,
                              }))
                            }
                            placeholder={
                              tokenSet ? 'Isi token baru untuk mengganti' : 'Tempel token bhb_...'
                            }
                            className={`${inputCls} flex-1 font-mono`}
                          />
                          <button
                            type="button"
                            aria-label={
                              showTok
                                ? `Sembunyikan token Master ${appName}`
                                : `Tampilkan token Master ${appName}`
                            }
                            onClick={() =>
                              setMasterShowToken((prev) => ({ ...prev, [slug]: !showTok }))
                            }
                            className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface"
                          >
                            {showTok ? (
                              <EyeOff className="w-4 h-4" aria-hidden="true" />
                            ) : (
                              <Eye className="w-4 h-4" aria-hidden="true" />
                            )}
                          </button>
                        </div>
                      </div>

                      {cfg?.last_error && !msg?.text && (
                        <p
                          role="alert"
                          className="font-body text-card-subtitle text-light-danger dark:text-dark-danger break-words"
                        >
                          {cfg.last_error}
                        </p>
                      )}
                      {msg?.text && (
                        <p
                          role="status"
                          className={`font-body text-card-subtitle break-words ${
                            msg.ok
                              ? 'text-light-primary dark:text-dark-primary'
                              : 'text-light-danger dark:text-dark-danger'
                          }`}
                        >
                          {msg.text}
                        </p>
                      )}

                      <div className="flex flex-wrap gap-xs">
                        <button
                          type="button"
                          disabled={masterSavingSlug === slug}
                          onClick={() => handleSaveMasterToken(slug)}
                          className="ios-tap cel-card inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-60"
                        >
                          <Save className="w-4 h-4" aria-hidden="true" />
                          <span>{masterSavingSlug === slug ? 'Menyimpan...' : 'Simpan Token'}</span>
                        </button>
                        <button
                          type="button"
                          disabled={!tokenSet || masterTestingSlug === slug}
                          onClick={() => handleTestMasterToken(slug)}
                          className="ios-tap inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface disabled:opacity-50"
                        >
                          <RefreshCw className="w-4 h-4" aria-hidden="true" />
                          <span>{masterTestingSlug === slug ? 'Menguji...' : 'Uji Koneksi'}</span>
                        </button>
                        {tokenSet && (
                          <button
                            type="button"
                            disabled={masterSavingSlug === slug}
                            onClick={() => handleClearMasterToken(slug)}
                            className="ios-tap inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-danger dark:border-dark-danger font-label text-label-sm text-light-danger dark:text-dark-danger disabled:opacity-50"
                          >
                            <Trash2 className="w-4 h-4" aria-hidden="true" />
                            <span>Hapus Token</span>
                          </button>
                        )}
                      </div>

                      <div className="pt-xs border-t border-light-outline-variant dark:border-dark-outline-variant space-y-1">
                        <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                          Perintah CLI terminal (khusus server):
                        </p>
                        <code className="block p-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface break-all">
                          {cliSetup}
                        </code>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* Perangkat Tertaut (Multi-Device Control) */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <div className="min-w-0">
                <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface flex items-center gap-xs">
                  <Smartphone className="w-4 h-4 text-light-primary dark:text-dark-primary shrink-0" aria-hidden="true" />
                  <span>Perangkat Tertaut</span>
                </h4>
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Daftar sesi perangkat (<code className="font-mono">bhd_...</code> tersimpan sebagai hash SHA-256, berlaku 30 hari). Admin dapat mencabut akses perangkat kapan saja.
                </p>
              </div>
              <span className="inline-flex items-center gap-1 px-sm py-xs rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
                <span>{(overview?.bridge_devices || []).length} aktif</span>
              </span>
            </div>

            {deviceMessage && (
              <p
                role="status"
                className="font-body text-card-subtitle text-light-primary dark:text-dark-primary"
              >
                {deviceMessage}
              </p>
            )}

            {loading && !overview ? (
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Memuat daftar perangkat tertaut...
              </p>
            ) : (overview?.bridge_devices || []).length === 0 ? (
              <div className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant">
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Belum ada perangkat yang tertaut. Perangkat akan muncul di sini setelah pengguna login di Chat AI.
                </p>
              </div>
            ) : (
              <div className="space-y-sm">
                {(overview?.bridge_devices || []).map((dev: BridgeDeviceSessionView) => (
                  <div
                    key={dev.id}
                    className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex flex-col sm:flex-row sm:items-center justify-between gap-sm"
                  >
                    <div className="min-w-0 space-y-0.5">
                      <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                        {dev.device_label || 'Perangkat Browser'}
                      </p>
                      <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        Bugar: {dev.bugar_display_name || dev.bugar_username || 'Belum login'} | DompetMungil:{' '}
                        {dev.dm_display_name || dev.dm_username || 'Belum login'}
                        {dev.dm_default_wallet_name ? ` (${dev.dm_default_wallet_name})` : ''}
                      </p>
                      <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        ID: {dev.id} | Aktif:{' '}
                        {dev.last_used_at
                          ? new Date(dev.last_used_at * 1000).toLocaleString('id-ID')
                          : '-'}
                      </p>
                    </div>
                    <button
                      type="button"
                      disabled={revokingDeviceId === dev.id}
                      onClick={() => handleRevokeDevice(dev.id)}
                      className="ios-tap shrink-0 inline-flex items-center justify-center gap-xs min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-danger dark:border-dark-danger font-label text-label-sm text-light-danger dark:text-dark-danger disabled:opacity-50"
                    >
                      <Trash2 className="w-4 h-4" aria-hidden="true" />
                      <span>{revokingDeviceId === dev.id ? 'Mencabut...' : 'Cabut'}</span>
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Connected Bridge Apps (URL Registry) */}
          <div className="p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
            <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Aplikasi Bridge Terhubung
            </h4>
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Pastikan alamat lokal mengarah ke port layanan aktif (Bugar default 8080, DompetMungil default 1100). Koneksi Bridge Master di atas memakai alamat ini.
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
        <div key="tab-privacy" className="animate-ios-tab-enter space-y-lg">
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
        <div
          key="tab-access"
          className="animate-ios-tab-enter p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-md"
        >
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
        <div
          key="tab-deps"
          className="animate-ios-tab-enter p-md rounded-card bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-md"
        >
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
