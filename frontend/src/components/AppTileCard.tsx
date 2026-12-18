import { memo } from 'react';
import { ArrowUpRight } from 'lucide-react';
import { DashboardTile, ReverseProxyConfig } from '../types';
import { resolveAppUrl } from '../utils/urlResolver';
import { AppLogo } from './AppLogo';

interface AppTileCardProps {
  tile: DashboardTile;
  reverseProxy?: ReverseProxyConfig | null;
  isAdmin: boolean;
  isEnabled: boolean;
  iconCacheBust?: number;
  animIndex?: number;
  onToggleService: (slug: string, next: boolean) => void;
}

export const AppTileCard = memo(function AppTileCard({
  tile,
  reverseProxy,
  isAdmin,
  isEnabled,
  iconCacheBust,
  animIndex = 0,
  onToggleService,
}: AppTileCardProps) {
  const resolved = resolveAppUrl(tile, reverseProxy);
  const statusStr = tile.status || 'Live';
  const isLive = statusStr === 'Live';
  const isWarn = statusStr === 'Unhealthy';
  const showMastermindToggle = isAdmin && Boolean(tile.mastermind_managed);

  const statusLabel = isLive
    ? 'Live'
    : statusStr === 'Unhealthy'
    ? 'Cek'
    : statusStr === 'Stopped'
    ? 'Stop'
    : 'Offline';

  return (
    <div
      style={{ animationDelay: `${Math.min(animIndex, 8) * 35}ms` }}
      className="animate-anime-pop relative h-full"
    >
      <a
        href={resolved.href}
        target="_blank"
        rel="noopener noreferrer"
        className="cel-card-interactive group h-full flex flex-col justify-between bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-card-padding hover:border-light-primary dark:hover:border-dark-primary hover:-translate-y-0.5 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press"
      >
        <div className="flex items-start justify-between gap-xs mb-lg">
          <div className="group-hover:scale-105 transition-transform duration-press ease-press">
            <AppLogo tile={tile} cacheBust={iconCacheBust} variant="tile" />
          </div>

          {!showMastermindToggle ? (
            <span
              role="status"
              className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant shrink-0"
            >
              <span
                className={`w-2 h-2 rounded-full ${
                  isLive
                    ? 'bg-status-live animate-live-breathe'
                    : isWarn
                    ? 'bg-status-warn'
                    : 'bg-light-outline dark:bg-dark-outline'
                }`}
                aria-hidden="true"
              />
              <span
                className={`font-label text-label-sm ${
                  isLive
                    ? 'text-light-primary dark:text-dark-primary'
                    : isWarn
                    ? 'text-light-tertiary dark:text-dark-tertiary'
                    : 'text-light-on-surface-variant dark:text-dark-on-surface-variant'
                }`}
              >
                {statusLabel}
              </span>
            </span>
          ) : (
            <span className="w-11 h-6 shrink-0" aria-hidden="true" />
          )}
        </div>

        <div className="flex items-end justify-between gap-xs">
          <div className="min-w-0">
            <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
              {tile.name}
            </h3>
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant truncate mt-xs">
              {tile.category}
            </p>
            <p className="font-mono text-[11px] leading-4 text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
              {resolved.displayLabel}
            </p>
          </div>
          <ArrowUpRight
            className="w-[18px] h-[18px] text-light-on-surface-variant dark:text-dark-on-surface-variant group-hover:text-light-primary dark:group-hover:text-dark-primary group-hover:translate-x-0.5 group-hover:-translate-y-0.5 shrink-0 transition-[transform,colors] duration-press ease-press"
            aria-hidden="true"
          />
        </div>
      </a>

      {showMastermindToggle && (
        <button
          type="button"
          role="switch"
          aria-checked={isEnabled}
          aria-label={`Ubah status layanan ${tile.name}`}
          onClick={() => onToggleService(tile.slug, !isEnabled)}
          className={`absolute top-4 right-4 z-10 inline-flex h-6 w-11 items-center rounded-pill border transition-colors duration-filter-switch ease-filter-switch focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary ${
            isEnabled
              ? 'bg-light-primary dark:bg-dark-primary border-light-primary dark:border-dark-primary'
              : 'bg-light-surface-container-high dark:bg-dark-surface-container-high border-light-outline-variant dark:border-dark-outline-variant'
          }`}
        >
          <span
            className={`inline-block h-4 w-4 rounded-full transition-transform duration-filter-switch ease-filter-switch ${
              isEnabled
                ? 'translate-x-6 bg-light-on-primary dark:bg-dark-on-primary'
                : 'translate-x-1 bg-light-on-surface-variant dark:bg-dark-on-surface-variant'
            }`}
          />
        </button>
      )}
    </div>
  );
});
