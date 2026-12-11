import { useEffect, useState } from 'react';
import {
  BookOpen,
  ChevronDown,
  ChevronUp,
  Compass,
  KeyRound,
  Lock,
  Plus,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
  Unlock,
} from 'lucide-react';
import { AppConfig, MastermindConnectionStatus, SystemInfo, TileItem } from '../types';
import { AppLogo } from './AppLogo';

interface SettingsTabProps {
  config: AppConfig;
  systemInfo: SystemInfo | null;
  mastermindStatus?: MastermindConnectionStatus | null;
  adminToken?: string | null;
  isAdmin: boolean;
  cardClass: string;
  userName: string;
  avatarUrl: string;
  themePreset: string;
  iconCacheBust?: number;
  accentHex?: string;
  onIconsRefreshed?: () => void;
  onChangeUserName: (name: string) => void;
  onChangeAvatarUrl: (url: string) => void;
  onSelectTheme: (preset: string) => void;
  onSaveConfig: (cfg: AppConfig) => Promise<void>;
  onSyncServerApps: () => Promise<void>;
  onReplayGuide: () => void;
  onAdminLogin: (password: string) => Promise<string | null>;
  onLockAdmin: () => void;
  onServerAction: (action: string, rootPassword: string) => Promise<boolean>;
}

const THEME_OPTIONS = [
  { id: 'slate', label: 'Slate Dark', hex: '#38bdf8' },
  { id: 'matcha', label: 'Matcha Forest', hex: '#34d399' },
  { id: 'teak', label: 'Central Java Teak', hex: '#f59e0b' },
  { id: 'hokkaido', label: 'Hokkaido Snow', hex: '#0284c7' },
];

export function SettingsTab({
  config,
  systemInfo,
  mastermindStatus,
  adminToken,
  isAdmin,
  cardClass,
  userName,
  avatarUrl,
  themePreset,
  iconCacheBust,
  accentHex,
  onIconsRefreshed,
  onChangeUserName,
  onChangeAvatarUrl,
  onSelectTheme,
  onSaveConfig,
  onSyncServerApps,
  onReplayGuide,
  onAdminLogin,
  onLockAdmin,
  onServerAction,
}: SettingsTabProps) {
  const [adminPassword, setAdminPassword] = useState('');
  const [loginError, setLoginError] = useState('');
  const [statusMsg, setStatusMsg] = useState('');
  const [syncing, setSyncing] = useState(false);
  const [refreshingIcons, setRefreshingIcons] = useState(false);

  // Mastermind v2 Bridge Settings
  const [mmUrl, setMmUrl] = useState(config.mastermind_api_url || 'https://127.0.0.1:8443');
  const [mmToken, setMmToken] = useState(config.mastermind_bridge_token || '');
  const [mmInsecure, setMmInsecure] = useState(Boolean(config.mastermind_insecure_tls));
  const [mmLocalScan, setMmLocalScan] = useState(Boolean(config.enable_local_port_scan));
  const [testingMm, setTestingMm] = useState(false);

  // Manual App Add form
  const [appName, setAppName] = useState('');
  const [appTarget, setAppTarget] = useState('http://127.0.0.1:');
  const [appCategory, setAppCategory] = useState('Server');

  // Collapsible YAML editor
  const [showYaml, setShowYaml] = useState(false);
  const [yamlText, setYamlText] = useState('');

  // Root action inline confirmation (replaces window.prompt)
  const [pendingAction, setPendingAction] = useState<string | null>(null);
  const [rootPwdInput, setRootPwdInput] = useState('');

  // Password change
  const [pwdRole, setPwdRole] = useState<'admin' | 'root'>('admin');
  const [curPwd, setCurPwd] = useState('');
  const [newPwd, setNewPwd] = useState('');

  // 3-Question Admin Password Reset
  const [showResetBox, setShowResetBox] = useState(false);
  const [recoveryConfigured, setRecoveryConfigured] = useState(false);
  const [recoveryQuestions, setRecoveryQuestions] = useState<string[]>([
    'Di mana rumah tinggal ibu Anda?',
    'Apa hobi favorit Anda?',
    'Apa makanan kesukaan Anda?',
  ]);
  const [recoveryAnswers, setRecoveryAnswers] = useState<[string, string, string]>(['', '', '']);
  const [resetNewPwd, setResetNewPwd] = useState('');
  const [resetMsg, setResetMsg] = useState('');

  const [setupQuestions, setSetupQuestions] = useState<[string, string, string]>([
    'Di mana rumah tinggal ibu Anda?',
    'Apa hobi favorit Anda?',
    'Apa makanan kesukaan Anda?',
  ]);
  const [setupAnswers, setSetupAnswers] = useState<[string, string, string]>(['', '', '']);

  useEffect(() => {
    fetch('/api/auth/recovery-questions')
      .then((r) => r.json())
      .then((data) => {
        setRecoveryConfigured(Boolean(data.configured));
        if (Array.isArray(data.questions) && data.questions.length === 3) {
          setRecoveryQuestions(data.questions);
          setSetupQuestions([data.questions[0], data.questions[1], data.questions[2]]);
        }
      })
      .catch(() => {});
  }, [isAdmin]);

  useEffect(() => {
    if (isAdmin && showYaml) {
      fetch('/api/config/yaml')
        .then((r) => r.text())
        .then(setYamlText)
        .catch(() => {});
    }
  }, [isAdmin, showYaml, config]);

  const flash = (msg: string) => {
    setStatusMsg(msg);
    setTimeout(() => setStatusMsg(''), 3000);
  };

  const handleUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoginError('');
    const err = await onAdminLogin(adminPassword);
    if (err) {
      setLoginError(err);
    } else {
      setAdminPassword('');
      flash('Mode Admin dibuka.');
    }
  };

  const handleSync = async () => {
    setSyncing(true);
    try {
      await onSyncServerApps();
      flash('Daftar aplikasi disinkronkan dengan server.');
    } finally {
      setSyncing(false);
    }
  };

  const handleRefreshIcons = async () => {
    setRefreshingIcons(true);
    try {
      const tok = adminToken || localStorage.getItem('bumiayu_admin_token') || '';
      const res = await fetch('/api/apps/icons/refresh', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ admin_token: tok }),
      });
      if (res.ok) {
        const data = await res.json();
        flash(`Ikon aplikasi dimuat ulang (${data.refreshed}/${data.total}).`);
        onIconsRefreshed?.();
      } else {
        flash(`Gagal memuat ulang ikon (${res.status}): ${await res.text()}`);
      }
    } catch (e) {
      flash(`Error memuat ulang ikon: ${String(e)}`);
    } finally {
      setRefreshingIcons(false);
    }
  };

  const handleAddManualApp = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!appName.trim() || !appTarget.trim()) return;
    const slug = appName
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '') || `app-${Date.now()}`;
    const newTile: TileItem = {
      id: `${slug}-${Date.now()}`,
      name: appName.trim(),
      slug,
      target_url: appTarget.trim(),
      icon: 'globe',
      color: '#38bdf8',
      size: 'medium',
      category: appCategory.trim() || 'Server',
    };
    await onSaveConfig({ ...config, tiles: [...config.tiles, newTile] });
    setAppName('');
    setAppTarget('http://127.0.0.1:');
    flash(`"${newTile.name}" ditambahkan.`);
  };

  const handleRemoveTile = async (id: string) => {
    await onSaveConfig({
      ...config,
      tiles: config.tiles.filter((t) => t.id !== id),
    });
    flash('Aplikasi dihapus.');
  };

  const handleSaveYaml = async () => {
    const res = await fetch('/api/config/yaml', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ yaml: yamlText }),
    });
    if (res.ok) {
      flash('YAML disimpan.');
      window.location.reload();
    } else {
      flash(await res.text());
    }
  };

  const handleConfirmRootAction = async () => {
    if (!pendingAction) return;
    const ok = await onServerAction(pendingAction, rootPwdInput);
    if (ok) {
      flash(`Aksi "${pendingAction}" dikirim.`);
      setPendingAction(null);
      setRootPwdInput('');
    } else {
      flash('Sandi Root salah.');
    }
  };

  const handleChangePassword = async () => {
    const res = await fetch('/api/auth/change-password', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ role: pwdRole, current_password: curPwd, new_password: newPwd }),
    });
    if (res.ok) {
      flash(`Sandi ${pwdRole} berhasil diubah.`);
      setCurPwd('');
      setNewPwd('');
    } else {
      flash(await res.text());
    }
  };

  return (
    <div className="space-y-4 animate-fade-up pb-6">
      <div className="flex items-center justify-between">
        <h2 className="text-base font-bold">Pengaturan</h2>
        <span className="text-[11px] font-mono opacity-55">
          v{systemInfo?.version ?? '0.7.00'} · Port {systemInfo?.active_port ?? 1001}
        </span>
      </div>

      {statusMsg && (
        <div className="px-3.5 py-2.5 rounded-xl bg-sky-500/15 border border-sky-500/30 text-xs text-sky-300">
          {statusMsg}
        </div>
      )}

      {/* Section 1: Profil & Tema (Semua Pengguna) */}
      <section className={`p-4 rounded-2xl border space-y-3.5 ${cardClass}`}>
        <div className="text-xs font-semibold uppercase tracking-wider opacity-60">
          Profil & Tampilan
        </div>

        <div className="grid grid-cols-1 gap-2.5">
          <div>
            <label className="block text-[11px] opacity-65 mb-1">Nama Tampilan</label>
            <input
              type="text"
              value={userName}
              onChange={(e) => onChangeUserName(e.target.value)}
              className="w-full px-3 py-2 rounded-xl bg-black/20 border border-white/10 text-xs focus:outline-none focus:border-sky-500"
            />
          </div>
          <div>
            <label className="block text-[11px] opacity-65 mb-1">URL Foto Profil</label>
            <input
              type="text"
              value={avatarUrl}
              onChange={(e) => onChangeAvatarUrl(e.target.value)}
              placeholder="https://..."
              className="w-full px-3 py-2 rounded-xl bg-black/20 border border-white/10 text-xs focus:outline-none focus:border-sky-500"
            />
          </div>
        </div>

        <div>
          <label className="block text-[11px] opacity-65 mb-1.5">Tema Warna</label>
          <div className="grid grid-cols-2 gap-2">
            {THEME_OPTIONS.map((t) => {
              const active = themePreset === t.id;
              return (
                <button
                  key={t.id}
                  onClick={() => onSelectTheme(t.id)}
                  className={`flex items-center gap-2 px-3 py-2 rounded-xl border text-xs font-medium text-left transition active:scale-95 ${
                    active ? 'border-sky-500 bg-sky-500/10' : 'border-white/10 bg-white/5'
                  }`}
                >
                  <span className="w-3 h-3 rounded-full shrink-0" style={{ backgroundColor: t.hex }} />
                  <span className="truncate">{t.label}</span>
                </button>
              );
            })}
          </div>
        </div>
      </section>

      {/* Section 2: Bantuan & Panduan Penggunaan (Semua Pengguna) */}
      <section className={`p-4 rounded-2xl border space-y-3 ${cardClass}`}>
        <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider opacity-60">
          <BookOpen className="w-3.5 h-3.5" />
          <span>Bantuan & Cara Penggunaan</span>
        </div>

        <p className="text-xs opacity-75 leading-relaxed">
          <strong>Bumiayu Hall</strong> bekerja sebagai jembatan aplikasi web di server Anda. Setiap
          layanan diakses melalui jalur aman <code className="px-1 py-0.5 rounded bg-white/10">/p/nama-app/</code> sehingga
          tetap berada di satu domain dan tidak melempar Anda keluar dari PWA iPhone.
        </p>

        <ol className="text-xs opacity-75 space-y-1.5 list-decimal list-inside">
          <li>Ketuk kartu aplikasi di tab <strong>Home</strong> untuk membukanya secara langsung.</li>
          <li>Pantau CPU, RAM, Disk, dan proses aktif di tab <strong>Performa</strong>.</li>
          <li>Buka kunci Admin di bawah jika ingin menambah, menghapus, atau menyinkronkan layanan server.</li>
        </ol>

        <button
          onClick={onReplayGuide}
          className="w-full py-2.5 rounded-xl bg-white/10 active:scale-[0.98] text-xs font-semibold flex items-center justify-center gap-2 transition"
        >
          <Compass className="w-4 h-4 text-sky-400" />
          <span>Mulai Tutorial Langkah Demi Langkah</span>
        </button>
      </section>

      {/* Section 3: Akses Administrator (Unlock-to-Manage) */}
      <section id="settings-admin-area" className={`p-4 rounded-2xl border space-y-4 ${cardClass}`}>
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider opacity-60">
            {isAdmin ? <Unlock className="w-3.5 h-3.5 text-emerald-400" /> : <Lock className="w-3.5 h-3.5" />}
            <span>Akses Administrator</span>
          </div>
          {isAdmin && (
            <button
              onClick={onLockAdmin}
              className="text-[11px] px-2.5 py-1 rounded-lg bg-white/10 active:scale-95 font-medium"
            >
              Kunci Kembali
            </button>
          )}
        </div>

        {!isAdmin ? (
          <div className="space-y-3">
            <form onSubmit={handleUnlock} className="space-y-2.5">
              <p className="text-xs opacity-65">
                Masukkan sandi Admin untuk mengelola daftar aplikasi, sinkronisasi server, dan kontrol sistem.
              </p>
              <div className="flex gap-2">
                <input
                  type="password"
                  value={adminPassword}
                  onChange={(e) => setAdminPassword(e.target.value)}
                  placeholder="Sandi Admin..."
                  className="flex-1 px-3 py-2 rounded-xl bg-black/20 border border-white/10 text-xs focus:outline-none focus:border-sky-500"
                />
                <button
                  type="submit"
                  className="px-4 py-2 rounded-xl bg-sky-600 text-white text-xs font-semibold active:scale-95 transition flex items-center gap-1.5"
                >
                  <ShieldCheck className="w-3.5 h-3.5" /> Buka Kunci
                </button>
              </div>
              {loginError && <p className="text-[11px] text-red-400">{loginError}</p>}
            </form>

            <div className="pt-2 border-t border-white/10">
              <button
                type="button"
                onClick={() => {
                  setShowResetBox((s) => !s);
                  setResetMsg('');
                }}
                className="text-[11px] text-sky-400 hover:underline font-medium"
              >
                Lupa Sandi? Reset dengan 3 Pertanyaan Verifikasi
              </button>

              {showResetBox && (
                <div className="mt-3 p-3 rounded-xl bg-black/25 border border-white/10 space-y-2.5">
                  {!recoveryConfigured ? (
                    <p className="text-[11px] opacity-70 leading-relaxed">
                      3 pertanyaan verifikasi belum diatur oleh Admin. Jika ini instalasi baru,
                      gunakan sandi default <code className="px-1 py-0.5 rounded bg-white/10">admin123</code> lalu
                      atur 3 pertanyaan keamanan di dalam panel Admin.
                    </p>
                  ) : (
                    <>
                      <div className="text-xs font-semibold">Jawab Semua 3 Pertanyaan Verifikasi</div>
                      {recoveryQuestions.map((q, idx) => (
                        <div key={idx} className="space-y-1">
                          <label className="block text-[11px] opacity-75">
                            {idx + 1}. {q}
                          </label>
                          <input
                            type="text"
                            value={recoveryAnswers[idx]}
                            onChange={(e) => {
                              const next: [string, string, string] = [...recoveryAnswers] as [string, string, string];
                              next[idx] = e.target.value;
                              setRecoveryAnswers(next);
                            }}
                            placeholder="Jawaban Anda..."
                            className="w-full px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 text-xs"
                          />
                        </div>
                      ))}
                      <input
                        type="password"
                        value={resetNewPwd}
                        onChange={(e) => setResetNewPwd(e.target.value)}
                        placeholder="Sandi Admin baru (min. 4 karakter)"
                        className="w-full px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 text-xs"
                      />
                      <button
                        type="button"
                        onClick={async () => {
                          setResetMsg('');
                          const res = await fetch('/api/auth/reset-admin', {
                            method: 'POST',
                            headers: { 'Content-Type': 'application/json' },
                            body: JSON.stringify({
                              answers: recoveryAnswers,
                              new_password: resetNewPwd,
                            }),
                          });
                          const data = await res.json();
                          if (res.ok && data.ok) {
                            setResetMsg('Sandi Admin berhasil direset! Silakan login dengan sandi baru.');
                            setRecoveryAnswers(['', '', '']);
                            setResetNewPwd('');
                          } else {
                            setResetMsg(data.error || 'Gagal mereset sandi.');
                          }
                        }}
                        className="w-full py-2 rounded-xl bg-amber-600 text-white text-xs font-semibold active:scale-95"
                      >
                        Reset Sandi Admin
                      </button>
                      {resetMsg && <p className="text-[11px] text-amber-300">{resetMsg}</p>}
                    </>
                  )}
                </div>
              )}
            </div>
          </div>
        ) : (
          <div className="space-y-4">
            {/* Koneksi Mastermind v2 */}
            <div className="p-3.5 rounded-xl bg-black/20 border border-white/10 space-y-2.5">
              <div className="flex items-center justify-between">
                <div className="text-xs font-semibold">Koneksi Mastermind v2</div>
                <span className="text-[11px] font-semibold">
                  {mastermindStatus?.status === 'connected' && <span className="text-emerald-400">Terhubung</span>}
                  {mastermindStatus?.status === 'token_missing' && <span className="text-amber-400">Token belum diatur</span>}
                  {mastermindStatus?.status === 'token_invalid' && <span className="text-rose-400">Token ditolak (401)</span>}
                  {mastermindStatus?.status === 'unreachable' && <span className="text-rose-400">Tidak terjangkau</span>}
                  {!mastermindStatus?.status && <span className="opacity-55">Memeriksa...</span>}
                </span>
              </div>
              {mastermindStatus?.last_error && (
                <div className="text-[11px] text-rose-300">{mastermindStatus.last_error}</div>
              )}
              <div className="space-y-2">
                <input
                  type="text"
                  value={mmUrl}
                  onChange={(e) => setMmUrl(e.target.value)}
                  placeholder="https://127.0.0.1:8443"
                  className="w-full px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 text-xs font-mono"
                />
                <input
                  type="password"
                  value={mmToken}
                  onChange={(e) => setMmToken(e.target.value)}
                  placeholder="Bridge Token (X-Bumiayu-Bridge-Token)"
                  className="w-full px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 text-xs font-mono"
                />
                <label className="flex items-center gap-2 text-[11px] opacity-80">
                  <input
                    type="checkbox"
                    checked={mmInsecure}
                    onChange={(e) => setMmInsecure(e.target.checked)}
                  />
                  <span>Izinkan sertifikat TLS self-signed</span>
                </label>
                <label className="flex items-center gap-2 text-[11px] opacity-80">
                  <input
                    type="checkbox"
                    checked={mmLocalScan}
                    onChange={(e) => setMmLocalScan(e.target.checked)}
                  />
                  <span>Aktifkan deteksi layanan web lokal nyata (opsional)</span>
                </label>
              </div>
              <div className="flex gap-2 pt-1">
                <button
                  type="button"
                  disabled={testingMm}
                  onClick={async () => {
                    setTestingMm(true);
                    try {
                      const res = await fetch('/api/v1/mastermind/test', {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json' },
                        body: JSON.stringify({
                          admin_token: adminToken || '',
                          mastermind_api_url: mmUrl,
                          mastermind_bridge_token: mmToken,
                          mastermind_insecure_tls: mmInsecure,
                        }),
                      });
                      const data = await res.json();
                      flash(
                        data.connection_status === 'connected'
                          ? `Terhubung (${data.apps?.length ?? 0} app ditemukan).`
                          : data.last_error || `Status: ${data.connection_status}`
                      );
                    } finally {
                      setTestingMm(false);
                    }
                  }}
                  className="px-3 py-1.5 rounded-xl bg-white/10 text-xs font-semibold active:scale-95 disabled:opacity-50"
                >
                  {testingMm ? 'Menguji...' : 'Test Koneksi'}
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
                    flash('Konfigurasi Mastermind disimpan.');
                  }}
                  className="px-3 py-1.5 rounded-xl bg-sky-600 text-white text-xs font-semibold active:scale-95"
                >
                  Simpan Koneksi
                </button>
              </div>
            </div>

            {/* Sinkronisasi Server Nyata */}
            <div className="p-3 rounded-xl bg-black/20 border border-white/10 space-y-2.5">
              <div className="space-y-2">
                <div>
                  <div className="text-xs font-semibold">Sinkronisasi Aplikasi Server</div>
                  <div className="text-[11px] opacity-55">
                    Ambil layanan nyata dari Mastermind & port lokal aktif, serta bersihkan aplikasi lama yang mati.
                  </div>
                </div>
                <div className="flex flex-wrap gap-2">
                  <button
                    onClick={handleSync}
                    disabled={syncing}
                    className="px-3 py-2 rounded-xl bg-sky-600 text-white text-xs font-semibold shrink-0 flex items-center gap-1.5 active:scale-95 disabled:opacity-50"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${syncing ? 'animate-spin' : ''}`} />
                    <span>{syncing ? 'Menyinkronkan...' : 'Sinkronkan'}</span>
                  </button>
                  <button
                    type="button"
                    onClick={handleRefreshIcons}
                    disabled={refreshingIcons}
                    className="px-3 py-2 rounded-xl bg-white/10 hover:bg-white/15 text-xs font-semibold shrink-0 flex items-center gap-1.5 active:scale-95 disabled:opacity-50"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${refreshingIcons ? 'animate-spin' : ''}`} />
                    <span>{refreshingIcons ? 'Memuat...' : 'Muat Ulang Ikon'}</span>
                  </button>
                </div>
              </div>
            </div>

            {/* Tambah Aplikasi Manual */}
            <form onSubmit={handleAddManualApp} className="space-y-2">
              <div className="text-xs font-semibold">Tambah Jembatan Aplikasi Manual</div>
              <div className="grid grid-cols-2 gap-2">
                <input
                  type="text"
                  value={appName}
                  onChange={(e) => setAppName(e.target.value)}
                  placeholder="Nama Aplikasi"
                  className="px-3 py-2 rounded-xl bg-black/20 border border-white/10 text-xs"
                />
                <input
                  type="text"
                  value={appCategory}
                  onChange={(e) => setAppCategory(e.target.value)}
                  placeholder="Kategori"
                  className="px-3 py-2 rounded-xl bg-black/20 border border-white/10 text-xs"
                />
              </div>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={appTarget}
                  onChange={(e) => setAppTarget(e.target.value)}
                  placeholder="http://127.0.0.1:8080"
                  className="flex-1 px-3 py-2 rounded-xl bg-black/20 border border-white/10 text-xs font-mono"
                />
                <button
                  type="submit"
                  className="px-3 py-2 rounded-xl bg-emerald-600 text-white text-xs font-semibold flex items-center gap-1 active:scale-95"
                >
                  <Plus className="w-3.5 h-3.5" /> Tambah
                </button>
              </div>
            </form>

            {/* Daftar Aplikasi Aktif */}
            <div className="space-y-1.5">
              <div className="text-xs font-semibold">Aplikasi Terdaftar ({config.tiles.length})</div>
              {config.tiles.length === 0 ? (
                <div className="text-[11px] opacity-55 py-2">
                  Belum ada aplikasi terdaftar. Tekan Sinkronkan atau tambah manual di atas.
                </div>
              ) : (
                config.tiles.map((t) => (
                  <div
                    key={t.id}
                    className="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-black/20 border border-white/10"
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <AppLogo
                        tile={t}
                        cacheBust={iconCacheBust}
                        variant="compact"
                        accentHex={accentHex}
                      />
                      <div className="min-w-0">
                        <div className="text-xs font-semibold truncate">{t.name}</div>
                        <div className="text-[10px] opacity-55 font-mono truncate">
                          /p/{t.slug}/ → {t.target_url}
                        </div>
                      </div>
                    </div>
                    <button
                      onClick={() => handleRemoveTile(t.id)}
                      className="p-1.5 text-red-400 hover:bg-red-500/15 rounded-lg shrink-0"
                      aria-label={`Hapus ${t.name}`}
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))
              )}
            </div>

            {/* Aksi Cepat Sistem + Inline Root Verification */}
            <div className="space-y-2 pt-2 border-t border-white/10">
              <div className="text-xs font-semibold">Aksi Cepat Sistem</div>
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    await fetch('/api/v1/mobile/action', {
                      method: 'POST',
                      headers: { 'Content-Type': 'application/json' },
                      body: JSON.stringify({ action: 'restart_proxy' }),
                    });
                    flash('Proxy di-restart.');
                  }}
                  className="flex-1 py-2 rounded-xl bg-sky-600/80 text-white text-[11px] font-semibold active:scale-95"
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
                    flash('Cache dibersihkan.');
                  }}
                  className="flex-1 py-2 rounded-xl bg-emerald-600/80 text-white text-[11px] font-semibold active:scale-95"
                >
                  Clear Cache
                </button>
                <button
                  onClick={() => setPendingAction('reboot')}
                  className="flex-1 py-2 rounded-xl bg-red-600/80 text-white text-[11px] font-semibold active:scale-95"
                >
                  Reboot
                </button>
              </div>

              {pendingAction && (
                <div className="p-3 rounded-xl bg-black/30 border border-amber-500/30 space-y-2">
                  <div className="text-[11px] font-semibold text-amber-300">
                    Konfirmasi Sandi Root untuk "{pendingAction}"
                  </div>
                  <div className="flex gap-2">
                    <input
                      type="password"
                      value={rootPwdInput}
                      onChange={(e) => setRootPwdInput(e.target.value)}
                      placeholder="Sandi Root..."
                      className="flex-1 px-2.5 py-1.5 rounded-lg bg-black/40 border border-white/15 text-xs"
                    />
                    <button
                      onClick={handleConfirmRootAction}
                      className="px-3 py-1.5 rounded-lg bg-amber-600 text-white text-xs font-semibold"
                    >
                      Jalankan
                    </button>
                    <button
                      onClick={() => {
                        setPendingAction(null);
                        setRootPwdInput('');
                      }}
                      className="px-2.5 py-1.5 rounded-lg bg-white/10 text-xs"
                    >
                      Batal
                    </button>
                  </div>
                </div>
              )}
            </div>

            {/* Ubah Sandi Admin & Root */}
            <div className="space-y-2 pt-2 border-t border-white/10">
              <div className="flex items-center gap-1.5 text-xs font-semibold">
                <KeyRound className="w-3.5 h-3.5" />
                <span>Ubah Sandi (Argon2)</span>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={() => setPwdRole('admin')}
                  className={`px-3 py-1 rounded-lg text-xs ${pwdRole === 'admin' ? 'bg-sky-600 text-white' : 'bg-white/10'}`}
                >
                  Admin
                </button>
                <button
                  onClick={() => setPwdRole('root')}
                  className={`px-3 py-1 rounded-lg text-xs ${pwdRole === 'root' ? 'bg-amber-600 text-white' : 'bg-white/10'}`}
                >
                  Root
                </button>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <input
                  type="password"
                  value={curPwd}
                  onChange={(e) => setCurPwd(e.target.value)}
                  placeholder="Sandi lama"
                  className="px-3 py-1.5 rounded-xl bg-black/20 border border-white/10 text-xs"
                />
                <input
                  type="password"
                  value={newPwd}
                  onChange={(e) => setNewPwd(e.target.value)}
                  placeholder="Sandi baru"
                  className="px-3 py-1.5 rounded-xl bg-black/20 border border-white/10 text-xs"
                />
              </div>
              <button
                onClick={handleChangePassword}
                className="px-3 py-1.5 rounded-xl bg-emerald-600 text-white text-xs font-semibold"
              >
                Simpan Sandi Baru
              </button>
            </div>

            {/* Atur 3 Pertanyaan Verifikasi (Reset Sandi Admin) */}
            <div className="space-y-2.5 pt-2 border-t border-white/10">
              <div className="text-xs font-semibold">
                Atur 3 Pertanyaan Verifikasi (Reset Sandi Admin)
              </div>
              <p className="text-[11px] opacity-60">
                Ketiganya wajib dijawab benar jika suatu saat Anda lupa sandi Admin.
              </p>
              {[0, 1, 2].map((idx) => (
                <div key={idx} className="space-y-1">
                  <input
                    type="text"
                    value={setupQuestions[idx]}
                    onChange={(e) => {
                      const next: [string, string, string] = [...setupQuestions] as [string, string, string];
                      next[idx] = e.target.value;
                      setSetupQuestions(next);
                    }}
                    placeholder={`Pertanyaan ${idx + 1}`}
                    className="w-full px-3 py-1.5 rounded-xl bg-black/20 border border-white/10 text-xs"
                  />
                  <input
                    type="text"
                    value={setupAnswers[idx]}
                    onChange={(e) => {
                      const next: [string, string, string] = [...setupAnswers] as [string, string, string];
                      next[idx] = e.target.value;
                      setSetupAnswers(next);
                    }}
                    placeholder={`Jawaban mudah diingat #${idx + 1}`}
                    className="w-full px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 text-xs"
                  />
                </div>
              ))}
              <button
                type="button"
                onClick={async () => {
                  const res = await fetch('/api/auth/recovery-setup', {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({
                      admin_token: adminToken || '',
                      items: [0, 1, 2].map((i) => ({
                        question: setupQuestions[i],
                        answer: setupAnswers[i],
                      })),
                    }),
                  });
                  if (res.ok) {
                    setRecoveryConfigured(true);
                    setRecoveryQuestions([...setupQuestions]);
                    setSetupAnswers(['', '', '']);
                    flash('3 pertanyaan verifikasi berhasil disimpan.');
                  } else {
                    flash(await res.text());
                  }
                }}
                className="px-3 py-1.5 rounded-xl bg-sky-600 text-white text-xs font-semibold active:scale-95"
              >
                Simpan 3 Pertanyaan
              </button>
            </div>

            {/* Collapsible Manual YAML Editor */}
            <div className="pt-2 border-t border-white/10">
              <button
                onClick={() => setShowYaml((s) => !s)}
                className="w-full flex items-center justify-between text-xs font-semibold opacity-75"
              >
                <span>Editor YAML Lanjutan (config.yaml)</span>
                {showYaml ? <ChevronUp className="w-4 h-4" /> : <ChevronDown className="w-4 h-4" />}
              </button>
              {showYaml && (
                <div className="mt-2.5 space-y-2">
                  <textarea
                    value={yamlText}
                    onChange={(e) => setYamlText(e.target.value)}
                    rows={10}
                    className="w-full font-mono text-[11px] bg-black/40 border border-white/15 rounded-xl p-2.5 text-emerald-300 focus:outline-none focus:border-sky-500"
                  />
                  <button
                    onClick={handleSaveYaml}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-sky-600 text-white text-xs font-semibold"
                  >
                    <Save className="w-3.5 h-3.5" /> Simpan YAML
                  </button>
                </div>
              )}
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
