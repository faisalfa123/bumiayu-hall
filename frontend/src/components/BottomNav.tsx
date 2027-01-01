import { Activity, Home, Package, Settings } from 'lucide-react';
import { BottomTab } from './TopHeader';

interface BottomNavProps {
  activeTab: BottomTab;
  updatesCount?: number;
  onSelectTab: (tab: BottomTab) => void;
}

const NAV_ITEMS: { id: BottomTab; label: string; Icon: typeof Home }[] = [
  { id: 'home', label: 'Home', Icon: Home },
  { id: 'catalog', label: 'Katalog', Icon: Package },
  { id: 'perf', label: 'Performa', Icon: Activity },
  { id: 'settings', label: 'Pengaturan', Icon: Settings },
];

export function BottomNav({
  activeTab,
  updatesCount = 0,
  onSelectTab,
}: BottomNavProps) {
  const activeIdx = Math.max(
    0,
    NAV_ITEMS.findIndex((item) => item.id === activeTab)
  );

  return (
    <nav
      aria-label="Navigasi utama"
      className="fixed bottom-0 inset-x-0 z-30 bg-light-surface-container-low dark:bg-dark-surface-container-low border-t border-light-outline-variant dark:border-dark-outline-variant rounded-t-nav pb-[env(safe-area-inset-bottom)]"
    >
      <div className="max-w-md md:max-w-2xl lg:max-w-4xl mx-auto px-sm py-xs min-h-[64px]">
        <div className="relative grid grid-cols-4 h-full">
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 left-0 w-1/4 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary transition-transform duration-300 [transition-timing-function:cubic-bezier(0.32,0.72,0,1)] will-change-transform"
            style={{ transform: `translateX(${activeIdx * 100}%)` }}
          />

          {NAV_ITEMS.map(({ id, label, Icon }) => {
            const isActive = activeTab === id;
            const showBadge = id === 'catalog' && updatesCount > 0;
            return (
              <button
                key={id}
                type="button"
                onClick={() => onSelectTab(id)}
                aria-current={isActive ? 'page' : undefined}
                aria-label={
                  showBadge ? `${label}, ${updatesCount} pembaruan tersedia` : label
                }
                className={`ios-tap relative z-10 flex flex-col items-center justify-center gap-xs min-h-[48px] rounded-icon ${
                  isActive
                    ? 'text-light-primary dark:text-dark-primary font-semibold'
                    : 'text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface'
                }`}
              >
                <span
                  className={`relative inline-flex transition-transform duration-300 [transition-timing-function:cubic-bezier(0.32,0.72,0,1)] ${
                    isActive ? 'scale-105' : 'scale-100'
                  }`}
                >
                  <Icon
                    className="w-[21px] h-[21px]"
                    strokeWidth={isActive ? 2.3 : 1.9}
                    aria-hidden="true"
                  />
                  {showBadge && (
                    <span className="absolute -top-1.5 -right-2.5 min-w-[18px] h-[18px] px-1 inline-flex items-center justify-center rounded-pill bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary font-mono text-[10px] leading-none font-semibold">
                      {updatesCount}
                    </span>
                  )}
                </span>
                <span className="font-label text-label-sm">{label}</span>
              </button>
            );
          })}
        </div>
      </div>
    </nav>
  );
}
