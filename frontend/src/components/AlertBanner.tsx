import { AlertTriangle, X } from 'lucide-react';
import { DashboardTile, MobilePerformanceResponse, SystemCapsule } from '../types';

export interface ServerAlertItem {
  id: string;
  severity: 'warn' | 'danger';
  message: string;
}

export function computeServerAlerts(
  capsule?: SystemCapsule | null,
  perf?: MobilePerformanceResponse | null,
  tiles: DashboardTile[] = []
): ServerAlertItem[] {
  const alerts: ServerAlertItem[] = [];

  const temp = capsule?.cpu_temp_c ?? perf?.cpu_temp_c ?? null;
  if (temp != null && temp >= 75) {
    alerts.push({
      id: `temp-${Math.floor(temp / 5) * 5}`,
      severity: temp >= 85 ? 'danger' : 'warn',
      message: `Suhu CPU tinggi (${temp.toFixed(1)}°C). Periksa ventilasi atau proses terberat.`,
    });
  }

  const rootDisk = perf?.disks?.find((d) => d.mount === '/') ?? perf?.disks?.[0];
  if (rootDisk && rootDisk.total_gb > 0) {
    const pct = (rootDisk.used_gb / rootDisk.total_gb) * 100;
    if (pct > 90) {
      alerts.push({
        id: `disk-${Math.floor(pct)}`,
        severity: pct >= 95 ? 'danger' : 'warn',
        message: `Penyimpanan ${rootDisk.mount} hampir penuh (${pct.toFixed(0)}%, ${rootDisk.used_gb.toFixed(1)} / ${rootDisk.total_gb.toFixed(0)} GB).`,
      });
    }
  }

  const downTiles = tiles.filter(
    (t) => t.status === 'Down' || t.status === 'Offline' || t.status === 'Stopped'
  );
  if (downTiles.length > 0) {
    const names = downTiles
      .slice(0, 3)
      .map((t) => t.name)
      .join(', ');
    const more = downTiles.length > 3 ? ` +${downTiles.length - 3}` : '';
    alerts.push({
      id: `down-${downTiles.map((t) => t.slug).sort().join(',')}`,
      severity: 'warn',
      message: `${downTiles.length} layanan tidak aktif: ${names}${more}.`,
    });
  }

  return alerts;
}

interface AlertBannerProps {
  alerts: ServerAlertItem[];
  dismissedIds: string[];
  onDismiss: (id: string) => void;
}

export function AlertBanner({ alerts, dismissedIds, onDismiss }: AlertBannerProps) {
  const visible = alerts.filter((a) => !dismissedIds.includes(a.id));
  if (visible.length === 0) return null;

  return (
    <section aria-label="Peringatan sistem" className="space-y-xs">
      {visible.map((alert) => {
        const isDanger = alert.severity === 'danger';
        return (
          <div
            key={alert.id}
            role="alert"
            className={`flex items-center justify-between gap-sm pl-md pr-xs py-xs rounded-sm border bg-light-surface-container-low dark:bg-dark-surface-container-low ${
              isDanger
                ? 'border-light-danger dark:border-dark-danger text-light-danger dark:text-dark-danger'
                : 'border-light-tertiary dark:border-dark-tertiary text-light-tertiary dark:text-dark-tertiary'
            }`}
          >
            <div className="flex items-center gap-xs min-w-0">
              <AlertTriangle className="w-4 h-4 shrink-0" aria-hidden="true" />
              <p className="font-body text-card-subtitle leading-snug">
                {alert.message}
              </p>
            </div>
            <button
              type="button"
              onClick={() => onDismiss(alert.id)}
              aria-label={`Tutup peringatan: ${alert.message}`}
              className="shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface"
            >
              <X className="w-4 h-4" aria-hidden="true" />
            </button>
          </div>
        );
      })}
    </section>
  );
}
