import { Moon, SlidersHorizontal, Sun } from 'lucide-react';

export type BottomTab = 'home' | 'catalog' | 'perf' | 'settings';

interface TopHeaderProps {
  title: string;
  userName: string;
  avatarUrl: string;
  hostDisplay: string;
  ipDisplay: string;
  isAdmin: boolean;
  isDark: boolean;
  isOnline: boolean;
  alertCount?: number;
  activeTab: BottomTab;
  onToggleTheme: () => void;
  onOpenSettings: () => void;
}

export function TopHeader({
  title,
  userName,
  avatarUrl,
  hostDisplay,
  ipDisplay,
  isAdmin,
  isDark,
  isOnline,
  alertCount = 0,
  activeTab,
  onToggleTheme,
  onOpenSettings,
}: TopHeaderProps) {
  const mascotSrc = avatarUrl.trim() || '/assets/anime/mascot-kuro.webp';
  const isSettingsActive = activeTab === 'settings';

  return (
    <header id="topbar-area" className="flex items-center justify-between gap-sm">
      <div className="flex items-center gap-md min-w-0">
        <div className="relative shrink-0">
          <img
            src={mascotSrc}
            alt={`Maskot server ${userName}`}
            width={44}
            height={44}
            className="w-11 h-11 rounded-icon object-cover border-2 border-light-primary dark:border-dark-primary bg-light-surface-container dark:bg-dark-surface-container"
          />
          {alertCount > 0 ? (
            <span
              className="absolute -top-1.5 -right-1.5 min-w-[18px] h-[18px] px-1 inline-flex items-center justify-center rounded-pill bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary border border-light-surface dark:border-dark-surface font-mono text-[10px] leading-none font-semibold"
              aria-label={`${alertCount} peringatan sistem`}
            >
              {alertCount}
            </span>
          ) : (
            <span
              className={`absolute -bottom-0.5 -right-0.5 w-3.5 h-3.5 rounded-full border-2 border-light-surface dark:border-dark-surface ${
                isOnline
                  ? 'bg-light-primary dark:bg-status-live'
                  : 'bg-light-tertiary dark:bg-status-warn'
              }`}
              aria-hidden="true"
            />
          )}
          <span className="sr-only">
            {alertCount > 0
              ? `${alertCount} peringatan aktif`
              : isOnline
              ? 'Server aktif'
              : 'Koneksi ke server terganggu'}
          </span>
        </div>

        <div className="min-w-0">
          <div className="flex items-center gap-xs">
            <h1 className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface truncate">
              {title}
            </h1>
            {isAdmin && (
              <span className="px-1.5 py-0.5 rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-[10px] leading-none tracking-wide">
                ADMIN
              </span>
            )}
          </div>
          <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
            {userName} · {hostDisplay} · {ipDisplay}
          </p>
        </div>
      </div>

      <div className="flex items-center gap-xs shrink-0">
        <button
          id="theme-toggle"
          type="button"
          onClick={onToggleTheme}
          aria-label={isDark ? 'Ubah ke mode siang' : 'Ubah ke mode malam'}
          className="cel-card inline-flex items-center justify-center w-11 h-11 rounded-icon bg-light-surface-container-low dark:bg-dark-surface-container text-light-tertiary dark:text-dark-tertiary border border-light-outline dark:border-dark-outline hover:border-light-primary dark:hover:border-dark-primary active:translate-y-[2px] transition-[transform,colors] duration-press ease-press"
        >
          {isDark ? (
            <Sun className="w-5 h-5" aria-hidden="true" />
          ) : (
            <Moon className="w-5 h-5" aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          onClick={onOpenSettings}
          aria-label="Buka pengaturan"
          aria-current={isSettingsActive ? 'page' : undefined}
          className={`cel-card inline-flex items-center justify-center w-11 h-11 rounded-icon bg-light-surface-container-low dark:bg-dark-surface-container border active:translate-y-[2px] transition-[transform,colors] duration-press ease-press ${
            isSettingsActive
              ? 'text-light-primary dark:text-dark-primary border-light-primary dark:border-dark-primary'
              : 'text-light-on-surface-variant dark:text-dark-on-surface-variant border-light-outline dark:border-dark-outline hover:text-light-primary dark:hover:text-dark-primary hover:border-light-primary dark:hover:border-dark-primary'
          }`}
        >
          <SlidersHorizontal className="w-5 h-5" aria-hidden="true" />
        </button>
      </div>
    </header>
  );
}
