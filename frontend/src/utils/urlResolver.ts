import { ReverseProxyConfig, TileItem } from '../types';

export interface ResolvedAppUrl {
  href: string;
  mode: 'custom' | 'subdomain' | 'direct';
  displayLabel: string;
}

export function normalizeTargetUrl(input: string): string {
  const trimmed = input.trim();
  if (!trimmed) return '';
  if (/^https?:\/\//i.test(trimmed)) {
    return trimmed;
  }
  if (/^:\d+/.test(trimmed)) {
    return `http://127.0.0.1${trimmed}`;
  }
  return `http://${trimmed}`;
}

export function sanitizeSubdomainSlug(slug: string): string {
  const cleaned = slug
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return cleaned || 'app';
}

export function resolveAppUrl(
  tile: Pick<TileItem, 'slug' | 'target_url' | 'public_url'>,
  reverseProxy?: ReverseProxyConfig | null,
  loc?: { hostname: string; protocol: string }
): ResolvedAppUrl {
  const custom = tile.public_url?.trim();
  if (custom) {
    const normalized = normalizeTargetUrl(custom);
    return {
      href: normalized,
      mode: 'custom',
      displayLabel: normalized.replace(/^https?:\/\//i, ''),
    };
  }

  const baseDomain = reverseProxy?.base_domain?.trim().replace(/^\.+|\.+$/g, '') ?? '';
  if (reverseProxy?.enabled && baseDomain) {
    const scheme = reverseProxy.scheme === 'http' ? 'http' : 'https';
    const sub = sanitizeSubdomainSlug(tile.slug);
    const href = `${scheme}://${sub}.${baseDomain}`;
    return {
      href,
      mode: 'subdomain',
      displayLabel: `${sub}.${baseDomain}`,
    };
  }

  const activeHost =
    loc?.hostname ||
    (typeof window !== 'undefined' ? window.location.hostname : '127.0.0.1') ||
    '127.0.0.1';

  const normalizedTarget = normalizeTargetUrl(tile.target_url);
  try {
    const parsed = new URL(normalizedTarget);
    if (
      parsed.hostname === '127.0.0.1' ||
      parsed.hostname === 'localhost' ||
      parsed.hostname === '0.0.0.0' ||
      parsed.hostname === '::1' ||
      parsed.hostname === '[::1]'
    ) {
      parsed.hostname = activeHost;
    }
    const href = parsed.toString().replace(/\/$/, '') || parsed.toString();
    return {
      href,
      mode: 'direct',
      displayLabel: `${parsed.hostname}${parsed.port ? `:${parsed.port}` : ''}`,
    };
  } catch {
    return {
      href: normalizedTarget || '#',
      mode: 'direct',
      displayLabel: normalizedTarget,
    };
  }
}
