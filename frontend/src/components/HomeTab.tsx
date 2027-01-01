import { useMemo, useState } from 'react';
import { Package, RotateCcw, Search, SearchX, X } from 'lucide-react';
import { DashboardTile, ReverseProxyConfig, SystemCapsule } from '../types';
import { AppTileCard } from './AppTileCard';

interface HomeTabProps {
  userName: string;
  tiles: DashboardTile[];
  capsule?: SystemCapsule;
  reverseProxy?: ReverseProxyConfig | null;
  defaultOpenMode: 'office' | 'new_tab' | string;
  officeSlugs: string[];
  focusedOfficeSlug: string | null;
  isAdmin: boolean;
  serviceStates: Record<string, boolean>;
  iconCacheBust?: number;
  loading: boolean;
  loadError: string | null;
  onRetry: () => void;
  onOpenApp: (tile: DashboardTile) => void;
  onToggleService: (slug: string, next: boolean) => void;
  onOpenCatalog: () => void;
  onOpenSettings: () => void;
  onOpenChat: () => void;
  chatAiEnabled?: boolean;
}

export function HomeTab({
  userName,
  tiles,
  capsule,
  reverseProxy,
  defaultOpenMode,
  officeSlugs,
  focusedOfficeSlug,
  isAdmin,
  serviceStates,
  iconCacheBust,
  loading,
  loadError,
  onRetry,
  onOpenApp,
  onToggleService,
  onOpenCatalog,
  onOpenSettings,
  onOpenChat,
  chatAiEnabled = true,
}: HomeTabProps) {
  const [query, setQuery] = useState('');
  const [activeCategory, setActiveCategory] = useState('all');

  const categories = useMemo(() => {
    const unique = new Set<string>();
    for (const t of tiles) {
      if (t.category && t.category.trim()) {
        unique.add(t.category.trim());
      }
    }
    return Array.from(unique);
  }, [tiles]);

  const effectiveCategory =
    activeCategory === 'all' || categories.includes(activeCategory) ? activeCategory : 'all';

  const filteredTiles = useMemo(() => {
    const q = query.trim().toLowerCase();
    return tiles.filter((t) => {
      const catMatch = effectiveCategory === 'all' || t.category === effectiveCategory;
      if (!catMatch) return false;
      if (!q) return true;
      return (
        t.name.toLowerCase().includes(q) ||
        t.category.toLowerCase().includes(q) ||
        t.slug.toLowerCase().includes(q)
      );
    });
  }, [tiles, effectiveCategory, query]);

  const hasTailscale = Boolean(capsule?.tailscale_ip);
  const isSubdomainActive = Boolean(
    reverseProxy?.enabled && reverseProxy.base_domain?.trim()
  );

  const offlineCount = tiles.filter(
    (t) => t.status === 'Down' || t.status === 'Offline' || t.status === 'Stopped'
  ).length;

  let statusLine = `${userName}: Semua layanan terpantau aktif.`;
  if (loadError) {
    statusLine = `${userName}: Koneksi ke server terganggu.`;
  } else if (loading && tiles.length === 0) {
    statusLine = `${userName}: Memeriksa layanan server...`;
  } else if (tiles.length === 0) {
    statusLine = `${userName}: Belum ada aplikasi terdaftar.`;
  } else if (offlineCount > 0) {
    statusLine = `${userName}: ${offlineCount} layanan perlu diperiksa.`;
  } else if (capsule?.cpu_temp_c && capsule.cpu_temp_c >= 75) {
    statusLine = `${userName}: Suhu server tinggi (${capsule.cpu_temp_c.toFixed(1)}°C).`;
  }

  const cpuValueText = capsule
    ? `${capsule.cpu_percent.toFixed(0)}% · ${
        capsule.cpu_temp_c != null
          ? `${capsule.cpu_temp_c.toFixed(1)}°C`
          : `${capsule.cpu_cores ?? 1} Core`
      }`
    : '--%';

  return (
    <div className="space-y-section-gap">
      <section
        id="capsule-bar-area"
        aria-label="Status dan telemetri server"
        className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-telemetry overflow-hidden"
      >
        <div className="relative w-full h-36 sm:h-44 overflow-hidden bg-light-surface-container dark:bg-dark-surface-container">
          <img
            src="/assets/anime/scene-day.webp"
            alt="Ilustrasi ruang kerja siang hari dengan server mini Bumiayu Hall"
            width={960}
            height={536}
            fetchPriority="high"
            className="w-full h-full object-cover dark:hidden"
          />
          <img
            src="/assets/anime/scene-night.webp"
            alt="Ilustrasi ruang kerja malam hari dengan server mini Bumiayu Hall"
            width={960}
            height={536}
            fetchPriority="high"
            className="w-full h-full object-cover hidden dark:block"
          />

          <div className="absolute top-sm inset-x-sm flex items-center justify-between gap-sm">
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline">
              <span
                className={`w-2 h-2 rounded-full ${
                  loadError
                    ? 'bg-light-tertiary dark:bg-status-warn'
                    : 'bg-light-primary dark:bg-status-live'
                }`}
                aria-hidden="true"
              />
              <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
                Net · {hasTailscale ? 'Tailscale' : 'LAN'}
              </span>
            </span>

            <span className="inline-flex items-center px-2.5 py-1 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline">
              <span className="font-label text-label-sm text-light-on-surface dark:text-dark-on-surface">
                {isSubdomainActive ? 'Subdomain' : 'Direct Port'}
              </span>
            </span>
          </div>

          <div className="absolute bottom-sm inset-x-sm flex items-center">
            <div className="inline-flex items-center px-md py-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary max-w-full">
              <span className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface truncate">
                {statusLine}
              </span>
            </div>
          </div>
        </div>

        <div className="grid grid-cols-2 md:grid-cols-3 gap-sm p-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border-t border-light-outline-variant dark:border-dark-outline-variant">
          <div className="bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-sm px-md py-sm">
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              CPU &amp; Suhu
            </p>
            <p className="font-mono text-telemetry-value text-light-on-surface dark:text-dark-on-surface tabular-nums mt-xs">
              {cpuValueText}
            </p>
          </div>

          <div className="bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-sm px-md py-sm">
            <div className="flex items-center justify-between gap-xs">
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                RAM
              </p>
              <span className="font-mono text-telemetry-mono-sm text-light-secondary dark:text-dark-secondary tabular-nums">
                {capsule ? `${capsule.ram_percent.toFixed(0)}%` : '--%'}
              </span>
            </div>
            <p className="font-mono text-telemetry-value text-light-on-surface dark:text-dark-on-surface tabular-nums mt-xs">
              {capsule ? `${capsule.ram_used_mb} / ${capsule.ram_total_mb} MB` : '-- / -- MB'}
            </p>
            <div className="w-full h-1.5 bg-light-surface-container-high dark:bg-dark-surface-container-high rounded-full overflow-hidden mt-xs">
              <div
                className="h-full bg-light-secondary dark:bg-dark-secondary rounded-full transition-[width] duration-telemetry-update ease-telemetry-update"
                style={{ width: `${Math.min(100, capsule?.ram_percent ?? 0)}%` }}
              />
            </div>
          </div>

          <div className="hidden md:block bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant rounded-sm px-md py-sm">
            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Mode Buka Default
            </p>
            <p className="font-mono text-telemetry-value text-light-primary dark:text-dark-primary mt-xs">
              {defaultOpenMode === 'new_tab' ? 'Tab Baru' : 'Kantor Keep-Alive'}
            </p>
          </div>
        </div>
      </section>

      <section aria-label="Pencarian dan filter kategori" className="flex flex-col gap-md">
        {chatAiEnabled ? (
          <button
            id="app-search"
            type="button"
            onClick={onOpenChat}
            aria-label="Buka Asisten Bumiayu Hall atau cari aplikasi"
            className="ios-tap relative flex items-center justify-between w-full min-h-[44px] py-sm pl-lg pr-md bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline rounded-input text-left hover:border-light-primary dark:hover:border-dark-primary"
          >
            <span className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
              Cari aplikasi atau tanyakan sesuatu...
            </span>
            <span
              className="inline-flex items-center justify-center text-light-on-surface-variant dark:text-dark-on-surface-variant shrink-0 ml-sm"
              aria-hidden="true"
            >
              <Search className="w-[18px] h-[18px]" />
            </span>
          </button>
        ) : (
          <div className="relative flex items-center w-full">
            <label htmlFor="app-search" className="sr-only">
              Cari aplikasi lokal
            </label>
            <input
              id="app-search"
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Cari aplikasi terdaftar..."
              className="w-full min-h-[44px] py-sm pl-lg pr-12 bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline rounded-input font-body text-body-md text-light-on-surface dark:text-dark-on-surface placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
            />
            {query ? (
              <button
                type="button"
                onClick={() => setQuery('')}
                aria-label="Hapus pencarian"
                className="ios-tap absolute right-0 inline-flex items-center justify-center min-w-[44px] min-h-[44px] text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface"
              >
                <X className="w-[18px] h-[18px]" aria-hidden="true" />
              </button>
            ) : (
              <span
                className="pointer-events-none absolute right-md inline-flex items-center justify-center text-light-on-surface-variant dark:text-dark-on-surface-variant"
                aria-hidden="true"
              >
                <Search className="w-[18px] h-[18px]" />
              </span>
            )}
          </div>
        )}

        {query && !chatAiEnabled && (
          <button
            type="button"
            onClick={() => setQuery('')}
            className="ios-tap self-start inline-flex items-center gap-xs min-h-[44px] px-md rounded-sm border border-light-outline dark:border-dark-outline font-label text-label-sm"
          >
            <X className="w-4 h-4" aria-hidden="true" />
            <span>Hapus filter</span>
          </button>
        )}

        {categories.length > 0 && (
          <div
            className="flex items-center gap-sm overflow-x-auto scrollbar-none pb-0.5"
            role="tablist"
            aria-label="Kategori aplikasi"
          >
            <button
              type="button"
              role="tab"
              aria-selected={effectiveCategory === 'all'}
              onClick={() => setActiveCategory('all')}
              className={`shrink-0 inline-flex items-center justify-center min-h-[44px] px-lg py-1.5 rounded-pill font-label text-label-sm transition-colors duration-filter-switch ease-filter-switch ${
                effectiveCategory === 'all'
                  ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                  : 'bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface-variant dark:text-dark-on-surface-variant border border-light-outline dark:border-dark-outline hover:text-light-on-surface dark:hover:text-dark-on-surface'
              }`}
            >
              Semua
            </button>

            {categories.map((cat) => {
              const selected = effectiveCategory === cat;
              return (
                <button
                  key={cat}
                  type="button"
                  role="tab"
                  aria-selected={selected}
                  onClick={() => setActiveCategory(cat)}
                  className={`shrink-0 inline-flex items-center justify-center min-h-[44px] px-lg py-1.5 rounded-pill font-label text-label-sm transition-colors duration-filter-switch ease-filter-switch ${
                    selected
                      ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                      : 'bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface-variant dark:text-dark-on-surface-variant border border-light-outline dark:border-dark-outline hover:text-light-on-surface dark:hover:text-dark-on-surface'
                  }`}
                >
                  {cat}
                </button>
              );
            })}
          </div>
        )}
      </section>

      <main id="app-grid-area" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Aplikasi Terdaftar
          </h2>
          <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
            {filteredTiles.length} aplikasi
          </span>
        </div>

        {loadError && tiles.length === 0 ? (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-tertiary dark:border-dark-tertiary rounded-card p-xl text-center space-y-md">
            <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Gagal memuat daftar aplikasi
            </p>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {loadError}
            </p>
            <button
              type="button"
              onClick={onRetry}
              className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-sm rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
            >
              <RotateCcw className="w-4 h-4" aria-hidden="true" />
              <span>Muat Ulang Data</span>
            </button>
          </div>
        ) : loading && tiles.length === 0 ? (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-grid-gap">
            {[0, 1, 2].map((i) => (
              <div
                key={i}
                aria-busy="true"
                className="min-h-[164px] rounded-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-card-padding"
              >
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Memuat aplikasi...
                </p>
              </div>
            ))}
          </div>
        ) : tiles.length === 0 ? (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-xl text-center space-y-md">
            <Package
              className="w-7 h-7 mx-auto text-light-primary dark:text-dark-primary"
              aria-hidden="true"
            />
            <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Belum ada aplikasi terdaftar
            </p>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant leading-relaxed">
              Pasang Senandung, Bugar, atau DompetMungil lewat tab Katalog, atau daftarkan tautan webapp manual di Pengaturan.
            </p>
            <div className="flex flex-wrap items-center justify-center gap-sm">
              <button
                type="button"
                onClick={onOpenCatalog}
                className="cel-card inline-flex items-center justify-center min-h-[44px] px-lg py-sm rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                Buka Katalog Aplikasi
              </button>
              <button
                type="button"
                onClick={onOpenSettings}
                className="cel-card inline-flex items-center justify-center min-h-[44px] px-lg py-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface font-label text-label-sm"
              >
                Tambah Webapp Manual
              </button>
            </div>
          </div>
        ) : filteredTiles.length === 0 ? (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-xl text-center space-y-md">
            <SearchX
              className="w-7 h-7 mx-auto text-light-on-surface-variant dark:text-dark-on-surface-variant"
              aria-hidden="true"
            />
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Tidak ada aplikasi yang cocok dengan pencarian atau kategori.
            </p>
            <button
              type="button"
              onClick={() => {
                setQuery('');
                setActiveCategory('all');
              }}
              className="cel-card inline-flex items-center justify-center min-h-[44px] px-lg py-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
            >
              Reset Filter
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-grid-gap items-stretch">
            {filteredTiles.map((tile, idx) => (
              <AppTileCard
                key={tile.id}
                tile={tile}
                reverseProxy={reverseProxy}
                defaultOpenMode={defaultOpenMode}
                isAdmin={isAdmin}
                isEnabled={serviceStates[tile.slug] ?? tile.status !== 'Stopped'}
                inOffice={officeSlugs.includes(tile.slug)}
                isFocusedInOffice={focusedOfficeSlug === tile.slug}
                iconCacheBust={iconCacheBust}
                animIndex={idx}
                onOpenApp={onOpenApp}
                onToggleService={onToggleService}
              />
            ))}
          </div>
        )}
      </main>
    </div>
  );
}
