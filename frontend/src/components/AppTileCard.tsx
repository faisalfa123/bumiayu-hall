import { memo, useState } from 'react';
import { Loader2 } from 'lucide-react';
import { DashboardTile } from '../types';
import { AppLogo } from './AppLogo';

interface AppTileCardProps {
  tile: DashboardTile;
  isAdmin: boolean;
  isEnabled: boolean;
  cardClass: string;
  accentHex: string;
  iconCacheBust?: number;
  onToggleService: (slug: string, next: boolean) => void;
}

export const AppTileCard = memo(function AppTileCard({
  tile,
  isAdmin,
  isEnabled,
  cardClass,
  accentHex,
  iconCacheBust,
  onToggleService,
}: AppTileCardProps) {
  const [launching, setLaunching] = useState(false);

  const prefetch = () => {
    fetch(`/p/${tile.slug}/`, { method: 'HEAD' }).catch(() => {});
  };

  const handleLaunch = () => {
    setLaunching(true);
    window.location.href = `/p/${tile.slug}/`;
  };

  const isLive = tile.status !== 'Down';

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={handleLaunch}
      onKeyDown={(e) => e.key === 'Enter' && handleLaunch()}
      onTouchStart={prefetch}
      className={`relative w-full min-h-[124px] rounded-2xl border p-4 flex flex-col justify-between cursor-pointer select-none active:scale-[0.97] active:opacity-85 transition-all duration-150 ${cardClass}`}
    >
      <div className="flex items-start justify-between gap-2">
        {launching ? (
          <div
            className="w-11 h-11 rounded-xl flex items-center justify-center shrink-0"
            style={{
              backgroundColor: `${accentHex}22`,
              color: accentHex,
            }}
          >
            <Loader2 className="w-5 h-5 animate-spin" />
          </div>
        ) : (
          <AppLogo tile={tile} cacheBust={iconCacheBust} variant="tile" accentHex={accentHex} />
        )}

        {isAdmin ? (
          <button
            onClick={(e) => {
              e.stopPropagation();
              onToggleService(tile.slug, !isEnabled);
            }}
            className={`relative w-10 h-5 rounded-full transition-colors duration-200 shrink-0 ${
              isEnabled ? 'bg-emerald-500' : 'bg-white/20'
            }`}
            title="On/Off Service"
            aria-label="Toggle Service"
          >
            <span
              className={`absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform duration-200 ${
                isEnabled ? 'translate-x-5' : 'translate-x-0'
              }`}
            />
          </button>
        ) : (
          <span
            className={`inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-full ${
              isLive ? 'bg-emerald-500/15 text-emerald-400' : 'bg-zinc-500/15 text-zinc-400'
            }`}
          >
            <span className={`w-1.5 h-1.5 rounded-full ${isLive ? 'bg-emerald-400' : 'bg-zinc-400'}`} />
            {isLive ? 'Live' : 'Offline'}
          </span>
        )}
      </div>

      <div className="mt-3 min-w-0">
        <div className="text-sm font-semibold truncate">{tile.name}</div>
        <div className="text-[11px] opacity-55 truncate">{tile.category}</div>
      </div>
    </div>
  );
});
