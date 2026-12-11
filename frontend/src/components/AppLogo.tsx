import { useEffect, useState } from 'react';
import { TileItem } from '../types';
import { AppIcon, isKnownAppIcon } from './IconPicker';

interface AppLogoProps {
  tile: Pick<TileItem, 'name' | 'slug' | 'icon' | 'icon_url' | 'color'>;
  cacheBust?: number;
  variant?: 'tile' | 'compact';
  accentHex?: string;
}

function getAppInitials(name: string): string {
  const cleaned = name.trim();
  if (!cleaned) return '?';

  const words = cleaned.split(/[\s_-]+/).filter(Boolean);
  if (words.length >= 2) {
    return `${words[0][0]}${words[1][0]}`.toUpperCase();
  }

  const camelParts = cleaned.match(/[A-Z][a-z0-9]*/g);
  if (camelParts && camelParts.length >= 2) {
    return `${camelParts[0][0]}${camelParts[1][0]}`.toUpperCase();
  }

  return cleaned.slice(0, 2).toUpperCase();
}

export function AppLogo({
  tile,
  cacheBust,
  variant = 'tile',
  accentHex,
}: AppLogoProps) {
  const overrideUrl = tile.icon_url?.trim();
  const imgSrc = overrideUrl
    ? overrideUrl
    : `/api/apps/${encodeURIComponent(tile.slug)}/icon${cacheBust ? `?v=${cacheBust}` : ''}`;

  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [imgSrc]);

  if (!imgFailed) {
    if (variant === 'compact') {
      return (
        <div className="w-8 h-8 rounded-lg bg-white/95 p-1 shadow-sm flex items-center justify-center shrink-0 overflow-hidden">
          <img
            src={imgSrc}
            alt={tile.name}
            loading="lazy"
            decoding="async"
            onError={() => setImgFailed(true)}
            className="w-full h-full object-contain"
          />
        </div>
      );
    }

    return (
      <div className="w-11 h-11 rounded-xl bg-white/95 p-1.5 shadow-sm flex items-center justify-center shrink-0 overflow-hidden">
        <img
          src={imgSrc}
          alt={tile.name}
          loading="lazy"
          decoding="async"
          onError={() => setImgFailed(true)}
          className="w-full h-full object-contain"
        />
      </div>
    );
  }

  const accent = accentHex || tile.color || '#38bdf8';

  if (isKnownAppIcon(tile.icon)) {
    if (variant === 'compact') {
      return (
        <div
          className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
          style={{ backgroundColor: `${accent}22`, color: accent }}
        >
          <AppIcon name={tile.icon} className="w-4 h-4" />
        </div>
      );
    }
    return (
      <div
        className="w-11 h-11 rounded-xl flex items-center justify-center shrink-0"
        style={{ backgroundColor: `${accent}22`, color: accent }}
      >
        <AppIcon name={tile.icon} className="w-5 h-5" />
      </div>
    );
  }

  const initials = getAppInitials(tile.name);
  if (variant === 'compact') {
    return (
      <div
        className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0 text-[11px] font-bold"
        style={{ backgroundColor: `${accent}22`, color: accent }}
      >
        {initials}
      </div>
    );
  }

  return (
    <div
      className="w-11 h-11 rounded-xl flex items-center justify-center shrink-0 text-sm font-bold"
      style={{ backgroundColor: `${accent}22`, color: accent }}
    >
      {initials}
    </div>
  );
}
