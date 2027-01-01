import { TileItem } from '../types';
import { normalizeTargetUrl, sanitizeSubdomainSlug } from './urlResolver';

export interface ProxyConfigGenInput {
  baseDomain: string;
  scheme: 'https' | 'http' | string;
  hallPort: number;
  tiles: TileItem[];
  aiRouterPort?: number | null;
}

export function buildSslipDomain(ip: string): string {
  const clean = ip.trim();
  if (!clean) return '';
  return `${clean.replace(/\./g, '-')}.sslip.io`;
}

function cleanUpstream(targetUrl: string): string {
  const norm = normalizeTargetUrl(targetUrl);
  try {
    const u = new URL(norm);
    return `${u.protocol}//${u.host}`;
  } catch {
    return norm || 'http://127.0.0.1:8080';
  }
}

export function generateCaddyfile({
  baseDomain,
  scheme,
  hallPort,
  tiles,
  aiRouterPort,
}: ProxyConfigGenInput): string {
  const domain = baseDomain.trim().replace(/^\.+|\.+$/g, '') || 'home.bumiayu.lan';
  const activeScheme = scheme === 'http' ? 'http' : 'https';
  const prefix = activeScheme === 'http' ? 'http://' : '';
  const hallOrigin = `${activeScheme}://hall.${domain}`;

  const blocks: string[] = [
    `# Caddyfile untuk Bumiayu Hall v2 dan WebApps`,
    `# Simpan ke /etc/caddy/Caddyfile lalu jalankan: sudo systemctl reload caddy`,
    ``,
    `${prefix}hall.${domain} {`,
    `    reverse_proxy 127.0.0.1:${hallPort}`,
    `}`,
  ];

  let hasRouterTile = false;
  for (const t of tiles) {
    const sub = sanitizeSubdomainSlug(t.slug);
    if (sub === '9router' || sub === '9router-go' || sub === '9routerx') {
      hasRouterTile = true;
    }
    const upstream = cleanUpstream(t.target_url);
    blocks.push(
      ``,
      `# ${t.name} (${t.category})`,
      `${prefix}${sub}.${domain} {`,
      `    reverse_proxy ${upstream}`,
      `    header {`,
      `        -X-Frame-Options`,
      `        Content-Security-Policy "frame-ancestors 'self' ${hallOrigin}"`,
      `    }`,
      `}`
    );
  }

  if (aiRouterPort && !hasRouterTile) {
    blocks.push(
      ``,
      `# AI Router Gateway (9router)`,
      `${prefix}9router.${domain} {`,
      `    reverse_proxy 127.0.0.1:${aiRouterPort}`,
      `    header {`,
      `        -X-Frame-Options`,
      `        Content-Security-Policy "frame-ancestors 'self' ${hallOrigin}"`,
      `    }`,
      `}`
    );
  }

  return blocks.join('\n');
}

export function generateNginxConfig({
  baseDomain,
  scheme,
  hallPort,
  tiles,
  aiRouterPort,
}: ProxyConfigGenInput): string {
  const domain = baseDomain.trim().replace(/^\.+|\.+$/g, '') || 'home.bumiayu.lan';
  const activeScheme = scheme === 'http' ? 'http' : 'https';
  const hallOrigin = `${activeScheme}://hall.${domain}`;
  const listenLine = activeScheme === 'https' ? '    listen 443 ssl http2;' : '    listen 80;';
  const sslComment =
    activeScheme === 'https'
      ? `    # Sesuaikan path sertifikat TLS Anda:\n    # ssl_certificate /etc/ssl/certs/${domain}.crt;\n    # ssl_certificate_key /etc/ssl/private/${domain}.key;\n`
      : '';

  const buildServerBlock = (
    serverName: string,
    upstream: string,
    label: string,
    allowEmbed: boolean
  ) =>
    [
      `# ${label}`,
      `server {`,
      listenLine,
      `    server_name ${serverName};`,
      sslComment.trimEnd(),
      `    client_max_body_size 0;`,
      `    location / {`,
      `        proxy_pass ${upstream};`,
      `        proxy_http_version 1.1;`,
      `        proxy_set_header Upgrade $http_upgrade;`,
      `        proxy_set_header Connection "upgrade";`,
      `        proxy_set_header Host $host;`,
      `        proxy_set_header X-Real-IP $remote_addr;`,
      `        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`,
      `        proxy_set_header X-Forwarded-Proto $scheme;`,
      `        proxy_buffering off;`,
      `        proxy_read_timeout 86400s;`,
      allowEmbed ? `        proxy_hide_header X-Frame-Options;` : '',
      allowEmbed
        ? `        add_header Content-Security-Policy "frame-ancestors 'self' ${hallOrigin}" always;`
        : '',
      `    }`,
      `}`,
    ]
      .filter((line) => line !== '')
      .join('\n');

  const sections: string[] = [
    `# Konfigurasi Nginx Reverse Proxy Bumiayu Hall v2 (WebSocket, streaming, dan embed Kantor)`,
    `# Simpan ke /etc/nginx/sites-available/bumiayu-hall lalu aktifkan dan reload nginx`,
    ``,
    buildServerBlock(`hall.${domain}`, `http://127.0.0.1:${hallPort}`, 'Bumiayu Hall', false),
  ];

  let hasRouterTile = false;
  for (const t of tiles) {
    const sub = sanitizeSubdomainSlug(t.slug);
    if (sub === '9router' || sub === '9router-go' || sub === '9routerx') {
      hasRouterTile = true;
    }
    const upstream = cleanUpstream(t.target_url);
    sections.push(
      '',
      buildServerBlock(`${sub}.${domain}`, upstream, `${t.name} (${t.category})`, true)
    );
  }

  if (aiRouterPort && !hasRouterTile) {
    sections.push(
      '',
      buildServerBlock(
        `9router.${domain}`,
        `http://127.0.0.1:${aiRouterPort}`,
        'AI Router Gateway',
        true
      )
    );
  }

  return sections.join('\n');
}
