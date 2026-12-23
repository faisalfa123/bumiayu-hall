import { useEffect } from 'react';
import { AlertTriangle, ExternalLink, Minimize2, X } from 'lucide-react';
import { OfficeSession } from '../types';
import { AppLogo } from './AppLogo';

interface OfficeWorkspaceProps {
  sessions: OfficeSession[];
  focusedSlug: string | null;
  iconCacheBust?: number;
  onFocusSession: (slug: string) => void;
  onMinimize: () => void;
  onCloseSession: (slug: string) => void;
  onDismissHint: (slug: string) => void;
}

export function OfficeWorkspace({
  sessions,
  focusedSlug,
  iconCacheBust,
  onFocusSession,
  onMinimize,
  onCloseSession,
  onDismissHint,
}: OfficeWorkspaceProps) {
  useEffect(() => {
    if (!focusedSlug) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onMinimize();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [focusedSlug, onMinimize]);

  if (sessions.length === 0) return null;

  const focusedSession = focusedSlug
    ? sessions.find((s) => s.slug === focusedSlug) || null
    : null;

  return (
    <>
      {focusedSession && (
        <div
          id="office-workspace-bar"
          role="region"
          aria-label={`Ruang kerja ${focusedSession.tile.name}`}
          className="fixed top-0 inset-x-0 z-50 bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline dark:border-dark-outline"
        >
          <div className="w-full px-sm py-xs min-h-[56px] flex items-center justify-between gap-sm">
            <div className="flex items-center gap-sm min-w-0">
              <div className="shrink-0">
                <AppLogo
                  tile={focusedSession.tile}
                  cacheBust={iconCacheBust}
                  variant="compact"
                />
              </div>
              <div className="min-w-0">
                <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                  {focusedSession.tile.name}
                </p>
                <p className="font-mono text-[11px] leading-4 text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
                  Mode Kantor · {focusedSession.modeLabel}
                </p>
              </div>
            </div>

            <div className="flex items-center gap-xs shrink-0">
              {sessions.length > 1 && (
                <div
                  className="hidden sm:flex items-center gap-xs pr-xs border-r border-light-outline-variant dark:border-dark-outline-variant"
                  aria-label="Pindah aplikasi aktif"
                >
                  {sessions
                    .filter((s) => s.slug !== focusedSession.slug)
                    .map((other) => (
                      <button
                        key={other.slug}
                        type="button"
                        onClick={() => onFocusSession(other.slug)}
                        className="min-h-[44px] px-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary"
                      >
                        {other.tile.name}
                      </button>
                    ))}
                </div>
              )}

              <button
                type="button"
                onClick={onMinimize}
                aria-label="Minimize ke Bumiayu Hall"
                className="inline-flex items-center gap-1.5 min-h-[44px] px-sm sm:px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm hover:opacity-95"
              >
                <Minimize2 className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span className="hidden sm:inline">Minimize</span>
              </button>

              <a
                href={focusedSession.url}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={`Buka ${focusedSession.tile.name} di tab baru`}
                className="inline-flex items-center justify-center gap-1.5 min-w-[44px] min-h-[44px] px-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary"
              >
                <ExternalLink className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span className="hidden md:inline">Tab Baru</span>
              </a>

              <button
                type="button"
                onClick={() => onCloseSession(focusedSession.slug)}
                aria-label={`Tutup ${focusedSession.tile.name}`}
                className="inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface hover:text-light-danger dark:hover:text-dark-danger hover:border-light-danger dark:hover:border-dark-danger"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>
          </div>

          {focusedSession.mixedContent && (
            <div
              role="alert"
              className="px-md py-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border-t border-light-tertiary dark:border-dark-tertiary flex flex-wrap items-center justify-between gap-sm"
            >
              <div className="flex items-center gap-xs text-light-tertiary dark:text-dark-tertiary font-body text-card-subtitle">
                <AlertTriangle className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span>
                  Halaman Hall memakai HTTPS tetapi aplikasi ini HTTP. Browser dapat memblokir tampilan tertanam.
                </span>
              </div>
              <a
                href={focusedSession.url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary font-label text-label-sm"
              >
                <ExternalLink className="w-4 h-4" aria-hidden="true" />
                <span>Buka di Tab Baru</span>
              </a>
            </div>
          )}

          {!focusedSession.mixedContent && !focusedSession.hintDismissed && (
            <div className="px-md py-xs bg-light-surface-container dark:bg-dark-surface-container border-t border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-sm">
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Tekan Minimize atau Escape untuk kembali ke Hall tanpa menghentikan aplikasi ini. Jika layar kosong karena header keamanan aplikasi, gunakan tombol Tab Baru.
              </p>
              <button
                type="button"
                onClick={() => onDismissHint(focusedSession.slug)}
                aria-label="Tutup catatan bantuan ruang kerja"
                className="shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>
          )}
        </div>
      )}

      {sessions.map((session) => {
        const isFocused = focusedSlug === session.slug;
        const topOffsetClass = isFocused
          ? session.mixedContent
            ? 'top-[120px]'
            : !session.hintDismissed
            ? 'top-[104px]'
            : 'top-[56px]'
          : '';
        return (
          <div
            key={session.slug}
            aria-hidden={!isFocused}
            className={
              isFocused
                ? `fixed inset-x-0 bottom-0 ${topOffsetClass} z-40 bg-light-surface dark:bg-dark-surface`
                : 'fixed -left-[9999px] top-0 w-[360px] h-[640px] overflow-hidden invisible pointer-events-none'
            }
          >
            <iframe
              title={session.tile.name}
              src={session.url}
              width="100%"
              height="100%"
              tabIndex={isFocused ? 0 : -1}
              allow="autoplay; fullscreen; clipboard-read; clipboard-write"
              className="w-full h-full border-0 bg-light-surface dark:bg-dark-surface"
            />
          </div>
        );
      })}
    </>
  );
}
