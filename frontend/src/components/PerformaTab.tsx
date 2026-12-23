import { useMemo, useState } from 'react';
import { RefreshCw, RotateCcw } from 'lucide-react';
import {
  DashboardTile,
  MobilePerformanceResponse,
  ReverseProxyConfig,
  SystemCapsule,
  SystemInfo,
} from '../types';
import { resolveAppUrl } from '../utils/urlResolver';

type TimeRange = '15m' | '1j' | '24j';

interface PerformaTabProps {
  perf: MobilePerformanceResponse | null;
  capsule?: SystemCapsule;
  tiles?: DashboardTile[];
  reverseProxy?: ReverseProxyConfig | null;
  systemInfo?: SystemInfo | null;
  loading: boolean;
  loadError: string | null;
  onRefresh: () => Promise<void>;
}

const RANGE_SUBTITLES: Record<TimeRange, string> = {
  '15m': 'Sampel tiap 10 detik (15 menit terakhir)',
  '1j': 'Sampel tiap 1 menit (1 jam terakhir)',
  '24j': 'Sampel tiap 10 menit (24 jam terakhir)',
};

function formatUptime(hours: number): string {
  const days = Math.floor(hours / 24);
  const rem = hours % 24;
  if (days > 0) {
    return `${days}h ${rem.toString().padStart(2, '0')}j`;
  }
  return `${hours}j`;
}

export function PerformaTab({
  perf,
  capsule,
  tiles = [],
  reverseProxy = null,
  systemInfo = null,
  loading,
  loadError,
  onRefresh,
}: PerformaTabProps) {
  const [range, setRange] = useState<TimeRange>('15m');
  const [refreshing, setRefreshing] = useState(false);

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      await onRefresh();
    } finally {
      setTimeout(() => setRefreshing(false), 380);
    }
  };

  const cpu = perf?.cpu_percent ?? capsule?.cpu_percent ?? 0;
  const cpuTemp = perf?.cpu_temp_c ?? capsule?.cpu_temp_c ?? null;
  const cpuCores = perf?.cpu_cores ?? capsule?.cpu_cores ?? 1;
  const ramPct = perf?.ram_percent ?? capsule?.ram_percent ?? 0;
  const ramUsed = perf?.ram_used_mb ?? capsule?.ram_used_mb ?? 0;
  const ramTotal = perf?.ram_total_mb ?? capsule?.ram_total_mb ?? 0;
  const load1 = perf?.load_avg_1 ?? capsule?.load_avg_1 ?? 0;
  const load5 = perf?.load_avg_5 ?? capsule?.load_avg_5 ?? 0;
  const uptimeHours = perf?.uptime_hours ?? capsule?.uptime_hours ?? 0;

  const disks = perf?.disks ?? [];
  const primaryDisk = disks.find((d) => d.mount === '/') || disks[0];
  const diskPct =
    primaryDisk && primaryDisk.total_gb > 0
      ? (primaryDisk.used_gb / primaryDisk.total_gb) * 100
      : 0;

  const cpuBadge =
    cpu >= 85
      ? { label: 'Tinggi', cls: 'text-light-tertiary dark:text-dark-tertiary' }
      : cpu >= 60
      ? { label: 'Sibuk', cls: 'text-light-secondary dark:text-dark-secondary' }
      : { label: 'Normal', cls: 'text-light-primary dark:text-dark-primary' };

  const samples = perf?.history?.[range] ?? [];

  const sparkData = useMemo(() => {
    if (samples.length < 2) return null;
    const width = 320;
    const height = 72;
    const padY = 8;
    const usableH = height - padY * 2;
    const stepX = width / (samples.length - 1);

    let min = 100;
    let max = 0;
    let sum = 0;

    const coords = samples.map((s, idx) => {
      const val = Math.max(0, Math.min(100, s.cpu_percent));
      if (val < min) min = val;
      if (val > max) max = val;
      sum += val;
      const x = +(idx * stepX).toFixed(1);
      const y = +(height - padY - (val / 100) * usableH).toFixed(1);
      return { x, y };
    });

    const pointsAttr = coords.map((c) => `${c.x},${c.y}`).join(' ');
    const last = coords[coords.length - 1];
    return {
      pointsAttr,
      lastX: last.x,
      lastY: last.y,
      min,
      max,
      avg: sum / samples.length,
    };
  }, [samples]);

  if (loadError && !perf) {
    return (
      <main id="perf-content-area" className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-tertiary dark:border-dark-tertiary rounded-card p-xl text-center space-y-md">
        <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
          Gagal memuat data performa
        </p>
        <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          {loadError}
        </p>
        <button
          type="button"
          onClick={handleRefresh}
          className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
        >
          <RotateCcw className="w-4 h-4" aria-hidden="true" />
          <span>Coba Lagi</span>
        </button>
      </main>
    );
  }

  return (
    <main id="perf-content-area" className="flex flex-col gap-section-gap">
      {/* Timeframe + Refresh */}
      <div className="flex items-center justify-between gap-sm">
        <div className="flex items-center gap-xs" role="tablist" aria-label="Rentang waktu metrik">
          {(['15m', '1j', '24j'] as TimeRange[]).map((r) => {
            const active = range === r;
            return (
              <button
                key={r}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setRange(r)}
                className={`min-h-[44px] px-md py-1 rounded-pill font-label text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:scale-[0.96] transition-[transform,colors] duration-filter-switch ease-filter-switch ${
                  active
                    ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                    : 'bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface-variant dark:text-dark-on-surface-variant border border-light-outline dark:border-dark-outline hover:text-light-on-surface dark:hover:text-dark-on-surface'
                }`}
              >
                {r}
              </button>
            );
          })}
        </div>

        <button
          id="refresh-btn"
          type="button"
          onClick={handleRefresh}
          disabled={refreshing}
          className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-md py-1.5 rounded-pill bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface dark:text-dark-on-surface border border-light-outline dark:border-dark-outline font-label text-label-sm hover:border-light-primary dark:hover:border-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press disabled:opacity-60"
        >
          <RefreshCw
            className={`w-4 h-4 text-light-primary dark:text-dark-primary ${
              refreshing ? 'animate-spin-once' : ''
            }`}
            aria-hidden="true"
          />
          <span>Segarkan</span>
        </button>
      </div>

      {/* 2x2 (or 4-col desktop) Hardware Metrics */}
      {loading && !perf ? (
        <div className="grid grid-cols-2 md:grid-cols-4 gap-grid-gap">
          {[0, 1, 2, 3].map((i) => (
            <div
              key={i}
              className="min-h-[104px] rounded-telemetry bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-card-padding"
            >
              <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Memuat...
              </span>
            </div>
          ))}
        </div>
      ) : (
        <section
          aria-label="Ringkasan perangkat keras"
          className="grid grid-cols-2 md:grid-cols-4 gap-grid-gap items-stretch"
        >
          <article className="animate-anime-pop bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry p-card-padding flex flex-col justify-between gap-sm">
            <div className="flex items-center justify-between gap-xs">
              <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                CPU
              </span>
              <span className={`font-label text-label-sm ${cpuBadge.cls}`}>{cpuBadge.label}</span>
            </div>
            <div>
              <p className="font-mono text-telemetry-value text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {cpu.toFixed(0)}%
              </p>
              <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums mt-xs">
                {cpuTemp != null ? `${cpuTemp.toFixed(1)}°C · ` : ''}
                {cpuCores} Core
              </p>
            </div>
          </article>

          <article
            style={{ animationDelay: '40ms' }}
            className="animate-anime-pop bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry p-card-padding flex flex-col justify-between gap-sm"
          >
            <div className="flex items-center justify-between gap-xs">
              <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                RAM
              </span>
              <span className="font-mono text-telemetry-mono-sm text-light-secondary dark:text-dark-secondary tabular-nums">
                {ramPct.toFixed(0)}%
              </span>
            </div>
            <div>
              <p className="font-mono text-telemetry-value text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {ramUsed} / {ramTotal} MB
              </p>
              <div className="w-full h-1.5 bg-light-surface-container-high dark:bg-dark-surface-container-high rounded-full overflow-hidden mt-sm">
                <div
                  className="h-full bg-light-secondary dark:bg-dark-secondary rounded-full transition-[width] duration-telemetry-update ease-telemetry-update"
                  style={{ width: `${Math.min(100, ramPct)}%` }}
                />
              </div>
            </div>
          </article>

          <article
            style={{ animationDelay: '80ms' }}
            className="animate-anime-pop bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry p-card-padding flex flex-col justify-between gap-sm"
          >
            <div className="flex items-center justify-between gap-xs">
              <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Penyimpanan
              </span>
              <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary tabular-nums">
                {diskPct.toFixed(0)}%
              </span>
            </div>
            <div>
              <p className="font-mono text-telemetry-value text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {primaryDisk
                  ? `${primaryDisk.used_gb.toFixed(1)} / ${primaryDisk.total_gb.toFixed(0)} GB`
                  : '-- / -- GB'}
              </p>
              <div className="w-full h-1.5 bg-light-surface-container-high dark:bg-dark-surface-container-high rounded-full overflow-hidden mt-sm">
                <div
                  className="h-full bg-light-primary dark:bg-dark-primary rounded-full transition-[width] duration-telemetry-update ease-telemetry-update"
                  style={{ width: `${Math.min(100, diskPct)}%` }}
                />
              </div>
            </div>
          </article>

          <article
            style={{ animationDelay: '120ms' }}
            className="animate-anime-pop bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry p-card-padding flex flex-col justify-between gap-sm"
          >
            <div className="flex items-center justify-between gap-xs">
              <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Uptime
              </span>
              <span className="w-2.5 h-2.5 rounded-full bg-light-primary dark:bg-status-live" aria-hidden="true" />
            </div>
            <div>
              <p className="font-mono text-telemetry-value text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {formatUptime(uptimeHours)}
              </p>
              <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums mt-xs">
                Load {load1.toFixed(2)} · {load5.toFixed(2)}
              </p>
            </div>
          </article>
        </section>
      )}

      {/* Real CPU History SVG Sparkline */}
      <section
        aria-label="Riwayat beban CPU"
        style={{ animationDelay: '150ms' }}
        className="animate-anime-pop bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry p-card-padding flex flex-col gap-md"
      >
        <div className="flex items-center justify-between gap-sm">
          <div className="min-w-0">
            <h2 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Beban CPU &amp; Termal
            </h2>
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {RANGE_SUBTITLES[range]}
            </p>
          </div>
          <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary tabular-nums shrink-0">
            {cpuBadge.label} · {cpuTemp != null ? `${cpuTemp.toFixed(1)}°C` : `${cpu.toFixed(0)}%`}
          </span>
        </div>

        <div className="bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-sm p-sm">
          {sparkData ? (
            <div className="space-y-xs">
              <svg
                key={range}
                viewBox="0 0 320 72"
                className="w-full h-[72px] overflow-visible"
                role="img"
                aria-label={`Grafik beban CPU rentang ${range}`}
              >
                <line
                  x1="0"
                  y1="18"
                  x2="320"
                  y2="18"
                  stroke="currentColor"
                  className="text-light-outline-variant dark:text-dark-outline-variant"
                  strokeWidth="1"
                  strokeDasharray="3 3"
                />
                <line
                  x1="0"
                  y1="45"
                  x2="320"
                  y2="45"
                  stroke="currentColor"
                  className="text-light-outline-variant dark:text-dark-outline-variant"
                  strokeWidth="1"
                  strokeDasharray="3 3"
                />
                <polyline
                  className="text-light-primary dark:text-dark-primary"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="2.2"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  points={sparkData.pointsAttr}
                />
                <circle
                  cx={sparkData.lastX}
                  cy={sparkData.lastY}
                  r="3.5"
                  className="fill-light-primary dark:fill-dark-primary"
                />
              </svg>
              <div className="flex items-center justify-between font-mono text-[11px] text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
                <span>Min {sparkData.min.toFixed(0)}%</span>
                <span>Rata-rata {sparkData.avg.toFixed(1)}%</span>
                <span>Puncak {sparkData.max.toFixed(0)}%</span>
              </div>
            </div>
          ) : (
            <div className="py-md text-center space-y-xs">
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Mengumpulkan sampel telemetri nyata ({samples.length}/2 titik awal)
              </p>
              <p className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary tabular-nums">
                Pembacaan saat ini: {cpu.toFixed(1)}%
              </p>
            </div>
          )}
        </div>
      </section>

      {/* Multi-disk storage detail when > 1 partition */}
      {disks.length > 1 && (
        <section aria-label="Partisi penyimpanan" className="flex flex-col gap-md">
          <div className="flex items-center justify-between gap-sm">
            <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Partisi Penyimpanan
            </h2>
            <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
              {disks.length} partisi
            </span>
          </div>

          <div className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry p-card-padding space-y-md">
            {disks.map((d) => {
              const pct = d.total_gb > 0 ? (d.used_gb / d.total_gb) * 100 : 0;
              return (
                <div key={d.mount} className="space-y-xs">
                  <div className="flex items-center justify-between gap-sm font-mono text-telemetry-mono-sm tabular-nums">
                    <span className="text-light-on-surface dark:text-dark-on-surface truncate">
                      {d.mount}
                    </span>
                    <span className="text-light-on-surface-variant dark:text-dark-on-surface-variant shrink-0">
                      {d.used_gb.toFixed(1)} / {d.total_gb.toFixed(0)} GB ({pct.toFixed(0)}%)
                    </span>
                  </div>
                  <div className="w-full h-1.5 bg-light-surface-container-high dark:bg-dark-surface-container-high rounded-full overflow-hidden">
                    <div
                      className="h-full bg-light-primary dark:bg-dark-primary rounded-full"
                      style={{ width: `${Math.min(100, pct)}%` }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Active Processes Memory Footprint */}
      <section aria-label="Konsumsi memori layanan" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Konsumsi Layanan
          </h2>
          <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
            {perf?.top_processes?.length ?? 0} proses · {perf?.os_name || 'Linux'}
          </span>
        </div>

        <div className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry divide-y divide-light-outline-variant dark:divide-dark-outline-variant overflow-hidden">
          {!perf?.top_processes || perf.top_processes.length === 0 ? (
            <div className="px-card-padding py-lg text-center font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Belum ada proses aktif dengan pemakaian memori terukur.
            </div>
          ) : (
            perf.top_processes.map((p, idx) => (
              <div
                key={`${p.name}-${idx}`}
                className="flex items-center justify-between gap-md px-card-padding py-md"
              >
                <div className="flex items-center gap-md min-w-0">
                  <span
                    className="w-2.5 h-2.5 rounded-full bg-light-primary dark:bg-status-live shrink-0"
                    aria-hidden="true"
                  />
                  <div className="min-w-0">
                    <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                      {p.name}
                    </p>
                    <p className="font-mono text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
                      CPU {p.cpu_percent.toFixed(1)}%
                    </p>
                  </div>
                </div>
                <span className="font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface tabular-nums shrink-0">
                  {p.memory_mb} MB
                </span>
              </div>
            ))
          )}
        </div>
      </section>

      {/* Network Route Topology Summary */}
      <section aria-label="Alur rute dan topologi jaringan" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Alur Rute &amp; Topologi Jaringan
          </h2>
          <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
            {reverseProxy?.enabled && reverseProxy.base_domain?.trim()
              ? `Subdomain (${reverseProxy.engine})`
              : 'Direct Port'}
          </span>
        </div>

        <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-card-padding space-y-md">
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-sm font-body text-card-subtitle">
            <div className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant">
              <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                1. Jaringan Akses
              </p>
              <p className="font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface mt-xs">
                {capsule?.tailscale_ip || systemInfo?.tailscale_ip
                  ? `Tailscale (${capsule?.tailscale_ip || systemInfo?.tailscale_ip})`
                  : `LAN (${capsule?.lan_ip || systemInfo?.lan_ip || '127.0.0.1'})`}
              </p>
            </div>
            <div className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant">
              <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                2. Jalur Reroute
              </p>
              <p className="font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface mt-xs">
                {reverseProxy?.enabled && reverseProxy.base_domain?.trim()
                  ? `*.${reverseProxy.base_domain} (${reverseProxy.scheme})`
                  : `Direct Port (:${capsule?.active_port ?? systemInfo?.active_port ?? 1001})`}
              </p>
            </div>
            <div className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant">
              <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                3. Wadah Aplikasi
              </p>
              <p className="font-mono text-telemetry-mono-sm text-light-on-surface dark:text-dark-on-surface mt-xs">
                Bumiayu Hall v{capsule?.version ?? systemInfo?.version ?? '2.0.00'}
              </p>
            </div>
          </div>

          {tiles.length === 0 ? (
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Belum ada aplikasi terdaftar dalam rute. Pasang aplikasi lewat tab Katalog atau tambahkan di Pengaturan.
            </p>
          ) : (
            <div className="divide-y divide-light-outline-variant dark:divide-dark-outline-variant border border-light-outline-variant dark:border-dark-outline-variant rounded-sm bg-light-surface dark:bg-dark-surface overflow-hidden">
              {tiles.map((t) => {
                const resolved = resolveAppUrl(t, reverseProxy);
                const isLive = (t.status || 'Live') === 'Live';
                return (
                  <div
                    key={t.id}
                    className="flex flex-wrap items-center justify-between gap-sm px-md py-sm"
                  >
                    <div className="flex items-center gap-sm min-w-0">
                      <span
                        className={`w-2 h-2 rounded-full shrink-0 ${
                          isLive
                            ? 'bg-light-primary dark:bg-status-live'
                            : 'bg-light-tertiary dark:bg-status-warn'
                        }`}
                        aria-hidden="true"
                      />
                      <span className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                        {t.name}
                      </span>
                    </div>
                    <span className="font-mono text-[12px] text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
                      {resolved.displayLabel} ({t.status || 'Live'})
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </section>
    </main>
  );
}
