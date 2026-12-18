import { useEffect, useState } from 'react';
import { TileItem } from '../types';
import { AppIcon, isKnownAppIcon } from './IconPicker';

interface AppLogoProps {
  tile: Pick<TileItem, 'name' | 'slug' | 'icon' | 'icon_url' | 'color'>;
  cacheBust?: number;
  variant?: 'tile' | 'compact';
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

export function AppLogo({ tile, cacheBust, variant = 'tile' }: AppLogoProps) {
  const overrideUrl = tile.icon_url?.trim();
  const imgSrc = overrideUrl
    ? overrideUrl
    : `/api/apps/${encodeURIComponent(tile.slug)}/icon${cacheBust ? `?v=${cacheBust}` : ''}`;

  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [imgSrc]);

  const boxSizeClass = variant === 'compact' ? 'w-9 h-9 rounded-sm p-1' : 'w-11 h-11 rounded-icon p-1.5';
  const dim = variant === 'compact' ? 36 : 44;

  if (!imgFailed) {
    return (
      <div
        className={`${boxSizeClass} shrink-0 bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-center overflow-hidden`}
      >
        <img
          src={imgSrc}
          alt=""
          width={dim}
          height={dim}
          loading="lazy"
          decoding="async"
          onError={() => setImgFailed(true)}
          className="w-full h-full object-contain"
        />
      </div>
    );
  }

  if (isKnownAppIcon(tile.icon)) {
    return (
      <div
        className={`${boxSizeClass} shrink-0 bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-center text-light-primary dark:text-dark-primary`}
      >
        <AppIcon
          name={tile.icon}
          className={variant === 'compact' ? 'w-4 h-4' : 'w-[22px] h-[22px]'}
        />
      </div>
    );
  }

  const initials = getAppInitials(tile.name);
  return (
    <div
      className={`${boxSizeClass} shrink-0 bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-center font-title font-bold text-light-primary dark:text-dark-primary ${
        variant === 'compact' ? 'text-xs' : 'text-sm'
      }`}
    >
      {initials}
    </div>
  );
}
