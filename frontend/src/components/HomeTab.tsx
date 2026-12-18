import { useMemo, useState } from 'react';
import { RotateCcw, Search, SearchX, X } from 'lucide-react';
import { DashboardTile, ReverseProxyConfig, SystemCapsule } from '../types';
import { AppTileCard } from './AppTileCard';

interface HomeTabProps {
  userName: string;
  tiles: DashboardTile[];
  capsule?: SystemCapsule;
  reverseProxy?: ReverseProxyConfig | null;
  isAdmin: boolean;
  serviceStates: Record<string, boolean>;
  iconCacheBust?: number;
  loading: boolean;
  loadError: string | null;
  onRetry: () => void;
  onToggleService: (slug: string, next: boolean) => void;
  onOpenSettings: () => void;
}

export function HomeTab({
  userName,
  tiles,
  capsule,
  reverseProxy,
  isAdmin,
  serviceStates,
  iconCacheBust,
  loading,
  loadError,
  onRetry,
  onToggleService,
  onOpenSettings,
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

  let kuroDialogue = `${userName}: Semua layanan siap~`;
  if (loadError) {
    kuroDialogue = `${userName}: Koneksi ke server terganggu`;
  } else if (loading && tiles.length === 0) {
    kuroDialogue = `${userName}: Memeriksa layanan server...`;
  } else if (tiles.length === 0) {
    kuroDialogue = `${userName}: Tambah webapp di Pengaturan yuk~`;
  } else if (offlineCount > 0) {
    kuroDialogue = `${userName}: ${offlineCount} layanan perlu dicek~`;
  } else if (capsule?.cpu_temp_c && capsule.cpu_temp_c >= 75) {
    kuroDialogue = `${userName}: Suhu server hangat (${capsule.cpu_temp_c.toFixed(1)}°C)`;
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
      {/* Hero Ghibli Illustration + Crisp Telemetry Strip */}
      <section
        id="capsule-bar-area"
        aria-label="Telemetri server"
        className="animate-anime-pop cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-telemetry overflow-hidden"
      >
        <div className="relative w-full h-36 sm:h-44 overflow-hidden bg-light-surface-container dark:bg-dark-surface-container">
          <img
            src="/assets/anime/scene-day.webp"
            alt="Ilustrasi ruang belajar cerah bergaya anime dengan server mini"
            width={960}
            height={536}
            fetchPriority="high"
            className="w-full h-full object-cover dark:hidden"
          />
          <img
            src="/assets/anime/scene-night.webp"
            alt="Ilustrasi ruang belajar malam hari bergaya anime dengan server mini"
            width={960}
            height={536}
            fetchPriority="high"
            className="w-full h-full object-cover hidden dark:block"
          />

          {/* Top status pills */}
          <div className="absolute top-sm inset-x-sm flex items-center justify-between gap-sm">
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant">
              <span
                className={`w-2 h-2 rounded-full ${
                  loadError ? 'bg-status-warn' : 'bg-status-live animate-live-breathe'
                }`}
                aria-hidden="true"
              />
              <span className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary">
                Net · {hasTailscale ? 'Tailscale' : 'LAN'}
              </span>
            </span>

            <span className="inline-flex items-center gap-1 px-2.5 py-1 rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant">
              <span className="font-label text-label-sm text-light-on-surface dark:text-dark-on-surface">
                {isSubdomainActive ? 'Subdomain' : 'Direct Port'}
              </span>
            </span>
          </div>

          {/* Dialogue badge */}
          <div className="absolute bottom-sm inset-x-sm flex items-center">
            <div className="inline-flex items-center gap-xs px-md py-xs rounded-pill bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary max-w-full">
              <span className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface truncate">
                {kuroDialogue}
              </span>
            </div>
          </div>
        </div>

        {/* Telemetry Row */}
        <div className="grid grid-cols-2 gap-sm p-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border-t border-light-outline-variant dark:border-dark-outline-variant">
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
        </div>
      </section>

      {/* Search & Category Filter */}
      <section aria-label="Pencarian dan filter kategori" className="flex flex-col gap-md">
        <form
          role="search"
          onSubmit={(e) => e.preventDefault()}
          className="relative flex items-center w-full bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant rounded-input focus-within:border-light-primary dark:focus-within:border-dark-primary focus-within:ring-1 focus-within:ring-light-primary dark:focus-within:ring-dark-primary transition-colors duration-filter-switch ease-filter-switch"
        >
          <label htmlFor="app-search" className="sr-only">
            Cari aplikasi
          </label>
          <input
            id="app-search"
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Cari aplikasi..."
            className="w-full bg-transparent border-0 py-sm pl-lg pr-11 font-body text-body-md text-light-on-surface dark:text-dark-on-surface placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant focus:outline-none focus:ring-0"
          />
          {query ? (
            <button
              type="button"
              onClick={() => setQuery('')}
              aria-label="Hapus pencarian"
              className="absolute right-1.5 inline-flex items-center justify-center w-9 h-9 rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-primary dark:hover:text-dark-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:scale-[0.96]"
            >
              <X className="w-4 h-4" aria-hidden="true" />
            </button>
          ) : (
            <span
              className="absolute right-3 inline-flex items-center justify-center text-light-on-surface-variant dark:text-dark-on-surface-variant pointer-events-none"
              aria-hidden="true"
            >
              <Search className="w-[18px] h-[18px]" />
            </span>
          )}
        </form>

        {categories.length > 0 && (
          <div
            className="flex items-center gap-sm overflow-x-auto scrollbar-none pb-0.5"
            role="tablist"
            aria-label="Kategori server"
          >
            <button
              type="button"
              role="tab"
              aria-selected={effectiveCategory === 'all'}
              onClick={() => setActiveCategory('all')}
              className={`shrink-0 inline-flex items-center justify-center min-h-[38px] px-lg py-1.5 rounded-pill font-label text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:scale-[0.96] transition-[transform,colors] duration-filter-switch ease-filter-switch ${
                effectiveCategory === 'all'
                  ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                  : 'bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface-variant dark:text-dark-on-surface-variant border border-light-outline-variant dark:border-dark-outline-variant hover:text-light-on-surface dark:hover:text-dark-on-surface'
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
                  className={`shrink-0 inline-flex items-center justify-center min-h-[38px] px-lg py-1.5 rounded-pill font-label text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:scale-[0.96] transition-[transform,colors] duration-filter-switch ease-filter-switch ${
                    selected
                      ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                      : 'bg-light-surface-container-low dark:bg-dark-surface-container text-light-on-surface-variant dark:text-dark-on-surface-variant border border-light-outline-variant dark:border-dark-outline-variant hover:text-light-on-surface dark:hover:text-dark-on-surface'
                  }`}
                >
                  {cat}
                </button>
              );
            })}
          </div>
        )}
      </section>

      {/* App Launcher Grid */}
      <main id="app-grid-area" className="flex flex-col gap-md">
        <div className="flex items-center justify-between gap-sm">
          <h2 className="font-label text-section-label uppercase text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Aplikasi
          </h2>
          <span className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant tabular-nums">
            {filteredTiles.length} aktif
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
              className="cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm active:translate-y-[2px]"
            >
              <RotateCcw className="w-4 h-4" aria-hidden="true" />
              <span>Coba Lagi</span>
            </button>
          </div>
        ) : loading && tiles.length === 0 ? (
          <div className="grid grid-cols-2 md:grid-cols-3 gap-grid-gap">
            {[0, 1, 2, 3].map((i) => (
              <div
                key={i}
                className="min-h-[136px] rounded-card bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant p-card-padding animate-pulse"
              />
            ))}
          </div>
        ) : tiles.length === 0 ? (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-xl text-center space-y-md">
            <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Belum ada aplikasi tersambung
            </p>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant leading-relaxed">
              Tambahkan webapp secara manual atau sinkronkan layanan dari server Anda melalui menu
              Pengaturan.
            </p>
            <button
              type="button"
              onClick={onOpenSettings}
              className="cel-card inline-flex items-center justify-center min-h-[44px] px-lg py-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-light-primary dark:focus-visible:ring-dark-primary active:translate-y-[2px]"
            >
              Buka Pengaturan &amp; Tambah
            </button>
          </div>
        ) : filteredTiles.length === 0 ? (
          <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-card p-xl text-center space-y-md">
            <SearchX
              className="w-7 h-7 mx-auto text-light-on-surface-variant dark:text-dark-on-surface-variant"
              aria-hidden="true"
            />
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Tidak ada aplikasi yang cocok.
            </p>
            <button
              type="button"
              onClick={() => {
                setQuery('');
                setActiveCategory('all');
              }}
              className="cel-card inline-flex items-center justify-center min-h-[44px] px-lg py-sm rounded-pill bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-on-surface dark:text-dark-on-surface active:translate-y-[2px]"
            >
              Reset Filter
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-2 md:grid-cols-3 gap-grid-gap items-stretch">
            {filteredTiles.map((tile, idx) => (
              <AppTileCard
                key={tile.id}
                tile={tile}
                reverseProxy={reverseProxy}
                isAdmin={isAdmin}
                isEnabled={serviceStates[tile.slug] ?? tile.status !== 'Down'}
                iconCacheBust={iconCacheBust}
                animIndex={idx}
                onToggleService={onToggleService}
              />
            ))}
          </div>
        )}
      </main>
    </div>
  );
}
