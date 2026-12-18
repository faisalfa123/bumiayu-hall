import { useEffect, useState } from 'react';
import {
  BellRing,
  CheckCircle2,
  Globe,
  Layers,
  Lock,
  Pause,
  Play,
  Plus,
  Server,
  X,
  Zap,
} from 'lucide-react';
import {
  AppConfig,
  DashboardTile,
  MastermindConnectionStatus,
  SystemCapsule,
  SystemInfo,
  TileItem,
} from '../types';
import { normalizeTargetUrl, resolveAppUrl } from '../utils/urlResolver';

interface Topology3DTabProps {
  config: AppConfig;
  tiles: DashboardTile[];
  capsule?: SystemCapsule;
  systemInfo: SystemInfo | null;
  mastermindStatus?: MastermindConnectionStatus | null;
  osName?: string;
  liteMode: boolean;
  onSaveConfig: (cfg: AppConfig) => Promise<void>;
}

function FlowConnector({ label, delayMs = 0, secondary = false }: { label: string; delayMs?: number; secondary?: boolean }) {
  return (
    <div className="flex items-center justify-center gap-sm py-1">
      <svg
        viewBox="0 0 24 32"
        className={`w-5 h-7 ${
          secondary
            ? 'text-light-secondary dark:text-dark-secondary'
            : 'text-light-primary dark:text-dark-primary'
        }`}
        aria-hidden="true"
      >
        <line
          x1="12"
          y1="0"
          x2="12"
          y2="26"
          stroke="currentColor"
          strokeWidth="2"
          strokeDasharray="4 4"
          className="animate-flow-dash"
        />
        <polyline
          points="7,21 12,27 17,21"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <circle
          cx="12"
          cy="4"
          r="3"
          fill="currentColor"
          className="animate-packet-drop"
          style={delayMs ? { animationDelay: `${delayMs}ms` } : undefined}
        />
      </svg>
      <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
        {label}
      </span>
    </div>
  );
}

export function Topology3DTab({
  config,
  tiles,
  capsule,
  systemInfo,
  mastermindStatus,
  osName,
  liteMode,
  onSaveConfig,
}: Topology3DTabProps) {
  const [flowPlaying, setFlowPlaying] = useState(true);
  const [currentStep, setCurrentStep] = useState(0);
  const [quickName, setQuickName] = useState('');
  const [quickTarget, setQuickTarget] = useState('');
  const [quickCat, setQuickCat] = useState('Server Lokal');
  const [quickBusy, setQuickBusy] = useState(false);
  const [quickFeedback, setQuickFeedback] = useState('');
  const [subscribed, setSubscribed] = useState(
    () => localStorage.getItem('bumiayu-3d-notify') === 'true'
  );
  const [bellAnimating, setBellAnimating] = useState(false);

  useEffect(() => {
    const reduced =
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (!flowPlaying || liteMode || reduced) return;

    const timer = setInterval(() => {
      setCurrentStep((prev) => (prev + 1) % 6);
    }, 1400);
    return () => clearInterval(timer);
  }, [flowPlaying, liteMode]);

  const tailscaleIp = capsule?.tailscale_ip || systemInfo?.tailscale_ip;
  const lanIp = capsule?.lan_ip || systemInfo?.lan_ip;
  const activeHost = tailscaleIp || lanIp || window.location.hostname || '127.0.0.1';
  const hostname = capsule?.hostname || 'Server';
  const activePort = capsule?.active_port ?? systemInfo?.active_port ?? 1001;

  const rp = config.reverse_proxy;
  const rpActive = Boolean(rp?.enabled && rp.base_domain?.trim());

  const mmLabel =
    mastermindStatus?.status === 'connected'
      ? 'Mastermind Terhubung'
      : mastermindStatus?.status === 'token_missing'
      ? 'Mastermind Opsional'
      : mastermindStatus?.status || 'Siap';

  const handleQuickAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedName = quickName.trim();
    const normalizedUrl = normalizeTargetUrl(quickTarget);
    if (!trimmedName || !normalizedUrl) {
      setQuickFeedback('Isi nama aplikasi dan alamat port (mis. 127.0.0.1:8096).');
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
      target_url: normalizedUrl,
      public_url: null,
      icon: 'globe',
      color: '#076453',
      size: 'medium',
      category: quickCat,
    };

    setQuickBusy(true);
    setQuickFeedback('');
    try {
      await onSaveConfig({ ...config, tiles: [...config.tiles, newTile] });
      setQuickName('');
      setQuickTarget('');
      setQuickFeedback(`"${newTile.name}" ditambahkan ke alur & dashboard.`);
    } catch {
      setQuickFeedback('Gagal menyimpan aplikasi baru.');
    } finally {
      setQuickBusy(false);
    }
  };

  const handleRemove = async (id: string) => {
    await onSaveConfig({
      ...config,
      tiles: config.tiles.filter((t) => t.id !== id),
    });
  };

  const handleToggleNotify = () => {
    const next = !subscribed;
    setSubscribed(next);
    try {
      localStorage.setItem('bumiayu-3d-notify', next ? 'true' : 'false');
    } catch {}
    setBellAnimating(true);
    setTimeout(() => setBellAnimating(false), 380);
  };

  const stepActiveClass = (idx: number) =>
    currentStep === idx
      ? 'ring-2 ring-light-primary dark:ring-dark-primary -translate-y-0.5'
      : '';

  return (
    <main className="flex flex-col gap-section-gap">
      <section aria-label="Topologi alur kerja aplikasi" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <div>
            <h2 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Topologi Alur Kerja
            </h2>
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Aliran permintaan hingga respon balik
            </p>
          </div>
          <div className="flex items-center gap-xs shrink-0">
            <button
              type="button"
              onClick={() => setFlowPlaying((p) => !p)}
              aria-label={flowPlaying ? 'Jeda simulasi aliran kerja' : 'Putar simulasi aliran kerja'}
              className="cel-card inline-flex items-center gap-1 min-h-[36px] px-sm py-1 rounded-pill bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant text-light-primary dark:text-dark-primary font-label text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[1px] transition-[transform,colors] duration-press"
            >
              {flowPlaying ? (
                <Pause className="w-3.5 h-3.5" aria-hidden="true" />
              ) : (
                <Play className="w-3.5 h-3.5" aria-hidden="true" />
              )}
              <span>{flowPlaying ? 'Live' : 'Jeda'}</span>
            </button>

            <span
              role="status"
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-pill bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant shrink-0"
            >
              <span className="w-2 h-2 rounded-full bg-status-live animate-live-breathe" aria-hidden="true" />
              <span className="font-label text-label-sm text-light-primary dark:text-dark-primary tabular-nums">
                {tiles.length} aktif
              </span>
            </span>
          </div>
        </div>

        {/* Inline Quick-Add Webapp Form wired to real config */}
        <form onSubmit={handleQuickAdd} className="space-y-xs">
          <div className="grid grid-cols-1 sm:grid-cols-12 gap-xs items-center">
            <div className="sm:col-span-4">
              <label htmlFor="topo-app-name" className="sr-only">
                Nama webapp baru
              </label>
              <input
                id="topo-app-name"
                type="text"
                value={quickName}
                onChange={(e) => setQuickName(e.target.value)}
                placeholder="Nama (mis. Jellyfin)"
                className="w-full bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-input px-md py-sm font-body text-body-md text-light-on-surface dark:text-dark-on-surface placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant focus:outline-none focus:border-light-primary dark:focus:border-dark-primary focus:ring-1 focus:ring-light-primary dark:focus:ring-dark-primary"
              />
            </div>

            <div className="sm:col-span-4">
              <label htmlFor="topo-app-target" className="sr-only">
                Port atau alamat target
              </label>
              <input
                id="topo-app-target"
                type="text"
                value={quickTarget}
                onChange={(e) => setQuickTarget(e.target.value)}
                placeholder="127.0.0.1:8096"
                className="w-full bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-input px-md py-sm font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant focus:outline-none focus:border-light-primary dark:focus:border-dark-primary focus:ring-1 focus:ring-light-primary dark:focus:ring-dark-primary"
              />
            </div>

            <div className="sm:col-span-4 flex items-center gap-xs">
              <label htmlFor="topo-app-cat" className="sr-only">
                Kategori server
              </label>
              <select
                id="topo-app-cat"
                value={quickCat}
                onChange={(e) => setQuickCat(e.target.value)}
                className="flex-1 min-w-0 bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-input px-sm py-sm font-label text-label-sm text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
              >
                <option value="Server Lokal">Lokal</option>
                <option value="Server MA">MA</option>
                <option value="Server Home">Home</option>
              </select>

              <button
                type="submit"
                disabled={quickBusy}
                className="cel-card shrink-0 inline-flex items-center justify-center gap-xs min-h-[40px] px-md py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm hover:-translate-y-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press disabled:opacity-60"
              >
                <Plus className="w-4 h-4" aria-hidden="true" />
                <span>Tambah</span>
              </button>
            </div>
          </div>
          {quickFeedback && (
            <p className="font-body text-card-subtitle text-light-primary dark:text-dark-primary">
              {quickFeedback}
            </p>
          )}
        </form>

        {/* 6-Stage Workflow Pipeline */}
        <div className="flex flex-col">
          {/* Stage 1 */}
          <article
            data-flow-step="0"
            className={`cel-card rounded-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-card-padding transition-[transform,colors,border-color] duration-300 ${stepActiveClass(0)}`}
          >
            <div className="flex items-start justify-between gap-sm">
              <div className="flex items-center gap-md min-w-0">
                <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-center text-light-secondary dark:text-dark-secondary">
                  <Globe className="w-5 h-5" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="font-label text-label-sm text-light-secondary dark:text-dark-secondary">
                    1 · Permintaan Masuk
                  </p>
                  <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    Pengguna → {tailscaleIp ? 'Internet' : 'Jaringan LAN'}
                  </h3>
                </div>
              </div>
              {currentStep === 0 && (
                <span className="px-2 py-0.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm shrink-0">
                  Aktif
                </span>
              )}
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-sm">
              Pengguna memilih aplikasi dari Bumiayu Hall untuk dibuka secara native di tab baru.
            </p>
          </article>

          <FlowConnector
            label={tailscaleIp ? 'Dikunci & dibuatkan terowongan' : 'Menuju jaringan lokal'}
            delayMs={0}
          />

          {/* Stage 2 */}
          <article
            data-flow-step="1"
            className={`cel-card rounded-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-secondary dark:border-dark-secondary p-card-padding transition-[transform,colors,border-color] duration-300 ${stepActiveClass(1)}`}
          >
            <div className="flex items-start justify-between gap-sm">
              <div className="flex items-center gap-md min-w-0">
                <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-secondary dark:border-dark-secondary flex items-center justify-center text-light-secondary dark:text-dark-secondary">
                  <Lock className="w-5 h-5" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="font-mono text-telemetry-mono-sm text-light-secondary dark:text-dark-secondary truncate">
                    2 · {tailscaleIp ? `Tailscale · ${tailscaleIp}` : `LAN · ${activeHost}`}
                  </p>
                  <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    {tailscaleIp ? 'Terowongan Terenkripsi' : 'Jaringan Lokal Langsung'}
                  </h3>
                </div>
              </div>
              {currentStep === 1 && (
                <span className="px-2 py-0.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm shrink-0">
                  Aktif
                </span>
              )}
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-sm">
              {tailscaleIp
                ? 'Permintaan dikunci Tailscale lalu diteruskan lewat terowongan aman ke server.'
                : 'Perangkat terhubung langsung ke IP lokal server dengan latensi rendah.'}
            </p>
          </article>

          <FlowConnector label="Server menerima sinyal" delayMs={250} />

          {/* Stage 3 */}
          <article
            data-flow-step="2"
            className={`cel-card rounded-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-tertiary dark:border-dark-tertiary p-card-padding transition-[transform,colors,border-color] duration-300 ${stepActiveClass(2)}`}
          >
            <div className="flex items-start justify-between gap-sm">
              <div className="flex items-center gap-md min-w-0">
                <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-tertiary dark:border-dark-tertiary flex items-center justify-center text-light-tertiary dark:text-dark-tertiary">
                  <Server className="w-5 h-5" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="font-mono text-telemetry-mono-sm text-light-tertiary dark:text-dark-tertiary truncate">
                    3 · {hostname} ({osName || 'Linux'}) · {mmLabel}
                  </p>
                  <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    Server &amp; Backend Kelola
                  </h3>
                </div>
              </div>
              {currentStep === 2 && (
                <span className="px-2 py-0.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm shrink-0">
                  Aktif
                </span>
              )}
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-sm">
              Bumiayu Hall memantau kesehatan layanan serta menyinkronkan manifest Mastermind v2.
            </p>
          </article>

          <FlowConnector label="Resolver URL & Rute Akses" delayMs={500} />

          {/* Stage 4 */}
          <article
            data-flow-step="3"
            className={`cel-card rounded-card bg-light-surface-container dark:bg-dark-surface-container-high border-2 border-light-primary dark:border-dark-primary p-card-padding transition-[transform,colors,border-color] duration-300 ${stepActiveClass(3)}`}
          >
            <div className="flex items-start justify-between gap-sm">
              <div className="flex items-center gap-md min-w-0">
                <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary flex items-center justify-center text-light-primary dark:text-dark-primary">
                  <Layers className="w-5 h-5" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="font-label text-label-sm text-light-primary dark:text-dark-primary truncate">
                    4 · Bumiayu Hall (:{activePort})
                  </p>
                  <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    {rpActive
                      ? `Subdomain (${rp?.engine === 'nginx' ? 'Nginx' : 'Caddy'})`
                      : 'Direct Port Otomatis'}
                  </h3>
                </div>
              </div>
              {currentStep === 3 && (
                <span className="px-2 py-0.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm shrink-0">
                  Aktif
                </span>
              )}
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-sm">
              {rpActive
                ? `Mengarahkan ke subdomain *.${rp?.base_domain} dengan origin terisolasi penuh.`
                : 'Mengarahkan langsung ke port masing-masing webapp sehingga WebSocket dan Service Worker tetap utuh.'}
            </p>
          </article>

          <FlowConnector label="Panggil ⇄ Buka Webapps" delayMs={750} />

          {/* Stage 5 */}
          <div
            data-flow-step="4"
            className={`cel-card rounded-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant p-card-padding flex flex-col gap-md transition-[transform,colors,border-color] duration-300 ${stepActiveClass(4)}`}
          >
            <div className="flex items-center justify-between gap-sm">
              <div>
                <p className="font-label text-label-sm text-light-primary dark:text-dark-primary">
                  5 · Eksekusi Layanan
                </p>
                <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                  Webapps Terdaftar
                </h3>
              </div>
              {currentStep === 4 && (
                <span className="px-2 py-0.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm shrink-0">
                  Aktif
                </span>
              )}
            </div>

            {tiles.length === 0 ? (
              <div className="w-full py-md text-center">
                <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Belum ada webapp terdaftar. Gunakan form di atas untuk menambahkan.
                </p>
              </div>
            ) : (
              <div className="w-full grid grid-cols-2 md:grid-cols-3 gap-sm">
                {tiles.map((app) => {
                  const resolved = resolveAppUrl(app, rp);
                  const isLive = app.status !== 'Down' && app.status !== 'Offline';
                  return (
                    <div key={app.id} className="relative">
                      <a
                        href={resolved.href}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="flex flex-col justify-between p-sm pr-9 rounded-input bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant hover:border-light-primary dark:hover:border-dark-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary transition-colors h-full"
                      >
                        <div className="flex items-center gap-xs min-w-0">
                          <span
                            className={`w-2 h-2 rounded-full shrink-0 ${
                              isLive
                                ? 'bg-status-live animate-live-breathe'
                                : 'bg-light-outline dark:bg-dark-outline'
                            }`}
                            aria-hidden="true"
                          />
                          <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                            {app.name}
                          </p>
                        </div>
                        <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant truncate mt-xs">
                          {app.category}
                        </p>
                      </a>
                      <button
                        type="button"
                        onClick={() => handleRemove(app.id)}
                        aria-label={`Hapus ${app.name}`}
                        className="absolute top-2 right-2 inline-flex items-center justify-center w-6 h-6 rounded-full text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-tertiary dark:hover:text-dark-tertiary hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:scale-[0.9] transition-[transform,colors] duration-press"
                      >
                        <X className="w-3.5 h-3.5" aria-hidden="true" />
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          <FlowConnector
            label={tailscaleIp ? 'Webapps merespon ke Tailscale' : 'Webapps merespon ke perangkat'}
            delayMs={1000}
            secondary
          />

          {/* Stage 6 */}
          <article
            data-flow-step="5"
            className={`cel-card rounded-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-secondary dark:border-dark-secondary p-card-padding transition-[transform,colors,border-color] duration-300 ${stepActiveClass(5)}`}
          >
            <div className="flex items-start justify-between gap-sm">
              <div className="flex items-center gap-md min-w-0">
                <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-secondary dark:border-dark-secondary flex items-center justify-center text-status-live">
                  <CheckCircle2 className="w-5 h-5" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="font-label text-label-sm text-light-secondary dark:text-dark-secondary">
                    6 · Respon Balik
                  </p>
                  <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                    {tailscaleIp ? 'Tailscale → Internet → Pengguna' : 'LAN → Perangkat Pengguna'}
                  </h3>
                </div>
              </div>
              {currentStep === 5 && (
                <span className="px-2 py-0.5 rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm shrink-0">
                  Aktif
                </span>
              )}
            </div>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-sm">
              WebApp berinteraksi penuh (HTTP, WebSocket, Audio/Video) dengan origin terisolasi tanpa konflik.
            </p>
          </article>
        </div>

        <button
          type="button"
          onClick={handleToggleNotify}
          className="cel-card w-full inline-flex items-center justify-center gap-sm min-h-[44px] px-lg py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm hover:-translate-y-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press"
        >
          <BellRing
            className={`w-[18px] h-[18px] ${bellAnimating ? 'animate-bell-ring' : ''}`}
            aria-hidden="true"
          />
          <span>{subscribed ? 'Pengingat Aktif!' : 'Kabari Saat Tersedia'}</span>
        </button>
      </section>

      {/* Planned Capabilities */}
      <section aria-label="Rencana fitur" className="flex flex-col gap-md">
        <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
          Yang Sedang Disiapkan
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-grid-gap">
          <article className="animate-anime-pop cel-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-card-padding flex items-start gap-md">
            <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-center text-light-primary dark:text-dark-primary">
              <Layers className="w-5 h-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                Topologi Node Interaktif
              </h3>
              <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-xs">
                Pantau jalur Tailscale antar Server Lokal, Server MA, dan Server Home dalam satu tampilan.
              </p>
            </div>
          </article>

          <article
            style={{ animationDelay: '80ms' }}
            className="animate-anime-pop cel-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-card-padding flex items-start gap-md"
          >
            <div className="w-10 h-10 shrink-0 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-center text-light-secondary dark:text-dark-secondary">
              <Zap className="w-5 h-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
                Ramah RAM ~2 GB
              </h3>
              <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-xs">
                Dirancang dengan SVG vektor dan transisi CSS singkat agar tetap responsif di DietPi.
              </p>
            </div>
          </article>
        </div>
      </section>
    </main>
  );
}
