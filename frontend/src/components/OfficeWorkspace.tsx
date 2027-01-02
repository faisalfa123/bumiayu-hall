import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Info,
  Minimize2,
  X,
} from 'lucide-react';
import { OfficeSession, SystemCapsule } from '../types';
import { AppLogo } from './AppLogo';

interface OfficeWorkspaceProps {
  sessions: OfficeSession[];
  focusedSlug: string | null;
  capsule?: SystemCapsule;
  iconCacheBust?: number;
  hintGloballyDismissed: boolean;
  onFocusSession: (slug: string) => void;
  onMinimize: () => void;
  onCloseSession: (slug: string) => void;
  onDismissHintForever: () => void;
}

export function OfficeWorkspace({
  sessions,
  focusedSlug,
  capsule,
  iconCacheBust,
  hintGloballyDismissed,
  onFocusSession,
  onMinimize,
  onCloseSession,
  onDismissHintForever,
}: OfficeWorkspaceProps) {
  const barRef = useRef<HTMLDivElement | null>(null);
  const [barHeight, setBarHeight] = useState(56);
  const [barCollapsed, setBarCollapsed] = useState(false);
  const [showStatusStrip, setShowStatusStrip] = useState(false);
  const [showManualInfo, setShowManualInfo] = useState(false);

  useEffect(() => {
    if (!focusedSlug) {
      setShowStatusStrip(false);
      setShowManualInfo(false);
      setBarCollapsed(false);
    }
  }, [focusedSlug]);

  useEffect(() => {
    if (!focusedSlug) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (barCollapsed) {
          setBarCollapsed(false);
        } else {
          onMinimize();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [focusedSlug, barCollapsed, onMinimize]);

  const focusedSession = focusedSlug
    ? sessions.find((s) => s.slug === focusedSlug) || null
    : null;

  const showHintRow =
    Boolean(focusedSession) &&
    !focusedSession?.mixedContent &&
    (!hintGloballyDismissed || showManualInfo);

  useLayoutEffect(() => {
    if (!focusedSession || barCollapsed) return;
    const el = barRef.current;
    if (!el) return;

    const update = () => {
      const next = Math.ceil(el.getBoundingClientRect().height);
      if (next > 0) {
        setBarHeight(next);
      }
    };

    update();
    if (typeof ResizeObserver === 'undefined') {
      window.addEventListener('resize', update);
      return () => window.removeEventListener('resize', update);
    }
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [focusedSession, barCollapsed, showHintRow, showStatusStrip]);

  if (sessions.length === 0) return null;

  const isTempHot = capsule?.cpu_temp_c != null && capsule.cpu_temp_c >= 75;
  const miniStatusText = capsule
    ? `CPU ${capsule.cpu_percent.toFixed(0)}%${
        capsule.cpu_temp_c != null ? ` · ${capsule.cpu_temp_c.toFixed(1)}°C` : ''
      } · RAM ${capsule.ram_percent.toFixed(0)}% (${capsule.ram_used_mb}/${capsule.ram_total_mb} MB)`
    : 'Memuat status server...';

  return (
    <>
      {focusedSession && !barCollapsed && (
        <div
          ref={barRef}
          id="office-workspace-bar"
          role="region"
          aria-label={`Ruang kerja ${focusedSession.tile.name}`}
          className="animate-ios-tab-enter fixed top-0 inset-x-0 z-50 bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline dark:border-dark-outline pt-[env(safe-area-inset-top)] pl-[env(safe-area-inset-left)] pr-[env(safe-area-inset-right)]"
        >
          <div className="w-full px-xs sm:px-sm py-xs min-h-[52px] flex items-center justify-between gap-xs">
            <div className="flex items-center gap-xs sm:gap-sm min-w-0">
              <div className="shrink-0 hidden sm:block">
                <AppLogo
                  tile={focusedSession.tile}
                  cacheBust={iconCacheBust}
                  variant="compact"
                />
              </div>
              <div className="min-w-0">
                <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate leading-tight">
                  {focusedSession.tile.name}
                </p>
                <div className="flex items-center gap-xs">
                  <button
                    type="button"
                    onClick={() => setShowStatusStrip((prev) => !prev)}
                    aria-expanded={showStatusStrip}
                    aria-label="Tampilkan ringkasan status server"
                    className="ios-tap inline-flex items-center gap-1 min-h-[28px] font-mono text-[11px] leading-4 text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary truncate"
                  >
                    <span
                      className={`w-2 h-2 rounded-full shrink-0 ${
                        isTempHot
                          ? 'bg-light-tertiary dark:bg-status-warn'
                          : 'bg-light-primary dark:bg-status-live'
                      }`}
                      aria-hidden="true"
                    />
                    <span className="truncate">
                      {focusedSession.modeLabel}
                      {capsule?.cpu_temp_c != null
                        ? ` · ${capsule.cpu_temp_c.toFixed(0)}°C`
                        : ''}
                    </span>
                  </button>
                </div>
              </div>
            </div>

            <div className="flex items-center gap-1 shrink-0">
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
                        className="ios-tap min-h-[44px] px-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary"
                      >
                        {other.tile.name}
                      </button>
                    ))}
                </div>
              )}

              {hintGloballyDismissed && !focusedSession.mixedContent && (
                <button
                  type="button"
                  onClick={() => setShowManualInfo((prev) => !prev)}
                  aria-label="Info bantuan Mode Kantor"
                  aria-expanded={showManualInfo}
                  className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary"
                >
                  <Info className="w-4 h-4" aria-hidden="true" />
                </button>
              )}

              <button
                type="button"
                onClick={() => setBarCollapsed(true)}
                aria-label="Sembunyikan bar ruang kerja (mode layar penuh)"
                className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary"
              >
                <ChevronUp className="w-4 h-4" aria-hidden="true" />
              </button>

              <button
                type="button"
                onClick={onMinimize}
                aria-label="Minimize ke Bumiayu Hall"
                className="ios-tap inline-flex items-center justify-center gap-1.5 min-w-[44px] min-h-[44px] px-sm sm:px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm hover:opacity-95"
              >
                <Minimize2 className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span className="hidden sm:inline">Minimize</span>
              </button>

              <a
                href={focusedSession.url}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={`Buka ${focusedSession.tile.name} di tab baru`}
                className="ios-tap inline-flex items-center justify-center gap-1.5 min-w-[44px] min-h-[44px] px-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary"
              >
                <ExternalLink className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span className="hidden md:inline">Tab Baru</span>
              </a>

              <button
                type="button"
                onClick={() => onCloseSession(focusedSession.slug)}
                aria-label={`Tutup ${focusedSession.tile.name}`}
                className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface hover:text-light-danger dark:hover:text-dark-danger hover:border-light-danger dark:hover:border-dark-danger"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>
          </div>

          {showStatusStrip && (
            <div className="animate-ios-tab-enter px-md py-xs bg-light-surface dark:bg-dark-surface border-t border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-sm">
              <p className="font-mono text-[11px] leading-4 text-light-on-surface dark:text-dark-on-surface tabular-nums">
                {miniStatusText}
              </p>
              <button
                type="button"
                onClick={() => setShowStatusStrip(false)}
                aria-label="Tutup ringkasan status server"
                className="ios-tap shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>
          )}

          {focusedSession.mixedContent && (
            <div
              role="alert"
              className="px-md py-xs bg-light-surface-container-high dark:bg-dark-surface-container-high border-t border-light-tertiary dark:border-dark-tertiary flex flex-wrap items-center justify-between gap-sm"
            >
              <div className="flex items-center gap-xs text-light-tertiary dark:text-dark-tertiary font-body text-card-subtitle">
                <AlertTriangle className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span>Hall HTTPS tetapi aplikasi ini HTTP. Gunakan Tab Baru bila terblokir.</span>
              </div>
              <a
                href={focusedSession.url}
                target="_blank"
                rel="noopener noreferrer"
                className="ios-tap inline-flex items-center gap-1.5 min-h-[44px] px-md rounded-sm bg-light-tertiary text-light-on-tertiary dark:bg-dark-tertiary dark:text-dark-on-tertiary font-label text-label-sm"
              >
                <ExternalLink className="w-4 h-4" aria-hidden="true" />
                <span>Tab Baru</span>
              </a>
            </div>
          )}

          {showHintRow && (
            <div className="px-sm py-0.5 bg-light-surface-container dark:bg-dark-surface-container border-t border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-xs">
              <p className="font-body text-[12px] leading-4 text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
                Minimize/Escape kembali tanpa menutup app. Kosong? Buka Tab Baru.
              </p>
              <button
                type="button"
                onClick={() => {
                  setShowManualInfo(false);
                  onDismissHintForever();
                }}
                aria-label="Tutup bantuan ruang kerja secara permanen"
                className="ios-tap shrink-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface"
              >
                <X className="w-4 h-4" aria-hidden="true" />
              </button>
            </div>
          )}
        </div>
      )}

      {focusedSession && barCollapsed && (
        <button
          id="office-restore-bar-pill"
          type="button"
          onClick={() => setBarCollapsed(false)}
          aria-label={`Tampilkan bar ruang kerja ${focusedSession.tile.name}`}
          style={{
            top: 'calc(env(safe-area-inset-top) + 8px)',
            right: 'calc(env(safe-area-inset-right) + 8px)',
          }}
          className="animate-ios-modal-in ios-tap fixed z-50 inline-flex items-center gap-1 min-h-[44px] px-md rounded-pill bg-light-surface/90 dark:bg-dark-surface/90 border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-label text-label-sm cel-card"
        >
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              isTempHot
                ? 'bg-light-tertiary dark:bg-status-warn'
                : 'bg-light-primary dark:bg-status-live'
            }`}
            aria-hidden="true"
          />
          <span>Hall</span>
          <ChevronDown className="w-4 h-4 shrink-0" aria-hidden="true" />
        </button>
      )}

      {sessions.map((session) => {
        const isFocused = focusedSlug === session.slug;
        return (
          <div
            key={session.slug}
            aria-hidden={!isFocused}
            style={
              isFocused
                ? { top: barCollapsed ? 0 : `${barHeight}px` }
                : undefined
            }
            className={
              isFocused
                ? 'animate-ios-workspace-in fixed inset-x-0 bottom-0 z-40 bg-light-surface dark:bg-dark-surface'
                : 'fixed -left-[9999px] top-0 w-[360px] h-[640px] overflow-hidden invisible pointer-events-none'
            }
          >
            <iframe
              key={`${session.slug}-${session.reloadNonce ?? 0}`}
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
