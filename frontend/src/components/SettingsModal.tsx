import { useEffect, useState } from 'react';
import { ExternalLink, Eye, EyeOff, Plus, RefreshCw, Save, Trash2, Wifi, X } from 'lucide-react';
import { AppConfig, DiscoveredApp, MastermindConnectionStatus, SystemInfo, TileItem, TileSize } from '../types';

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
  config: AppConfig;
  systemInfo: SystemInfo | null;
  mastermindStatus?: MastermindConnectionStatus | null;
  adminToken?: string;
  onSaveConfig: (cfg: AppConfig) => Promise<void>;
  onReplayGuide: () => void;
  onSwitchToUserMode?: () => void;
  onSelectTheme?: (preset: string) => void;
}

const PRESETS: Omit<TileItem, 'id'>[] = [
  { name: 'Mastermind', slug: 'mastermind', target_url: 'https://127.0.0.1:8443', icon: 'brain', color: '#0078D7', size: 'wide', category: 'Core' },
  { name: 'Portainer', slug: 'portainer', target_url: 'http://127.0.0.1:9000', icon: 'box', color: '#107C10', size: 'medium', category: 'System' },
  { name: 'AdGuard Home', slug: 'adguard', target_url: 'http://127.0.0.1:3001', icon: 'shield', color: '#68217A', size: 'small', category: 'Network' },
  { name: 'Jellyfin', slug: 'jellyfin', target_url: 'http://127.0.0.1:8096', icon: 'film', color: '#D83B01', size: 'small', category: 'Media' },
  { name: 'Home Assistant', slug: 'homeassistant', target_url: 'http://127.0.0.1:8123', icon: 'home', color: '#038387', size: 'medium', category: 'IoT' },
];

export function SettingsModal({
  open,
  onClose,
  config,
  systemInfo,
  mastermindStatus,
  adminToken,
  onSaveConfig,
  onReplayGuide,
  onSwitchToUserMode,
  onSelectTheme,
}: SettingsModalProps) {
  const [tab, setTab] = useState<'presets' | 'mastermind' | 'yaml' | 'system'>('presets');
  const [yamlText, setYamlText] = useState('');
  const [discovered, setDiscovered] = useState<DiscoveredApp[]>([]);
  const [scanning, setScanning] = useState(false);
  const [statusMsg, setStatusMsg] = useState('');
  const [pwdRole, setPwdRole] = useState<'admin' | 'root'>('admin');
  const [curPwd, setCurPwd] = useState('');
  const [newPwd, setNewPwd] = useState('');

  const [mmUrl, setMmUrl] = useState(config.mastermind_api_url || 'https://127.0.0.1:8443');
  const [mmToken, setMmToken] = useState(config.mastermind_bridge_token || '');
  const [showToken, setShowToken] = useState(false);
  const [mmInsecure, setMmInsecure] = useState(Boolean(config.mastermind_insecure_tls));
  const [mmLocalScan, setMmLocalScan] = useState(Boolean(config.enable_local_port_scan));
  const [testingMm, setTestingMm] = useState(false);
  const [mmTestResult, setMmTestResult] = useState<string>('');

  const handleChangePassword = async () => {
    const res = await fetch('/api/auth/change-password', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ role: pwdRole, current_password: curPwd, new_password: newPwd }),
    });
    if (res.ok) {
      setStatusMsg(`Sandi ${pwdRole} berhasil diubah!`);
      setCurPwd('');
      setNewPwd('');
    } else {
      setStatusMsg(await res.text());
    }
    setTimeout(() => setStatusMsg(''), 3000);
  };

  useEffect(() => {
    if (!open) return;
    fetch('/api/config/yaml')
      .then((r) => r.text())
      .then(setYamlText)
      .catch(() => {});
  }, [open, config]);

  if (!open) return null;

  const scanApps = async () => {
    setScanning(true);
    try {
      const res = await fetch('/api/discover');
      const data = await res.json();
      setDiscovered(data);
    } finally {
      setScanning(false);
    }
  };

  const addTile = async (item: Omit<TileItem, 'id'>) => {
    const newTile: TileItem = { ...item, id: `${item.slug}-${Date.now()}` };
    const updated: AppConfig = { ...config, tiles: [...config.tiles, newTile] };
    await onSaveConfig(updated);
    setStatusMsg(`"${item.name}" ditambahkan!`);
    setTimeout(() => setStatusMsg(''), 2500);
  };

  const removeTile = async (id: string) => {
    const updated: AppConfig = {
      ...config,
      tiles: config.tiles.filter((t) => t.id !== id),
    };
    await onSaveConfig(updated);
  };

  const cycleSize = async (id: string) => {
    const order: TileSize[] = ['small', 'medium', 'wide'];
    const updated: AppConfig = {
      ...config,
      tiles: config.tiles.map((t) => {
        if (t.id !== id) return t;
        const next = order[(order.indexOf(t.size) + 1) % order.length];
        return { ...t, size: next };
      }),
    };
    await onSaveConfig(updated);
  };

  const saveYaml = async () => {
    const res = await fetch('/api/config/yaml', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ yaml: yamlText }),
    });
    if (res.ok) {
      setStatusMsg('YAML berhasil disimpan!');
      window.location.reload();
    } else {
      setStatusMsg(await res.text());
    }
  };

  return (
    <div className="fixed inset-0 z-40 bg-black/80 backdrop-blur-sm flex items-end sm:items-center justify-center p-0 sm:p-4">
      <div className="w-full max-w-2xl max-h-[90vh] bg-[#14161a] border border-white/15 sm:rounded-xl flex flex-col overflow-hidden text-white">
        <div className="flex items-center justify-between px-5 py-4 border-b border-white/10">
          <h2 className="text-lg font-bold">Pengaturan Bumiayu Hall</h2>
          <button onClick={onClose} className="p-1 text-white/60 hover:text-white">
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="flex border-b border-white/10 text-xs sm:text-sm font-medium">
          <button
            onClick={() => setTab('presets')}
            className={`flex-1 py-3 ${tab === 'presets' ? 'border-b-2 border-sky-500 text-sky-400' : 'text-white/60'}`}
          >
            Preset & Scan
          </button>
          <button
            onClick={() => setTab('mastermind')}
            className={`flex-1 py-3 ${tab === 'mastermind' ? 'border-b-2 border-sky-500 text-sky-400' : 'text-white/60'}`}
          >
            Mastermind v2
          </button>
          <button
            onClick={() => setTab('yaml')}
            className={`flex-1 py-3 ${tab === 'yaml' ? 'border-b-2 border-sky-500 text-sky-400' : 'text-white/60'}`}
          >
            Manual YAML
          </button>
          <button
            onClick={() => setTab('system')}
            className={`flex-1 py-3 ${tab === 'system' ? 'border-b-2 border-sky-500 text-sky-400' : 'text-white/60'}`}
          >
            Sistem & Keamanan
          </button>
        </div>

        {statusMsg && (
          <div className="bg-sky-600/20 border-b border-sky-500/30 px-5 py-2 text-xs text-sky-300">
            {statusMsg}
          </div>
        )}

        {tab === 'mastermind' && (
          <div className="p-5 space-y-4 overflow-y-auto max-h-[65vh]">
            <div className="flex items-center justify-between bg-white/5 border border-white/10 p-3">
              <div>
                <div className="text-xs text-white/60">Status Koneksi Mastermind</div>
                <div className="text-sm font-semibold mt-0.5">
                  {mastermindStatus?.status === 'connected' && <span className="text-emerald-400">Terhubung</span>}
                  {mastermindStatus?.status === 'token_missing' && <span className="text-amber-400">Token belum diatur</span>}
                  {mastermindStatus?.status === 'token_invalid' && <span className="text-rose-400">Token ditolak (401)</span>}
                  {mastermindStatus?.status === 'unreachable' && <span className="text-rose-400">Tidak terjangkau</span>}
                  {!mastermindStatus?.status && <span className="text-white/50">Memeriksa...</span>}
                </div>
                {mastermindStatus?.last_error && (
                  <div className="text-xs text-rose-300 mt-1">{mastermindStatus.last_error}</div>
                )}
              </div>
              <a
                href={mmUrl || 'https://127.0.0.1:8443'}
                target="_blank"
                rel="noreferrer"
                className="flex items-center gap-1.5 px-3 py-1.5 bg-white/10 hover:bg-white/20 text-xs font-medium"
              >
                <ExternalLink className="w-3.5 h-3.5" />
                Buka Mastermind UI
              </a>
            </div>

            <div className="space-y-3">
              <div>
                <label className="block text-xs text-white/70 mb-1">Base URL Mastermind v2</label>
                <input
                  type="text"
                  value={mmUrl}
                  onChange={(e) => setMmUrl(e.target.value)}
                  placeholder="https://127.0.0.1:8443"
                  className="w-full bg-black/40 border border-white/15 px-3 py-2 text-sm text-white"
                />
              </div>

              <div>
                <label className="block text-xs text-white/70 mb-1">Bridge Token (X-Bumiayu-Bridge-Token)</label>
                <div className="flex gap-2">
                  <input
                    type={showToken ? 'text' : 'password'}
                    value={mmToken}
                    onChange={(e) => setMmToken(e.target.value)}
                    placeholder="Tempel token dari sudo mastermind setup"
                    className="flex-1 bg-black/40 border border-white/15 px-3 py-2 text-sm text-white font-mono"
                  />
                  <button
                    type="button"
                    onClick={() => setShowToken(!showToken)}
                    className="px-3 bg-white/10 hover:bg-white/20 text-white/80"
                    title={showToken ? 'Sembunyikan token' : 'Lihat token'}
                  >
                    {showToken ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                  </button>
                </div>
              </div>

              <label className="flex items-center gap-2 text-xs text-white/80 cursor-pointer">
                <input
                  type="checkbox"
                  checked={mmInsecure}
                  onChange={(e) => setMmInsecure(e.target.checked)}
                />
                Terima sertifikat HTTPS self-signed untuk host remote (Tailscale/LAN)
              </label>

              <label className="flex items-center gap-2 text-xs text-white/80 cursor-pointer">
                <input
                  type="checkbox"
                  checked={mmLocalScan}
                  onChange={(e) => setMmLocalScan(e.target.checked)}
                />
                Aktifkan pemindaian port lokal (default mati demi keamanan)
              </label>
            </div>

            {mmTestResult && (
              <div className="bg-black/40 border border-white/15 p-3 text-xs text-white/80">
                {mmTestResult}
              </div>
            )}

            <div className="flex flex-wrap gap-2 pt-2">
              <button
                type="button"
                disabled={testingMm}
                onClick={async () => {
                  setTestingMm(true);
                  setMmTestResult('');
                  try {
                    const tok = adminToken || localStorage.getItem('bumiayu_admin_token') || '';
                    const res = await fetch('/api/v1/mastermind/test', {
                      method: 'POST',
                      headers: { 'Content-Type': 'application/json' },
                      body: JSON.stringify({
                        admin_token: tok,
                        mastermind_api_url: mmUrl,
                        mastermind_bridge_token: mmToken,
                        mastermind_insecure_tls: mmInsecure,
                      }),
                    });
                    if (!res.ok) {
                      setMmTestResult(`Gagal uji koneksi (${res.status}): ${await res.text()}`);
                    } else {
                      const data = await res.json();
                      if (data.connection_status === 'connected') {
                        setMmTestResult(`Berhasil terhubung! Ditemukan ${data.apps?.length ?? 0} aplikasi.`);
                      } else {
                        setMmTestResult(`Status: ${data.connection_status} — ${data.last_error || ''}`);
                      }
                    }
                  } catch (e) {
                    setMmTestResult(`Error: ${String(e)}`);
                  } finally {
                    setTestingMm(false);
                  }
                }}
                className="flex items-center gap-1.5 px-4 py-2 bg-white/10 hover:bg-white/20 text-xs font-medium"
              >
                <Wifi className="w-3.5 h-3.5" />
                {testingMm ? 'Menguji...' : 'Uji Koneksi'}
              </button>

              <button
                type="button"
                onClick={async () => {
                  await onSaveConfig({
                    ...config,
                    mastermind_api_url: mmUrl,
                    mastermind_bridge_token: mmToken,
                    mastermind_insecure_tls: mmInsecure,
                    enable_local_port_scan: mmLocalScan,
                  });
                  setStatusMsg('Konfigurasi Mastermind disimpan!');
                  setTimeout(() => setStatusMsg(''), 3000);
                }}
                className="flex items-center gap-1.5 px-4 py-2 bg-sky-600 hover:bg-sky-500 text-xs font-medium"
              >
                <Save className="w-3.5 h-3.5" />
                Simpan Konfigurasi
              </button>
            </div>
          </div>
        )}

        <div className="p-5 overflow-y-auto space-y-5 flex-1">
          {tab === 'presets' && (
            <>
              <div>
                <div className="flex items-center justify-between mb-2">
                  <h3 className="text-sm font-semibold text-white/90">Deteksi Otomatis (Mastermind & Port Lokal)</h3>
                  <button
                    onClick={scanApps}
                    disabled={scanning}
                    className="flex items-center gap-1.5 text-xs px-3 py-1.5 rounded bg-sky-600 hover:bg-sky-500 disabled:opacity-50"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${scanning ? 'animate-spin' : ''}`} />
                    {scanning ? 'Memindai...' : 'Scan Port Lokal'}
                  </button>
                </div>
                {discovered.length > 0 && (
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 mb-4">
                    {discovered.map((app) => (
                      <div key={app.port} className="flex items-center justify-between p-2.5 rounded bg-white/5 border border-white/10">
                        <div>
                          <div className="text-xs font-semibold">{app.name}</div>
                          <div className="text-[11px] text-white/50">:{app.port} ({app.source})</div>
                        </div>
                        <button
                          onClick={() =>
                            addTile({
                              name: app.name,
                              slug: app.slug,
                              target_url: app.target_url,
                              icon: app.icon,
                              color: '#0078D7',
                              size: 'medium',
                              category: 'Discovered',
                            })
                          }
                          className="p-1.5 rounded bg-sky-600 hover:bg-sky-500"
                        >
                          <Plus className="w-4 h-4" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div>
                <h3 className="text-sm font-semibold text-white/90 mb-2">Preset Populer (Tinggal Klik)</h3>
                <div className="flex flex-wrap gap-2">
                  {PRESETS.map((p) => (
                    <button
                      key={p.slug}
                      onClick={() => addTile(p)}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded text-xs font-medium bg-white/10 hover:bg-white/20"
                    >
                      <Plus className="w-3.5 h-3.5" /> {p.name}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <h3 className="text-sm font-semibold text-white/90 mb-2">Tile Aktif ({config.tiles.length})</h3>
                <div className="space-y-2">
                  {config.tiles.map((t) => (
                    <div key={t.id} className="flex items-center justify-between p-2.5 rounded bg-white/5 border border-white/10">
                      <div className="min-w-0">
                        <div className="text-sm font-semibold truncate">{t.name}</div>
                        <div className="text-xs text-white/50 truncate">/p/{t.slug}/ → {t.target_url}</div>
                      </div>
                      <div className="flex items-center gap-2 shrink-0">
                        <button
                          onClick={() => cycleSize(t.id)}
                          className="px-2 py-1 text-[11px] rounded bg-white/10 hover:bg-white/20 uppercase"
                        >
                          {t.size}
                        </button>
                        <button
                          onClick={() => removeTile(t.id)}
                          className="p-1.5 text-red-400 hover:bg-red-500/20 rounded"
                        >
                          <Trash2 className="w-4 h-4" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </>
          )}

          {tab === 'yaml' && (
            <div className="space-y-3">
              <p className="text-xs text-white/60">
                Edit langsung isi <code>config.yaml</code> di bawah ini untuk kustomisasi penuh.
              </p>
              <textarea
                value={yamlText}
                onChange={(e) => setYamlText(e.target.value)}
                rows={14}
                className="w-full font-mono text-xs bg-black/50 border border-white/15 rounded p-3 text-emerald-300 focus:outline-none focus:border-sky-500"
              />
              <button
                onClick={saveYaml}
                className="flex items-center gap-2 px-4 py-2 rounded bg-sky-600 hover:bg-sky-500 text-xs font-semibold"
              >
                <Save className="w-4 h-4" /> Simpan YAML
              </button>
            </div>
          )}

          {tab === 'system' && (
            <div className="space-y-4 text-xs">
              <div className="p-3.5 rounded bg-white/5 border border-white/10 space-y-1.5">
                <div className="font-semibold text-sm text-white mb-1">Informasi Server & Jaringan</div>
                <div>Versi: <span className="text-sky-400 font-mono">v{systemInfo?.version ?? '-'}</span></div>
                <div>Port Aktif: <span className="text-emerald-400 font-mono">{systemInfo?.active_port ?? 1001}</span></div>
                <div>IP LAN: <span className="font-mono">{systemInfo?.lan_ip ?? 'Tidak terdeteksi'}</span></div>
                <div>Tailscale IP: <span className="font-mono text-sky-300">{systemInfo?.tailscale_ip ?? 'Tidak aktif'}</span></div>
                <div>Tailscale DNS: <span className="font-mono text-sky-300">{systemInfo?.tailscale_dns ?? '-'}</span></div>
                <div>
                  Web Server Sistem:{' '}
                  <span className="font-mono">
                    {systemInfo?.detected_web_servers.length
                      ? systemInfo.detected_web_servers.join(', ')
                      : 'Tidak ada (menggunakan built-in Rust server)'}
                  </span>
                </div>
              </div>

              <div className="p-3.5 rounded bg-white/5 border border-white/10 space-y-2.5">
                <div className="font-semibold text-sm text-white">Ubah Sandi Admin & Root (Argon2)</div>
                <div className="flex gap-2">
                  <button
                    onClick={() => setPwdRole('admin')}
                    className={`px-3 py-1 rounded text-xs ${pwdRole === 'admin' ? 'bg-sky-600' : 'bg-white/10'}`}
                  >
                    Admin
                  </button>
                  <button
                    onClick={() => setPwdRole('root')}
                    className={`px-3 py-1 rounded text-xs ${pwdRole === 'root' ? 'bg-amber-600' : 'bg-white/10'}`}
                  >
                    Root
                  </button>
                </div>
                <input
                  type="password"
                  value={curPwd}
                  onChange={(e) => setCurPwd(e.target.value)}
                  placeholder={`Sandi ${pwdRole} saat ini...`}
                  className="w-full px-3 py-1.5 rounded bg-black/40 border border-white/15 text-xs"
                />
                <input
                  type="password"
                  value={newPwd}
                  onChange={(e) => setNewPwd(e.target.value)}
                  placeholder={`Sandi ${pwdRole} baru...`}
                  className="w-full px-3 py-1.5 rounded bg-black/40 border border-white/15 text-xs"
                />
                <button
                  onClick={handleChangePassword}
                  className="px-3 py-1.5 rounded bg-emerald-600 hover:bg-emerald-500 text-xs font-semibold"
                >
                  Simpan Sandi Baru
                </button>
              </div>

              <div className="p-3.5 rounded bg-white/5 border border-white/10 space-y-2">
                <div className="font-semibold text-sm text-white">Aksi Cepat Sistem</div>
                <div className="flex gap-2">
                  <button
                    onClick={async () => {
                      await fetch('/api/v1/mobile/action', {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json' },
                        body: JSON.stringify({ action: 'restart_proxy' }),
                      });
                      setStatusMsg('Proxy di-restart!');
                    }}
                    className="flex-1 py-1.5 rounded bg-sky-600/80 active:scale-95 text-white text-[11px] font-semibold"
                  >
                    Restart Proxy
                  </button>
                  <button
                    onClick={async () => {
                      caches?.keys().then((ks) => ks.forEach((k) => caches.delete(k)));
                      await fetch('/api/v1/mobile/action', {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json' },
                        body: JSON.stringify({ action: 'clear_cache' }),
                      });
                      setStatusMsg('Cache dibersihkan!');
                    }}
                    className="flex-1 py-1.5 rounded bg-emerald-600/80 active:scale-95 text-white text-[11px] font-semibold"
                  >
                    Clear Cache
                  </button>
                  <button
                    onClick={async () => {
                      await fetch('/api/v1/mobile/action', {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json' },
                        body: JSON.stringify({ action: 'reboot_stb' }),
                      });
                      setStatusMsg('Perintah Reboot dikirim!');
                    }}
                    className="flex-1 py-1.5 rounded bg-red-600/80 active:scale-95 text-white text-[11px] font-semibold"
                  >
                    Reboot
                  </button>
                </div>
              </div>

              <div className="p-3.5 rounded bg-white/5 border border-white/10 space-y-2">
                <div className="font-semibold text-sm text-white">Preset Warna Tema</div>
                <div className="flex gap-2">
                  {[
                    { id: 'matcha', label: 'Matcha Forest' },
                    { id: 'hokkaido', label: 'Hokkaido Snow' },
                    { id: 'teak', label: 'Central Java Teak' },
                  ].map((t) => (
                    <button
                      key={t.id}
                      onClick={() => {
                        onSelectTheme?.(t.id);
                        setStatusMsg(`Tema ${t.label} aktif!`);
                      }}
                      className="flex-1 py-1.5 px-2 rounded bg-white/10 hover:bg-white/20 text-[11px] font-medium"
                    >
                      {t.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="p-3.5 rounded bg-white/5 border border-white/10 space-y-2">
                <div className="font-semibold text-sm text-white">Panduan Perangkat Baru</div>
                <p className="text-white/60">Tampilkan ulang tutorial panah interaktif seperti saat perangkat pertama kali login.</p>
                <button
                  onClick={() => {
                    onClose();
                    onReplayGuide();
                  }}
                  className="px-3 py-1.5 rounded bg-white/10 hover:bg-white/20 font-medium"
                >
                  Ulangi Panduan (Tutorial)
                </button>
                {onSwitchToUserMode && (
                  <button
                    onClick={onSwitchToUserMode}
                    className="ml-2 px-3 py-1.5 rounded bg-amber-600/80 hover:bg-amber-500 text-white font-medium"
                  >
                    Masuk ke User Mode
                  </button>
                )}
                </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
