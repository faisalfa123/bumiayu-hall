import { Activity, Box, Home, Settings } from 'lucide-react';
import { BottomTab } from './TopHeader';

interface BottomNavProps {
  activeTab: BottomTab;
  onSelectTab: (tab: BottomTab) => void;
}

const NAV_ITEMS: { id: BottomTab; label: string; Icon: typeof Home }[] = [
  { id: 'home', label: 'Home', Icon: Home },
  { id: 'perf', label: 'Performa', Icon: Activity },
  { id: 'space3d', label: '3D · Soon', Icon: Box },
  { id: 'settings', label: 'Pengaturan', Icon: Settings },
];

export function BottomNav({ activeTab, onSelectTab }: BottomNavProps) {
  const activeIdx = Math.max(
    0,
    NAV_ITEMS.findIndex((item) => item.id === activeTab)
  );

  return (
    <nav
      aria-label="Navigasi utama"
      className="fixed bottom-0 inset-x-0 z-30 bg-light-surface-container-low dark:bg-dark-surface-container-low border-t border-light-outline-variant dark:border-dark-outline-variant rounded-t-nav pb-[env(safe-area-inset-bottom)]"
    >
      <div className="max-w-md md:max-w-2xl mx-auto px-sm py-xs min-h-[64px]">
        <div className="relative grid grid-cols-4 h-full">
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 left-0 w-1/4 rounded-icon bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary transition-transform duration-300 ease-out"
            style={{ transform: `translateX(${activeIdx * 100}%)` }}
          />

          {NAV_ITEMS.map(({ id, label, Icon }) => {
            const isActive = activeTab === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => onSelectTab(id)}
                aria-current={isActive ? 'page' : undefined}
                className={`relative z-10 flex flex-col items-center justify-center gap-xs min-h-[48px] rounded-icon focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:scale-[0.96] transition-[transform,colors] duration-press ease-press ${
                  isActive
                    ? 'text-light-primary dark:text-dark-primary'
                    : 'text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface'
                }`}
              >
                <Icon
                  className={`w-[21px] h-[21px] ${isActive ? 'animate-nav-float' : ''}`}
                  strokeWidth={isActive ? 2.3 : 1.9}
                  aria-hidden="true"
                />
                <span className="font-label text-label-sm">{label}</span>
              </button>
            );
          })}
        </div>
      </div>
    </nav>
  );
}
