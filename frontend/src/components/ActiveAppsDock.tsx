import { AppWindow, X } from 'lucide-react';
import { OfficeSession } from '../types';

interface ActiveAppsDockProps {
  sessions: OfficeSession[];
  maxSessions: number;
  visible: boolean;
  onRestore: (slug: string) => void;
  onClose: (slug: string) => void;
}

export function ActiveAppsDock({
  sessions,
  maxSessions,
  visible,
  onRestore,
  onClose,
}: ActiveAppsDockProps) {
  if (!visible || sessions.length === 0) return null;

  return (
    <aside
      id="active-apps-dock"
      aria-label="Aplikasi berjalan di latar belakang"
      className="fixed bottom-[calc(64px+env(safe-area-inset-bottom))] inset-x-0 z-30 border-t border-light-outline dark:border-dark-outline bg-light-surface-container dark:bg-dark-surface-container"
    >
      <div className="max-w-md md:max-w-2xl lg:max-w-4xl mx-auto px-sm py-xs flex items-center gap-sm overflow-x-auto scrollbar-none">
        <div className="shrink-0 flex items-center gap-1.5 pr-xs border-r border-light-outline-variant dark:border-dark-outline-variant">
          <AppWindow
            className="w-4 h-4 text-light-primary dark:text-dark-primary"
            aria-hidden="true"
          />
          <span className="font-mono text-[11px] font-medium text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums whitespace-nowrap">
            Kantor {sessions.length}/{maxSessions}
          </span>
        </div>

        <div className="flex items-center gap-xs min-w-0">
          {sessions.map((session) => (
            <div
              key={session.slug}
              className="shrink-0 inline-flex items-center rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline overflow-hidden"
            >
              <button
                type="button"
                onClick={() => onRestore(session.slug)}
                aria-label={`Buka kembali ${session.tile.name}`}
                className="inline-flex items-center gap-1.5 min-h-[44px] pl-md pr-sm font-label text-label-sm text-light-on-surface dark:text-dark-on-surface hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high transition-colors duration-press"
              >
                <span
                  className="w-2 h-2 rounded-full bg-light-primary dark:bg-status-live shrink-0"
                  aria-hidden="true"
                />
                <span className="max-w-[120px] truncate">{session.tile.name}</span>
              </button>
              <button
                type="button"
                onClick={() => onClose(session.slug)}
                aria-label={`Tutup ${session.tile.name}`}
                className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] border-l border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-danger dark:hover:text-dark-danger hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high transition-colors duration-press"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>
          ))}
        </div>
      </div>
    </aside>
  );
}
