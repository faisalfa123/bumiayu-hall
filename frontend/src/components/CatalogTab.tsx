import { FormEvent, useEffect, useState } from 'react';
import {
  AlertTriangle,
  Check,
  Download,
  Lock,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { CatalogAppView, CatalogResponse, JobEvent } from '../types';

interface CatalogTabProps {
  catalog: CatalogResponse | null;
  loading: boolean;
  error: string | null;
  isAdmin: boolean;
  adminToken: string | null;
  jobLogs: JobEvent[];
  onRefresh: () => Promise<void>;
  onSync: () => Promise<void>;
  onReloadDashboard: () => Promise<void>;
  onOpenSettingsAdmin: () => void;
  onOpenInstalledApp: (slug: string) => void;
}

export function CatalogTab({
  catalog,
  loading,
  error,
  isAdmin,
  adminToken,
  jobLogs,
  onRefresh,
  onSync,
  onReloadDashboard,
  onOpenSettingsAdmin,
  onOpenInstalledApp,
}: CatalogTabProps) {
  const [syncing, setSyncing] = useState(false);
  const [actionMsg, setActionMsg] = useState<{ level: 'ok' | 'warn' | 'err'; text: string } | null>(null);
  const [busySlug, setBusySlug] = useState<string | null>(null);

  const [uninstallTarget, setUninstallTarget] = useState<CatalogAppView | null>(null);
  const [purgeData, setPurgeData] = useState(false);
  const [confirmSlug, setConfirmSlug] = useState('');

  const [showCustomForm, setShowCustomForm] = useState(false);
  const [cSlug, setCSlug] = useState('');
  const [cName, setCName] = useState('');
  const [cRepo, setCRepo] = useState('');
  const [cDesc, setCDesc] = useState('');
  const [cCat, setCCat] = useState('Utilitas');
  const [cPort, setCPort] = useState('9001');
  const [cArm64, setCArm64] = useState('');
  const [cAmd64, setCAmd64] = useState('');
  const [cEmbed, setCEmbed] = useState(true);

  useEffect(() => {
    if (!uninstallTarget) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setUninstallTarget(null);
        setPurgeData(false);
        setConfirmSlug('');
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [uninstallTarget]);

  const adminHeaders = (): Record<string, string> => {
    const h: Record<string, string> = { 'Content-Type': 'application/json' };
    if (adminToken) h['X-Admin-Token'] = adminToken;
    return h;
  };

  const handleSync = async () => {
    setSyncing(true);
    setActionMsg(null);
    try {
      await onSync();
      setActionMsg({ level: 'ok', text: 'Katalog dan metadata rilis GitHub diperbarui.' });
    } catch {
      setActionMsg({ level: 'err', text: 'Gagal menyinkronkan katalog.' });
    } finally {
      setSyncing(false);
    }
  };

  const handleInstallOrUpdate = async (slug: string, isUpdate: boolean) => {
    if (!isAdmin) return;
    setBusySlug(slug);
    setActionMsg(null);
    try {
      const endpoint = isUpdate
        ? `/api/v2/apps/${slug}/update`
        : `/api/v2/apps/${slug}/install`;
      const res = await fetch(endpoint, { method: 'POST', headers: adminHeaders() });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setActionMsg({
          level: 'ok',
          text: data.message || 'Proses dimulai. Pantau panel log progres di atas.',
        });
      } else {
        setActionMsg({ level: 'err', text: data.error || `Gagal HTTP ${res.status}` });
      }
    } catch {
      setActionMsg({ level: 'err', text: 'Koneksi ke server gagal.' });
    } finally {
      setBusySlug(null);
    }
  };

  const handleControl = async (slug: string, action: 'start' | 'stop' | 'restart') => {
    if (!isAdmin) return;
    setBusySlug(slug);
    setActionMsg(null);
    try {
      const res = await fetch(`/api/v2/apps/${slug}/control`, {
        method: 'POST',
        headers: adminHeaders(),
        body: JSON.stringify({ action }),
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setActionMsg({ level: 'ok', text: data.message || `Perintah ${action} berhasil.` });
        await onRefresh();
        await onReloadDashboard();
      } else {
        setActionMsg({ level: 'warn', text: data.error || `Gagal menjalankan ${action}.` });
      }
    } catch {
      setActionMsg({ level: 'err', text: 'Gagal menghubungi server.' });
    } finally {
      setBusySlug(null);
    }
  };

  const handleInstallDep = async (pkg: string) => {
    if (!isAdmin) return;
    setBusySlug(`dep:${pkg}`);
    setActionMsg(null);
    try {
      const res = await fetch('/api/v2/deps/install', {
        method: 'POST',
        headers: adminHeaders(),
        body: JSON.stringify({ package: pkg }),
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setActionMsg({ level: 'ok', text: data.message || `${pkg} terpasang.` });
        await onRefresh();
      } else {
        setActionMsg({ level: 'warn', text: data.error || `Gagal memasang ${pkg}.` });
      }
    } catch {
      setActionMsg({ level: 'err', text: 'Gagal menghubungi server.' });
    } finally {
      setBusySlug(null);
    }
  };

  const handleSelfUpdate = async () => {
    if (!isAdmin) return;
    setBusySlug('hall-self');
    setActionMsg(null);
    try {
      const res = await fetch('/api/v2/system/self-update', {
        method: 'POST',
        headers: adminHeaders(),
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setActionMsg({ level: 'ok', text: data.message || 'Self-update Bumiayu Hall dimulai.' });
      } else {
        setActionMsg({ level: 'err', text: data.error || 'Gagal memulai self-update.' });
      }
    } catch {
      setActionMsg({ level: 'err', text: 'Gagal menghubungi server.' });
    } finally {
      setBusySlug(null);
    }
  };

  const handleConfirmUninstall = async () => {
    if (!uninstallTarget || !isAdmin) return;
    setBusySlug(uninstallTarget.slug);
    setActionMsg(null);
    try {
      const res = await fetch(`/api/v2/apps/${uninstallTarget.slug}/uninstall`, {
        method: 'POST',
        headers: adminHeaders(),
        body: JSON.stringify({
          purge_data: purgeData,
          confirm_slug: purgeData ? confirmSlug.trim() : null,
        }),
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setActionMsg({ level: 'ok', text: data.message || 'Aplikasi dicopot.' });
        setUninstallTarget(null);
        setPurgeData(false);
        setConfirmSlug('');
        await onRefresh();
        await onReloadDashboard();
      } else {
        setActionMsg({ level: 'err', text: data.error || 'Gagal mencopot aplikasi.' });
      }
    } catch {
      setActionMsg({ level: 'err', text: 'Koneksi gagal saat mencopot aplikasi.' });
    } finally {
      setBusySlug(null);
    }
  };

  const handleAddCustom = async (e: FormEvent) => {
    e.preventDefault();
    if (!isAdmin) return;
    setActionMsg(null);
    try {
      const res = await fetch('/api/v2/catalog/custom', {
        method: 'POST',
        headers: adminHeaders(),
        body: JSON.stringify({
          slug: cSlug.trim(),
          name: cName.trim(),
          repo: cRepo.trim(),
          description: cDesc.trim(),
          category: cCat.trim(),
          default_port: parseInt(cPort, 10) || 9001,
          arm64_asset: cArm64.trim(),
          amd64_asset: cAmd64.trim(),
          embeddable: cEmbed,
        }),
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setActionMsg({ level: 'ok', text: `Aplikasi custom '${data.slug}' ditambahkan ke katalog.` });
        setCSlug('');
        setCName('');
        setCRepo('');
        setCDesc('');
        setCArm64('');
        setCAmd64('');
        setShowCustomForm(false);
        await onRefresh();
      } else {
        setActionMsg({ level: 'err', text: data.error || 'Gagal menambahkan aplikasi custom.' });
      }
    } catch {
      setActionMsg({ level: 'err', text: 'Koneksi gagal saat menyimpan aplikasi custom.' });
    }
  };

  const handleDeleteCustom = async (slug: string) => {
    if (!isAdmin) return;
    setBusySlug(slug);
    try {
      const res = await fetch(`/api/v2/catalog/custom/${slug}`, {
        method: 'DELETE',
        headers: adminHeaders(),
      });
      if (res.ok) {
        setActionMsg({ level: 'ok', text: `Aplikasi custom '${slug}' dihapus dari katalog.` });
        await onRefresh();
      }
    } finally {
      setBusySlug(null);
    }
  };

  if (loading && !catalog) {
    return (
      <main id="catalog-content-area" className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-xl text-center">
        <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          Memuat katalog aplikasi dan status sistem...
        </p>
      </main>
    );
  }

  if (error && !catalog) {
    return (
      <main id="catalog-content-area" className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-tertiary dark:border-dark-tertiary rounded-card p-xl text-center space-y-md">
        <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
          Gagal memuat katalog aplikasi
        </p>
        <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          {error}
        </p>
        <button
          type="button"
          onClick={onRefresh}
          className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
        >
          <RotateCcw className="w-4 h-4" aria-hidden="true" />
          <span>Muat Ulang Katalog</span>
        </button>
      </main>
    );
  }

  const env = catalog?.environment;
  const isSafeMode = env?.mode !== 'systemd_live';
  const latestJob = jobLogs.length > 0 ? jobLogs[jobLogs.length - 1] : null;
  const hall = catalog?.hall_update;
  const apps = catalog?.apps ?? [];

  return (
    <main id="catalog-content-area" className="flex flex-col gap-section-gap">
      <section className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-card-padding space-y-md">
        <div className="flex flex-wrap items-start justify-between gap-sm">
          <div>
            <h2 className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface">
              Katalog Aplikasi
            </h2>
            <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mt-xs">
              {env ? `${env.arch} · ${isSafeMode ? 'Mode Aman (Non-Systemd / Non-Root)' : 'Systemd Aktif'}` : 'Memeriksa lingkungan'}
            </p>
          </div>
          <button
            type="button"
            onClick={handleSync}
            disabled={syncing}
            className="inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-60"
          >
            <RefreshCw className={`w-4 h-4 ${syncing ? 'animate-spin-once' : ''}`} aria-hidden="true" />
            <span>{syncing ? 'Menyinkronkan...' : 'Sinkron Katalog'}</span>
          </button>
        </div>

        {isSafeMode && (
          <div className="p-md rounded-sm bg-light-surface-container dark:bg-dark-surface-container border border-light-tertiary dark:border-dark-tertiary flex items-start gap-sm">
            <AlertTriangle className="w-4 h-4 mt-0.5 shrink-0 text-light-tertiary dark:text-dark-tertiary" aria-hidden="true" />
            <p className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface leading-relaxed">
              Mode aman aktif karena Bumiayu Hall tidak berjalan sebagai root di Linux systemd. Katalog tampil dalam mode baca saja, sementara instalasi penuh dijalankan di Odroid C2 atau STB HG680P via systemd.
            </p>
          </div>
        )}

        {!isAdmin && (
          <div className="p-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline flex flex-wrap items-center justify-between gap-sm">
            <div className="flex items-center gap-xs text-light-on-surface dark:text-dark-on-surface font-body text-card-subtitle">
              <Lock className="w-4 h-4 shrink-0 text-light-primary dark:text-dark-primary" aria-hidden="true" />
              <span>Buka kunci Admin untuk memasang, memperbarui, mengontrol, atau mencopot aplikasi.</span>
            </div>
            <button
              type="button"
              onClick={onOpenSettingsAdmin}
              className="min-h-[44px] px-md rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
            >
              Buka Akses Admin
            </button>
          </div>
        )}

        <div className="pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-sm">
          <div>
            <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Bumiayu Hall v{hall?.current_version ?? '2.0.00'}
            </p>
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {hall?.latest_version
                ? hall.update_available
                  ? `Versi baru tersedia: v${hall.latest_version}`
                  : `Sudah memakai versi terbaru (v${hall.latest_version}).`
                : hall?.last_error
                ? `Gagal cek rilis: ${hall.last_error}`
                : 'Klik Sinkron Katalog untuk memeriksa rilis terbaru Bumiayu Hall.'}
            </p>
          </div>
          {isAdmin && (
            <button
              type="button"
              onClick={handleSelfUpdate}
              disabled={busySlug === 'hall-self' || !hall?.update_available}
              className="inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface disabled:opacity-50"
            >
              <Download className="w-4 h-4" aria-hidden="true" />
              <span>Perbarui Hall</span>
            </button>
          )}
        </div>

        {catalog?.last_sync_error && (
          <p className="font-body text-card-subtitle text-light-tertiary dark:text-dark-tertiary">
            Catatan sinkron online: {catalog.last_sync_error} (memakai katalog lokal tertanam).
          </p>
        )}

        {actionMsg && (
          <div
            role="status"
            className={`p-sm rounded-sm border font-body text-card-subtitle ${
              actionMsg.level === 'err'
                ? 'border-light-danger dark:border-dark-danger text-light-danger dark:text-dark-danger bg-light-surface dark:bg-dark-surface'
                : actionMsg.level === 'warn'
                ? 'border-light-tertiary dark:border-dark-tertiary text-light-tertiary dark:text-dark-tertiary bg-light-surface dark:bg-dark-surface'
                : 'border-light-primary dark:border-dark-primary text-light-primary dark:text-dark-primary bg-light-surface dark:bg-dark-surface'
            }`}
          >
            {actionMsg.text}
          </div>
        )}
      </section>

      {latestJob && (
        <section
          aria-label="Log progres instalasi dan pembaruan"
          className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-card-padding space-y-sm"
        >
          <div className="flex items-center justify-between gap-sm">
            <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Progres {latestJob.action}: {latestJob.slug}
            </h3>
            <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              {latestJob.progress_pct}% · {latestJob.stage}
            </span>
          </div>
          <div className="w-full h-2 rounded-full bg-light-surface-container-high dark:bg-dark-surface-container-high overflow-hidden">
            <div
              className={`h-full transition-[width] duration-300 ${
                latestJob.level === 'error'
                  ? 'bg-light-danger dark:bg-dark-danger'
                  : latestJob.level === 'warn'
                  ? 'bg-light-tertiary dark:bg-dark-tertiary'
                  : 'bg-light-primary dark:bg-dark-primary'
              }`}
              style={{ width: `${Math.min(100, Math.max(0, latestJob.progress_pct))}%` }}
            />
          </div>
          <ul className="max-h-40 overflow-y-auto space-y-1 font-mono text-[12px] leading-5 bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-sm p-sm">
            {jobLogs.slice(-10).map((ev, idx) => (
              <li
                key={`${ev.job_id}-${ev.stage}-${idx}`}
                className={
                  ev.level === 'error'
                    ? 'text-light-danger dark:text-dark-danger'
                    : ev.level === 'warn'
                    ? 'text-light-tertiary dark:text-dark-tertiary'
                    : 'text-light-on-surface dark:text-dark-on-surface'
                }
              >
                [{ev.stage}] {ev.message}
              </li>
            ))}
          </ul>
        </section>
      )}

      <section aria-label="Daftar aplikasi katalog" className="space-y-md">
        <div className="flex items-center justify-between gap-sm">
          <h3 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Aplikasi Tersedia ({apps.length})
          </h3>
          {isAdmin && (
            <button
              type="button"
              onClick={() => setShowCustomForm((prev) => !prev)}
              className="inline-flex items-center gap-1 min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
            >
              <Plus className="w-4 h-4" aria-hidden="true" />
              <span>{showCustomForm ? 'Tutup Form' : 'Tambah Aplikasi Custom'}</span>
            </button>
          )}
        </div>

        {showCustomForm && isAdmin && (
          <form
            onSubmit={handleAddCustom}
            className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-card-padding space-y-md"
          >
            <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Daftarkan Aplikasi GitHub Releases Custom
            </h4>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
              <div>
                <label htmlFor="custom-slug" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Slug (huruf kecil, angka, tanda hubung)
                </label>
                <input
                  id="custom-slug"
                  required
                  value={cSlug}
                  onChange={(e) => setCSlug(e.target.value)}
                  placeholder="nama-aplikasi"
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-mono text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-name" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Nama Aplikasi
                </label>
                <input
                  id="custom-name"
                  required
                  value={cName}
                  onChange={(e) => setCName(e.target.value)}
                  placeholder="Nama tampilan"
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-body text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-repo" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Repositori GitHub
                </label>
                <input
                  id="custom-repo"
                  required
                  value={cRepo}
                  onChange={(e) => setCRepo(e.target.value)}
                  placeholder="owner/nama-repo"
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-mono text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-port" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Port Default
                </label>
                <input
                  id="custom-port"
                  type="number"
                  min={1024}
                  max={65535}
                  required
                  value={cPort}
                  onChange={(e) => setCPort(e.target.value)}
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-mono text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-arm64" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Nama Asset Linux ARM64 (opsional)
                </label>
                <input
                  id="custom-arm64"
                  value={cArm64}
                  onChange={(e) => setCArm64(e.target.value)}
                  placeholder="app-linux-arm64"
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-mono text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-amd64" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Nama Asset Linux AMD64 (opsional)
                </label>
                <input
                  id="custom-amd64"
                  value={cAmd64}
                  onChange={(e) => setCAmd64(e.target.value)}
                  placeholder="app-linux-amd64"
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-mono text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-cat" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Kategori
                </label>
                <input
                  id="custom-cat"
                  value={cCat}
                  onChange={(e) => setCCat(e.target.value)}
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-body text-body-md"
                />
              </div>
              <div>
                <label htmlFor="custom-desc" className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1">
                  Deskripsi Singkat
                </label>
                <input
                  id="custom-desc"
                  value={cDesc}
                  onChange={(e) => setCDesc(e.target.value)}
                  placeholder="Fungsi utama aplikasi"
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-body text-body-md"
                />
              </div>
            </div>
            <label htmlFor="custom-embed" className="inline-flex items-center gap-sm font-body text-body-md text-light-on-surface dark:text-dark-on-surface">
              <input
                id="custom-embed"
                type="checkbox"
                checked={cEmbed}
                onChange={(e) => setCEmbed(e.target.checked)}
                className="w-5 h-5"
              />
              <span>Izinkan buka di wadah Kantor (iframe)</span>
            </label>
            <div className="flex flex-wrap gap-sm">
              <button
                type="submit"
                className="min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Simpan ke Katalog
              </button>
              <button
                type="button"
                onClick={() => setShowCustomForm(false)}
                className="min-h-[44px] px-lg rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
              >
                Batal
              </button>
            </div>
          </form>
        )}

        {apps.length === 0 ? (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-xl text-center">
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Katalog kosong. Tambahkan aplikasi custom atau klik Sinkron Katalog.
            </p>
          </div>
        ) : (
          <div className="space-y-md">
            {apps.map((app) => {
              const statusText = app.installed
                ? app.legacy_detected
                  ? app.running
                    ? 'Legacy · Aktif'
                    : 'Legacy · Berhenti'
                  : app.running
                  ? 'Terpasang · Aktif'
                  : 'Terpasang · Berhenti'
                : 'Belum Terpasang';

              const canInstall = isAdmin && app.arch_compatible && !isSafeMode;

              return (
                <article
                  key={app.slug}
                  className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-card-padding space-y-md"
                >
                  <div className="flex flex-wrap items-start justify-between gap-sm">
                    <div className="min-w-0 flex-1 space-y-xs">
                      <div className="flex flex-wrap items-center gap-xs">
                        <h4 className="font-card text-body-lg font-semibold text-light-on-surface dark:text-dark-on-surface">
                          {app.name}
                        </h4>
                        <span className="px-2 py-0.5 rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                          {app.category}
                        </span>
                        <span
                          className={`px-2 py-0.5 rounded-sm border font-label text-label-sm ${
                            app.running
                              ? 'border-light-primary dark:border-dark-primary text-light-primary dark:text-dark-primary bg-light-surface dark:bg-dark-surface'
                              : app.legacy_detected
                              ? 'border-light-tertiary dark:border-dark-tertiary text-light-tertiary dark:text-dark-tertiary bg-light-surface dark:bg-dark-surface'
                              : 'border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant bg-light-surface dark:bg-dark-surface'
                          }`}
                        >
                          {statusText}
                        </span>
                        {!app.arch_compatible && (
                          <span className="px-2 py-0.5 rounded-sm border border-light-tertiary dark:border-dark-tertiary bg-light-surface dark:bg-dark-surface font-label text-label-sm text-light-tertiary dark:text-dark-tertiary">
                            Khusus ARM64
                          </span>
                        )}
                        {app.update_available && (
                          <span className="px-2 py-0.5 rounded-sm bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary font-label text-label-sm">
                            Update v{app.latest_version}
                          </span>
                        )}
                      </div>
                      <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        {app.description}
                      </p>
                      <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        {app.repo} · Port {app.port}
                        {app.installed_version ? ` · v${app.installed_version}` : ''}
                        {app.latest_version ? ` · Rilis terbaru v${app.latest_version}` : ''}
                      </p>
                    </div>
                  </div>

                  {app.dependencies.length > 0 && (
                    <div className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-xs">
                      <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        Dependensi opsional
                      </p>
                      <div className="flex flex-wrap gap-sm">
                        {app.dependencies.map((dep) => (
                          <div
                            key={dep.name}
                            className="inline-flex items-center gap-xs font-mono text-[12px]"
                          >
                            {dep.installed ? (
                              <span className="inline-flex items-center gap-1 text-light-primary dark:text-dark-primary">
                                <Check className="w-3.5 h-3.5" aria-hidden="true" />
                                {dep.name} terpasang
                              </span>
                            ) : (
                              <>
                                <span className="text-light-tertiary dark:text-dark-tertiary">
                                  {dep.name} belum terpasang
                                </span>
                                {isAdmin && (
                                  <button
                                    type="button"
                                    onClick={() => handleInstallDep(dep.name)}
                                    disabled={busySlug === `dep:${dep.name}` || isSafeMode}
                                    className="min-h-[44px] px-sm rounded-sm border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-label text-label-sm disabled:opacity-50"
                                  >
                                    Pasang {dep.name}
                                  </button>
                                )}
                              </>
                            )}
                          </div>
                        ))}
                      </div>
                    </div>
                  )}

                  <div className="flex flex-wrap items-center justify-between gap-sm pt-xs border-t border-light-outline-variant dark:border-dark-outline-variant">
                    <div className="flex items-center gap-1.5 font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      <ShieldCheck className="w-4 h-4 shrink-0 text-light-primary dark:text-dark-primary" aria-hidden="true" />
                      <span className="font-mono text-[12px]">
                        Data aman di {app.data_dir}
                      </span>
                    </div>

                    <div className="flex flex-wrap items-center gap-xs">
                      {!app.installed ? (
                        <button
                          type="button"
                          onClick={() => handleInstallOrUpdate(app.slug, false)}
                          disabled={!canInstall || busySlug === app.slug}
                          className="inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-50"
                        >
                          <Download className="w-4 h-4" aria-hidden="true" />
                          <span>
                            {!app.arch_compatible ? 'Khusus ARM64' : 'Pasang'}
                          </span>
                        </button>
                      ) : (
                        <>
                          <button
                            type="button"
                            onClick={() => onOpenInstalledApp(app.slug)}
                            className="inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                          >
                            <span>Buka di Kantor</span>
                          </button>

                          {isAdmin && (
                            <>
                              <button
                                type="button"
                                onClick={() => handleInstallOrUpdate(app.slug, true)}
                                disabled={!canInstall || busySlug === app.slug}
                                className="inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-label text-label-sm disabled:opacity-50"
                              >
                                <RefreshCw className="w-4 h-4" aria-hidden="true" />
                                <span>Perbarui</span>
                              </button>
                              <button
                                type="button"
                                onClick={() =>
                                  handleControl(app.slug, app.running ? 'stop' : 'start')
                                }
                                disabled={isSafeMode || busySlug === app.slug}
                                className="inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-label text-label-sm disabled:opacity-50"
                              >
                                {app.running ? (
                                  <>
                                    <Square className="w-4 h-4" aria-hidden="true" />
                                    <span>Stop</span>
                                  </>
                                ) : (
                                  <>
                                    <Play className="w-4 h-4" aria-hidden="true" />
                                    <span>Start</span>
                                  </>
                                )}
                              </button>
                              <button
                                type="button"
                                onClick={() => {
                                  setUninstallTarget(app);
                                  setPurgeData(false);
                                  setConfirmSlug('');
                                }}
                                disabled={isSafeMode || busySlug === app.slug}
                                className="inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-danger dark:border-dark-danger text-light-danger dark:text-dark-danger font-label text-label-sm disabled:opacity-50"
                              >
                                <Trash2 className="w-4 h-4" aria-hidden="true" />
                                <span>Copot</span>
                              </button>
                            </>
                          )}
                        </>
                      )}

                      {app.is_custom && isAdmin && (
                        <button
                          type="button"
                          onClick={() => handleDeleteCustom(app.slug)}
                          disabled={busySlug === app.slug}
                          className="inline-flex items-center gap-1 min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline text-light-on-surface-variant dark:text-dark-on-surface-variant font-label text-label-sm"
                        >
                          <X className="w-4 h-4" aria-hidden="true" />
                          <span>Hapus Entri</span>
                        </button>
                      )}
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      {uninstallTarget && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="uninstall-dialog-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-lg bg-black/60"
        >
          <div className="w-full max-w-md cel-card bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline rounded-card p-lg space-y-md">
            <div className="flex items-start justify-between gap-sm">
              <h3
                id="uninstall-dialog-title"
                className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface"
              >
                Copot {uninstallTarget.name}?
              </h3>
              <button
                type="button"
                onClick={() => setUninstallTarget(null)}
                aria-label="Tutup dialog copot aplikasi"
                className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
              >
                <X className="w-5 h-5" aria-hidden="true" />
              </button>
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant leading-relaxed">
              Secara default, hanya binary, service systemd, dan tile launcher yang dihapus. Data di{' '}
              <code className="font-mono">{uninstallTarget.data_dir}</code> dan{' '}
              <code className="font-mono">{uninstallTarget.hdd_dir}</code> tetap aman.
            </p>
            <label
              htmlFor="purge-data-check"
              className="flex items-start gap-sm p-sm rounded-sm border border-light-danger dark:border-dark-danger font-body text-card-subtitle text-light-danger dark:text-dark-danger"
            >
              <input
                id="purge-data-check"
                type="checkbox"
                checked={purgeData}
                onChange={(e) => setPurgeData(e.target.checked)}
                className="w-5 h-5 mt-0.5 shrink-0"
              />
              <span>
                Hapus permanen data di {uninstallTarget.data_dir} (folder {uninstallTarget.hdd_dir} tetap tidak disentuh).
              </span>
            </label>
            {purgeData && (
              <div>
                <label
                  htmlFor="confirm-slug-input"
                  className="block font-label text-label-sm text-light-on-surface dark:text-dark-on-surface mb-1"
                >
                  Ketik <code className="font-mono">{uninstallTarget.slug}</code> untuk konfirmasi ganda:
                </label>
                <input
                  id="confirm-slug-input"
                  value={confirmSlug}
                  onChange={(e) => setConfirmSlug(e.target.value)}
                  className="w-full min-h-[44px] px-md rounded-input bg-light-surface-container-low dark:bg-dark-surface-container border border-light-danger dark:border-dark-danger text-light-on-surface dark:text-dark-on-surface font-mono text-body-md"
                />
              </div>
            )}
            <div className="flex flex-wrap justify-end gap-sm pt-xs">
              <button
                type="button"
                onClick={() => setUninstallTarget(null)}
                className="min-h-[44px] px-lg rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
              >
                Batal
              </button>
              <button
                type="button"
                onClick={handleConfirmUninstall}
                disabled={purgeData && confirmSlug.trim() !== uninstallTarget.slug}
                className="min-h-[44px] px-lg rounded-sm bg-light-danger text-light-on-danger dark:bg-dark-danger dark:text-dark-on-danger font-label text-label-sm disabled:opacity-50"
              >
                {purgeData ? 'Copot & Hapus Data' : 'Copot (Data Aman)'}
              </button>
            </div>
          </div>
        </div>
      )}
    </main>
  );
}
