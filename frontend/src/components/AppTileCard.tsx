import { memo } from 'react';
import { ExternalLink, Power } from 'lucide-react';
import { DashboardTile, ReverseProxyConfig } from '../types';
import { resolveAppUrl } from '../utils/urlResolver';
import { AppLogo } from './AppLogo';

interface AppTileCardProps {
  tile: DashboardTile;
  reverseProxy?: ReverseProxyConfig | null;
  defaultOpenMode: 'office' | 'new_tab' | string;
  isAdmin: boolean;
  isEnabled: boolean;
  inOffice: boolean;
  isFocusedInOffice: boolean;
  iconCacheBust?: number;
  animIndex?: number;
  onOpenApp: (tile: DashboardTile) => void;
  onToggleService: (slug: string, next: boolean) => void;
}

export const AppTileCard = memo(function AppTileCard({
  tile,
  reverseProxy,
  defaultOpenMode,
  isAdmin,
  isEnabled,
  inOffice,
  isFocusedInOffice,
  iconCacheBust,
  animIndex = 0,
  onOpenApp,
  onToggleService,
}: AppTileCardProps) {
  const resolved = resolveAppUrl(tile, reverseProxy);
  const statusStr = tile.status || 'Live';
  const isLive = statusStr === 'Live';
  const isWarn = statusStr === 'Unhealthy';
  const showToggle =
    isAdmin &&
    Boolean(
      tile.mastermind_managed ||
        tile.managed_by === 'hall' ||
        tile.managed_by === 'legacy_systemd'
    );

  const effectiveMode = tile.open_mode || defaultOpenMode || 'office';
  const statusLabel = isLive
    ? 'Live'
    : statusStr === 'Unhealthy'
    ? 'Cek'
    : statusStr === 'Stopped'
    ? 'Stop'
    : 'Offline';

  return (
    <div
      style={{ animationDelay: `${Math.min(animIndex, 8) * 30}ms` }}
      className="animate-anime-pop cel-card-interactive h-full flex flex-col justify-between bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline rounded-card overflow-hidden hover:border-light-primary dark:hover:border-dark-primary transition-[transform,colors] duration-press ease-press"
    >
      <div className="p-card-padding pb-sm flex items-start justify-between gap-xs">
        <button
          type="button"
          onClick={() => onOpenApp(tile)}
          aria-label={
            effectiveMode === 'new_tab'
              ? `Buka ${tile.name} di tab baru`
              : `Buka ${tile.name} di Mode Kantor`
          }
          className="text-left flex items-center gap-sm min-w-0 flex-1 rounded-sm"
        >
          <AppLogo tile={tile} cacheBust={iconCacheBust} variant="tile" />
        </button>

        {showToggle ? (
          <button
            type="button"
            role="switch"
            aria-checked={isEnabled}
            aria-label={`Ubah status layanan ${tile.name}`}
            onClick={() => onToggleService(tile.slug, !isEnabled)}
            className={`ios-tap shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm border transition-colors duration-filter-switch ease-filter-switch ${
              isEnabled
                ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary border-light-primary dark:border-dark-primary'
                : 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-on-surface-variant dark:text-dark-on-surface-variant border-light-outline dark:border-dark-outline'
            }`}
          >
            <Power className="w-4 h-4" aria-hidden="true" />
          </button>
        ) : (
          <span
            role="status"
            className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant shrink-0"
          >
            <span
              className={`w-2 h-2 rounded-full ${
                isLive
                  ? 'bg-light-primary dark:bg-status-live'
                  : isWarn
                  ? 'bg-light-tertiary dark:bg-status-warn'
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
        )}
      </div>

      <button
        type="button"
        onClick={() => onOpenApp(tile)}
        className="w-full text-left px-card-padding pb-sm flex-1 min-w-0"
      >
        <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
          {tile.name}
        </h3>
        <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant truncate mt-xs">
          {tile.category}
          {inOffice ? (isFocusedInOffice ? ' · Aktif' : ' · Minimize') : ''}
        </p>
        <p className="font-mono text-[11px] leading-4 text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
          {resolved.displayLabel}
        </p>
      </button>

      <div className="px-sm pb-sm pt-xs border-t border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-xs">
        <button
          type="button"
          onClick={() => onOpenApp(tile)}
          className="ios-tap inline-flex items-center justify-center min-h-[44px] px-sm rounded-sm font-label text-label-sm text-light-primary dark:text-dark-primary hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high transition-colors flex-1"
        >
          {inOffice ? 'Lanjutkan' : effectiveMode === 'new_tab' ? 'Buka App' : 'Buka Kantor'}
        </button>

        <a
          href={resolved.href}
          target="_blank"
          rel="noopener noreferrer"
          aria-label={`Buka ${tile.name} di tab baru`}
          className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high transition-colors shrink-0"
        >
          <ExternalLink className="w-4 h-4" aria-hidden="true" />
        </a>
      </div>
    </div>
  );
});
