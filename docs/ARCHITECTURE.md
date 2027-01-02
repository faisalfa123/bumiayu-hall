# Arsitektur Bumiayu Hall v2 (`docs/ARCHITECTURE.md`)

Bumiayu Hall v2 berperan sebagai **Control Plane ringan**, **Wadah Kantor Keep-Alive**, sekaligus **Gerbang Asisten AI Terjaga (Rp0)** untuk ekosistem aplikasi self-hosted pada perangkat ARM64/AMD64 (Amlogic S905X, Odroid C2, STB HG680P, server Linux rumah, atau lingkungan uji Windows/non-systemd).

Binary utama tetap di bawah batas **50 MB** (profil rilis ramping dengan `lto = "thin"` dan `strip = true`) karena tidak membundel binary aplikasi lain maupun `9router-go` di dalamnya. Setiap aplikasi (**Senandung**, **Bugar**, **DompetMungil**, maupun aplikasi custom) dan layanan AI **`9router-go`** dikelola sebagai unit `systemd` terpisah, dirutekan ulang lewat reverse proxy subdomain atau direct port, dan dapat dibuka di dalam wadah *iframe* persisten tanpa mematikan audio maupun koneksi WebSocket saat pengguna berpindah aplikasi.

## 0. Komponen Baru v2.2.00 (Asisten AI, SQLite Terpusat & Guardrail Rp0)

- **SQLite Terpusat (`hall.db` + `hall.key`)**: Menggunakan `rusqlite` bundled (FTS5 aktif, mode WAL, izin berkas `0600`) dan enkripsi simetris lokal `ChaCha20Poly1305` untuk menyimpan API key AI terenkripsi. Konfigurasi ini dibaca/ditulis sinkron oleh Web UI Admin dan Terminal TUI (`bumiayu-hall tui` / `bumiayu-hall-tui`). Berkas lama `config.yaml` dan `secrets.json` tetap dipertahankan.
- **Hybrid Routing & Hard Free-Only Guardrail (`src/ai_engine.rs`)**:
  - Jalur utama mengarah ke `9router-go` lokal (`http://127.0.0.1:20130/v1`, unit `bumiayu-9router.service`, ~42 MB RAM), dengan opsi cadangan langsung ke provider gratis OpenAI-compatible bila admin mengisi API key.
  - Constraint `CHECK (tier = 'free')` di SQLite ditambah pemeriksaan sebelum dispatch memblokir model berbayar.
  - Pelacakan token harian dan bulanan (`ai_token_usage`), rate limit anonim per sesi, ambang auto-switch default `90%`, serta cooldown otomatis pada HTTP `429`/`402`/billing error. Bila seluruh model gratis habis, sistem berhenti dengan pesan ramah di Rp0.
- **Zero-ID & RAG Medis (`src/privacy.rs`, `src/rag.rs`)**: Sensor lokal PII (`[USER]`, `[TELP_1]`, `[EMAIL_1]`, `[ID_1]`, `[ALAMAT_1]`) sebelum request keluar, detektor red-flag darurat lokal (119 / IGD), pencarian FTS5 lokal, dan pencarian web live yang tervalidasi ketat pada 6 domain whitelist (`kemkes.go.id`, `who.int`, `cdc.gov`, `nhs.uk`, `mayoclinic.org`, `medlineplus.gov`) dengan fallback otomatis ke FTS5 saat offline.
- **Bridge Aplikasi Ephemeral (`src/bridge.rs`)**: Deteksi aplikasi lokal 0-token (auto-start via `/api/v2/apps/:slug/ensure-running`), ekstraksi draft `PENDING` lintas aplikasi, dan pengiriman ke API asli **Bugar** (`POST /api/sync`) maupun **DompetMungil** (`POST /api/v1/transactions`) hanya setelah konfirmasi pengguna. Kredensial Bugar/DompetMungil diminta sementara saat konfirmasi dan tidak pernah disimpan di server.

## 0.1. Penyempurnaan v2.2.01

- **Opsi AI, Engine & Binding Non-Lokal (`src/db.rs`, `src/deps.rs`, `src/main.rs`, `src/v2_api.rs`, `src/tui.rs`)**: Kolom `chat_ai_enabled`, `ai_engine_kind` (`none`, `9router_go`, `9routerx`, `ollama`, `manual_openai`), `ai_bind_mode` (`local`, `tailscale`, `publish`), dan `ai_bind_host` dimigrasikan idempoten di `ai_settings`. Subperintah `bumiayu-hall init-ai` menyinkronkan pilihan installer TUI ke `hall.db` dan `config.yaml`.
- **Endpoint Admin Baru**: `POST /api/v2/admin/ai/test-connection` (uji `/v1/models` dengan timeout 4 detik) dan `POST /api/v2/admin/ai/apply-bind` (perbarui `HOST`/`BIND_ADDR` pada unit `systemd` router dan restart). Keduanya wajib `X-Admin-Token`.
- **Blok Reverse Proxy Router AI (`src/proxy_apply.rs`, `proxyConfigGen.ts`)**: `generate_caddyfile_with_ai`, `generate_nginx_config_with_ai`, dan `apply_and_reload_proxy_with_ai` menambahkan blok subdomain `9router.<domain>` saat mode `publish` aktif dengan `9router_go` (`20130`) atau `9routerx` (`20128`), melewati duplikasi bila tile router sudah ada.
- **Katalog 11 Aplikasi & Staging Arsip (`catalog.json`, `src/catalog.rs`, `src/manager.rs`)**: Mendukung pencocokan wildcard (`wildcard_match`), ekstraksi arsip `.tar.gz`/`.tgz` dan `.zip` (`archive_binary` via `stage_downloaded_binary`), serta template `{BIND_HOST}`.
- **Fallback Monogram Ikon SVG (`src/main.rs`)**: `app_icon_handler` mengembalikan HTTP `200 image/svg+xml` monogram deterministik alih-alih `404` bila ikon belum terdaftar atau gagal di-cache.

## 0.2. Penyempurnaan Koneksi & Diagnostik AI (v2.2.02)

- **Normalisasi URL & Probe `/v1/models` (`src/ai_engine.rs`)**: Menambahkan `normalize_openai_base_url` (otomatis menambah `/v1` jika URL hanya berisi host/port) dan `probe_router_models` (mengembalikan `reachable`, `auth_ok`, `status_code`, daftar `models`, `combo_models`, dan pesan diagnostik).
- **Resolusi Otomatis `free/auto` & Payload Non-Streaming (`src/ai_engine.rs`)**: Saat model `9router_go` memakai `model_id` bernilai `free/auto`, backend mengambil model nyata pertama dari `/v1/models` (memprioritaskan combo). Request `/chat/completions` kini menyertakan `"stream": false`, ringkasan detail error HTTP (maks 160 karakter tanpa kredensial), serta cooldown singkat 30 detik untuk error koneksi/HTTP.
- **Diagnostik Status Jujur & Endpoint Reset Cooldown (`src/v2_api.rs`, `src/db.rs`, `src/main.rs`)**:
  - `GET /api/v2/chat/status` kini memeriksa keterjangkauan gateway dan ketersediaan model (dengan tetap mempertahankan white-label penuh: mengembalikan `Belum Terhubung` bila gateway mati, API key ditolak, atau `/v1/models` kosong).
  - `POST /api/v2/admin/ai/test-connection` menerima `api_key` opsional dari form, memvalidasi `auth_ok` dan isi `/v1/models`, serta mengembalikan daftar model terdeteksi untuk dipilih langsung dari Web UI.
  - Endpoint admin baru `POST /api/v2/admin/ai/models/reset-cooldown` (wajib `X-Admin-Token`) mereset cooldown dan catatan `last_error` seluruh model. Menyimpan pengaturan AI (`PUT /api/v2/admin/ai/settings`) dan memperbarui model (`upsert_model`) juga mereset cooldown secara otomatis.
  - Panduan lengkap pengguna dan troubleshooting tersedia di [docs/AI_GUIDE.md](AI_GUIDE.md).

## 0.3. Integrasi Bridge API v1, Multi-Profil Anti Salah Akun & Anti-Halusinasi (v2.2.03)

- **Tabel Terpisah `bridge_profiles` & `bridge_profile_sessions` (`src/db.rs`)**:
  - Tabel `bridge_apps` tetap bebas kolom kredensial (URL registry saja). Token Bridge API v1 (`bhb_...`) Bugar dan DompetMungil disimpan terenkripsi `ChaCha20Poly1305` di `bridge_profiles`, bersama `pin_hash` Argon2 opsional, `bugar_account_label`, `dm_account_label`, `dm_default_account_id`, `dm_default_account_name`, `scopes`, dan penanda `is_default`.
  - `bridge_profile_sessions` menyimpan token sesi profil (berlaku 30 hari) setelah verifikasi PIN Argon2.
  - Kolom `profile_id` dan `account_label` ditambahkan secara idempoten ke `pending_drafts` untuk mengunci kepemilikan setiap draft dan menolak konfirmasi lintas profil (`HTTP 409 PROFILE_MISMATCH`).
- **Kontrak API Multi-Profil (`src/v2_api.rs`, `src/main.rs`)**:
  - Publik (tanpa membocorkan secret/token): `GET /api/v2/bridge/profiles`, `POST /api/v2/bridge/profiles/:id/unlock`, dan `GET /api/v2/bridge/profiles/:id/meta` (wajib `X-Profile-Token` bila profil berkunci PIN).
  - Admin (wajib `X-Admin-Token`): `POST /api/v2/admin/bridge/profiles`, `PUT /api/v2/admin/bridge/profiles/:id`, `DELETE /api/v2/admin/bridge/profiles/:id`, `POST /api/v2/admin/bridge/profiles/:id/test`, serta bidang `bridge_profiles` pada `GET /api/v2/admin/ai/overview`.
- **Alur Bridge API v1, Hybrid Seamless & Anti-Halusinasi (`src/bridge.rs`, `src/v2_api.rs`)**:
  - **Kirim & Idempotency**: menggunakan `POST /api/bridge/v1/logs` (Bugar) dan `POST /api/bridge/v1/transactions` (DompetMungil) dengan header `X-Bridge-Token` dan `Idempotency-Key: <draft.id>`. Mode legacy (`/api/sync` + PIN / login sementara) tetap dipertahankan bila token profil kosong.
  - **Konteks Baca Zero-ID**: `fetch_bridge_read_context` mengambil ringkasan baca saja dari `/api/bridge/v1/summary`, `/accounts`, dan `/categories` saat pesan meminta progres/kalori/saldo tanpa mengirimkan nama maupun PII. Nama profil dan label akun juga otomatis disensor ke `[USER]` oleh `mask_pii`.
  - **Konfirmasi Hybrid**: jika belum ada draft `PENDING` untuk profil aktif, chat selalu membuat Kartu Verifikasi `PENDING` terlebih dahulu melalui tag terstruktur `<bh_drafts>[...]</bh_drafts>` (fallback regex lokal untuk `food`, `workout`, `cardio`, `body_metric`, `habit` dengan default air putih `250 ml`, dan transaksi DompetMungil). Bila draft `PENDING` sudah ada, pengguna dapat menekan **Konfirmasi & Simpan** (1 klik) atau membalas persetujuan di chat sehingga backend mengeksekusi HTTP Bridge langsung (0 token AI).
  - **Anti-Halusinasi**: `enforce_anti_hallucination_reply` menulis ulang klaim tersimpan palsu apabila backend belum mengeksekusi konfirmasi HTTP `2xx`.
- **Perbaikan `9router-go` & UI Reload (`catalog.json`, `deploy/install.sh`, `src/ai_engine.rs`, `OfficeWorkspace.tsx`, `ChatOverlay.tsx`)**:
  - `DATA_DIR=/var/lib/9router` disamakan di `catalog.json` dan `deploy/install.sh` untuk menghindari split database SQLite.
  - `probe_router_models` menolak karakter sensor `•` (HTTP `400`) dan menampilkan ringkasan body error HTTP `401`/`403` asli.
  - `OfficeWorkspace.tsx` memakai `key={`${session.slug}-${session.reloadNonce ?? 0}`}` pada `<iframe>` agar tombol **Lihat di Bugar** / **Lihat di DompetMungil** langsung memuat ulang tampilan terbaru.

## 0.4. Master Bridge Token, Lazy 1-Step Login & Multi-Perangkat (v2.2.04)

- **Tabel Baru `bridge_master_config` & `bridge_device_sessions` (`src/db.rs`)**:
  - `bridge_master_config` menyimpan 1 token Master (`bhb_...`, scope `read`, `write`, `admin`) per aplikasi (`bugar` dan `dompetmungil`) terenkripsi `ChaCha20Poly1305`, beserta `last_verified_at`, `last_error`, dan `users_count`.
  - `bridge_device_sessions` menyimpan `token_hash` (SHA-256 hex dari token `bhd_<32-byte-base64url>`), `device_label`, tautan akun Bugar dan DompetMungil, dompet default DompetMungil, masa berlaku 30 hari, `last_used_at`, dan `revoked_at`. Validasi token memakai perbandingan constant-time.
  - Migrasi idempoten menambahkan `device_session_id` pada `pending_drafts`. Tabel `bridge_profiles` lama tetap disimpan utuh untuk kompatibilitas mundur.
- **Kontrak API v2.2.04 (`src/v2_api.rs`, `src/main.rs`)**:
  - Admin (wajib `X-Admin-Token`): `PUT /api/v2/admin/bridge/master`, `POST /api/v2/admin/bridge/master/:app/test`, `GET /api/v2/admin/bridge/devices`, `DELETE /api/v2/admin/bridge/devices/:id`.
  - Perangkat (`X-Device-Token`): `GET /api/v2/bridge/device/status`, `GET /api/v2/bridge/device/directory?app=`, `POST /api/v2/bridge/device/link`, `PUT /api/v2/bridge/device/wallet`, `POST /api/v2/bridge/device/unlink`, `DELETE /api/v2/bridge/device/sessions/:id` (cek kepemilikan akun, menolak lintas akun dengan HTTP `403`).
- **Alur Confirm & Lazy Auto-Save (`src/bridge.rs`, `ChatOverlay.tsx`)**:
  - Bila Master Token aktif untuk aplikasi target, `confirm_draft_with_master` mewajibkan `device_session` tertaut ke akun aplikasi tersebut. Bila belum login, backend mengembalikan `HTTP 401 NEEDS_APP_LOGIN` (`needs_app_login: true`, `login_app`) sementara draft tetap `PENDING`.
  - Saat pengguna berhasil login melalui **Lazy 1-Step Login Modal**, frontend menyimpan token `bhd_...` dan langsung mengirim ulang konfirmasi `pendingLoginConfirm` dengan header `X-Device-Token`. Backend lalu meneruskan `X-Bridge-Token` (Master), `X-Bridge-Account-Id`, dan `Idempotency-Key: hall-draft-<id>` ke Bugar (`v0.1.9+`) atau DompetMungil (`V04.04.003+`).

## 0.5. Konsolidasi `9router-go` & Wrapper CLI Aplikasi (v2.2.05)

- **Satu Unit Kanonis `bumiayu-9router.service` (`src/manager.rs`, `catalog.json`, `deploy/install.sh`)**:
  - Installer memisahkan `9router-go` ke tahap Asisten AI `[1b/4]` saja dan menghapus entri ganda dari menu `[4/4]` aplikasi katalog (kini 10 aplikasi opsional).
  - `canonical_unit_name("9router-go")` mengembalikan `bumiayu-9router.service` agar konsisten dengan `deps.rs`, `tui.rs`, dan `deploy/install.sh`. Unit duplikat `bumiayu-9router-go.service` didaftarkan pada `legacy_units` di `catalog.json`, dihentikan, dinonaktifkan, dan dihapus otomatis saat update tanpa menyentuh `/var/lib/9router`, sementara `/usr/local/bin/9router-go` disinkronkan sebagai symlink ke binary di `/opt/bumiayu-apps/9router-go/9router-go`.
- **Wrapper CLI `/usr/local/bin/<slug>` (`src/manager.rs`, `deploy/install.sh`)**:
  - Setiap aplikasi terkelola selain `9router-go` mendapat skrip wrapper executable (`0755`) bertanda `# bumiayu-hall-cli-wrapper` yang memuat `/etc/bumiayu-apps/<slug>.env` dan default path data (`BUGAR_DB_PATH`/`BUGAR_HDD_DIR` untuk `bugar`, `DATA_DIR` untuk `dompetmungil`) lalu menjalankan `exec /opt/bumiayu-apps/<slug>/<slug> "$@"`.
  - File atau binary lama non-wrapper di `/usr/local/bin/<slug>` dicadangkan ke `/usr/local/bin/<slug>.pre-hall.bak` sebelum diganti. Pada proses `uninstall_app`, wrapper hanya dihapus bila memuat penanda `# bumiayu-hall-cli-wrapper`.

## 0.6. Perbaikan Installer Non-Hang & Preservasi Update (v2.2.06)

- **Deteksi TTY Aman untuk `curl | sudo bash` (`deploy/install.sh`)**:
  - Pada Debian 12 / DietPi dengan `Defaults use_pty`, piping ke `sudo bash` mengalokasikan pty terisolasi tanpa meneruskan input keyboard dari SSH. Installer mendeteksi kondisi ini lewat kombinasi `[ -t 0 ]`, nama proses induk (`sudo`/`doas`), dan `SUDO_USER`, lalu menonaktifkan dialog interaktif (`CAN_INTERACT=0`) agar `whiptail` tidak pernah hang.
  - Seluruh dialog `whiptail` yang menangkap nilai memakai `3>&1 1>/dev/tty 2>&3 < /dev/tty`, memeriksa status `TERM` serta flag `--no-whiptail` / `--text`, dan keluar bersih (`exit 130`) bila dialog awal dibatalkan.
- **Preservasi Konfigurasi AI pada `--update` (`deploy/install.sh`)**:
  - Mode `--update` melewatkan wizard AI (kecuali flag `--reconfigure-ai` diberikan), membaca nilai `ai_settings` yang sudah ada dari `/etc/bumiayu-hall/hall.db` (dengan fallback `Environment=HOST=` pada `bumiayu-9router.service`), serta tidak memanggil ulang `bumiayu-hall init-ai` agar mode `tailscale`/`publish` dan engine pilihan admin tidak tertimpa ke `local`.
  - Pembersihan unit duplikat `bumiayu-9router-go.service` juga dijalankan sebagai jaring pengaman bila kedua file unit ditemukan berdampingan.

## 1. Skema Arsitektur Sistem

```mermaid
flowchart TD
    User["Pengguna di Browser HP / PC (LAN atau Tailscale)"]

    subgraph ProxyLayer["Lapisan Reroute (Opsional / Direkomendasikan)"]
        Proxy["Caddy atau Nginx Reverse Proxy (Subdomain + Header frame-ancestors)"]
    end

    subgraph HallShell["Bumiayu Hall v2 (Rust Axum + React PWA, Port 1001)"]
        UI["Antarmuka 4 Tab: Home, Katalog, Performa + Topologi, Pengaturan"]
        Office["Wadah Kantor Keep-Alive (Iframe Pool maks 3 Normal / 2 Lite + Mini-Dock)"]
        API["REST API + SSE Stream /api/v1/events + Auth Argon2 X-Admin-Token"]
        Catalog["Catalog Engine (Embedded Default + Sync catalog.json + Custom App)"]
        AppMgr["Standalone App Manager (Arch Check, Download, SHA-256 Opsional, Rollback, Self-Update)"]
        ProxyGen["Proxy Config Generator + Auto-Reload Caddy / Nginx"]
        Monitor["Stateful SystemMonitor + Health Probe + Legacy Service Detector"]
    end

    subgraph LinuxHost["Host Linux ARM64 / AMD64 (Odroid C2 / STB HG680P)"]
        Systemd["systemd Daemon (Unit bumiayu-*.service atau deteksi unit lama)"]
        BinDir["/opt/bumiayu-apps/<slug>/ (Binary + .bak + metadata.json)"]
        DataDir["/var/lib/<slug>/ dan /mnt/hdd1/<slug>/ (Database & Media Aman)"]
        Apps["Aplikasi Aktif: Senandung (:8989), Bugar (:8080), DompetMungil (:1100)"]
    end

    GitHub["GitHub Releases (faisalfa123/* + checksums.txt + catalog.json)"]

    User -->|"HTTPS Subdomain atau Direct Port"| Proxy
    User -.->|"Fallback Direct Port"| UI
    Proxy -->|"hall.domain"| UI
    Proxy -->|"senandung / bugar / dompet.domain"| Apps
    UI <--> Office
    Office -.->|"Embed iframe beda origin + Fallback Tab Baru"| Proxy
    Office -.->|"Embed Direct Port"| Apps
    UI <--> API
    API --> Catalog
    API --> AppMgr
    API --> ProxyGen
    API --> Monitor
    Catalog -->|"Sync manifest & versi terbaru"| GitHub
    AppMgr -->|"Unduh binary & checksums.txt"| GitHub
    AppMgr --> BinDir
    AppMgr --> DataDir
    AppMgr -->|"start / stop / restart / enable"| Systemd
    ProxyGen -->|"Tulis config & reload"| Proxy
    Systemd --> Apps
    Monitor -->|"Cek port & status unit"| Apps
```

## 2. Alur Instalasi, Update, dan Auto-Rollback

```mermaid
flowchart TD
    Start["Admin klik Pasang / Update di Katalog (atau pilih di install.sh)"]
    Auth{"Validasi X-Admin-Token (Web) atau root (CLI)"}
    EnvCheck{"Deteksi OS Linux + systemd?"}
    SafeMode["Mode Aman Non-Systemd: tolak mutasi sistem, tampilkan panduan & simulasi read-only"]
    ArchCheck{"Binary cocok dengan arsitektur server (arm64 / amd64)?"}
    ArchWarn["Tampilkan status tidak kompatibel (misal Bugar khusus ARM64)"]
    DepCheck["Cek dependensi opsional (misal yt-dlp & ffmpeg untuk Senandung)"]
    PortPick["Pilih port: gunakan port eksisting/default, atau geser +1 jika terpakai"]
    Download["Unduh binary ke file staging (.tmp) + kirim progres via SSE"]
    ShaCheck{"checksums.txt tersedia di rilis?"}
    ShaVerify{"Hash SHA-256 cocok?"}
    ShaFail["Batalkan, hapus .tmp, laporkan kegagalan verifikasi"]
    ShaWarn["Catat peringatan di log SSE: checksum tidak tersedia, lanjutkan"]
    Backup["Hentikan service sementara & simpan binary lama ke binary.bak"]
    InstallBin["Pindahkan staging ke /opt/bumiayu-apps/<slug>/bin + siapkan /var/lib/<slug>"]
    WriteUnit["Tulis atau perbarui unit systemd + file env, jalankan daemon-reload & start"]
    Health{"Health-check HTTP ke localhost:port lulus dalam 15 detik?"}
    Rollback["AUTO-ROLLBACK: pulihkan binary.bak, restart unit lama, lapor error di SSE"]
    Register["Daftarkan / perbarui Tile di config.yaml + ekstrak ikon aplikasi"]
    ProxyReload{"Reverse Proxy aktif?"}
    ApplyProxy["Regenerasi Caddyfile / nginx.conf (dengan frame-ancestors) & reload service proxy"]
    Done["Selesai: aplikasi langsung tampil di Home, bisa dibuka di Kantor atau Tab Baru"]

    Start --> Auth
    Auth -->|"Gagal"| SafeMode
    Auth -->|"Lolos"| EnvCheck
    EnvCheck -->|"Tidak (Windows / Sandbox)"| SafeMode
    EnvCheck -->|"Ya"| ArchCheck
    ArchCheck -->|"Tidak tersedia"| ArchWarn
    ArchCheck -->|"Tersedia"| DepCheck
    DepCheck --> PortPick
    PortPick --> Download
    Download --> ShaCheck
    ShaCheck -->|"Ada"| ShaVerify
    ShaCheck -->|"Tidak ada"| ShaWarn
    ShaVerify -->|"Tidak cocok"| ShaFail
    ShaVerify -->|"Cocok"| Backup
    ShaWarn --> Backup
    Backup --> InstallBin
    InstallBin --> WriteUnit
    WriteUnit --> Health
    Health -->|"Gagal"| Rollback
    Health -->|"Lulus"| Register
    Register --> ProxyReload
    ProxyReload -->|"Ya"| ApplyProxy
    ProxyReload -->|"Tidak (Direct Port)"| Done
    ApplyProxy --> Done
```

## 3. Alur Mode Kantor (Keep-Alive Iframe & Mini-Dock)

```mermaid
flowchart TD
    Tap["Pengguna mengetuk kartu Senandung di tab Home"]
    Resolve["Hitung URL target: Subdomain Reverse Proxy (utama) atau Direct Port IP LAN/Tailscale"]
    ProtoCheck{"Terjadi Mixed Content (Hall HTTPS tetapi target HTTP)?"}
    WarnFallback["Tampilkan banner peringatan + tombol 1-klik Buka di Tab Baru"]
    AlreadyOpen{"Senandung sudah ada di Office Pool?"}
    FocusApp["Tampilkan iframe Senandung di depan, sembunyikan layar Hall"]
    CheckLimit{"Jumlah app di Pool mencapai batas (3 Normal / 2 Lite)?"}
    AskEvict["Tampilkan dialog konfirmasi: tutup aplikasi paling lama dibuka atau buka di Tab Baru"]
    MountIframe["Buat 1 iframe persisten untuk Senandung di Office Pool (origin terpisah)"]
    EmbedError{"Gagal dimuat / diblokir header keamanan?"}
    ActiveWork["Senandung berjalan penuh (audio, WebSocket, Room Play aktif)"]
    Action{"Aksi pengguna di bar workspace"}
    Minimize["Minimize: pindahkan iframe ke container offscreen invisible tanpa unmount; tampilkan chip di Mini-Dock"]
    SwitchOther["Pengguna buka Bugar: Bugar dimuat di iframe ke-2; iframe Senandung tetap hidup di background"]
    CloseApp["Tutup (Close): unmount iframe Senandung, lepas RAM browser, hapus dari Mini-Dock"]
    PopOut["Buka di Tab Baru: buka URL langsung di tab browser baru"]

    Tap --> Resolve
    Resolve --> ProtoCheck
    ProtoCheck -->|"Ya"| WarnFallback
    ProtoCheck -->|"Aman"| AlreadyOpen
    AlreadyOpen -->|"Ya"| FocusApp
    AlreadyOpen -->|"Belum"| CheckLimit
    CheckLimit -->|"Penuh"| AskEvict
    AskEvict -->|"Tutup terlama"| MountIframe
    AskEvict -->|"Tab Baru"| PopOut
    CheckLimit -->|"Masih muat"| MountIframe
    MountIframe --> FocusApp
    FocusApp --> EmbedError
    EmbedError -->|"Terdeteksi gagal"| WarnFallback
    EmbedError -->|"Normal"| ActiveWork
    ActiveWork --> Action
    Action -->|"Minimize / Kembali ke Hall"| Minimize
    Minimize --> SwitchOther
    Action -->|"Tutup"| CloseApp
    Action -->|"Tab Baru"| PopOut
```

Catatan teknis iframe keep-alive:
- Aplikasi yang di-minimize **tidak** menggunakan `display: none` (sebagian browser menjeda pemutaran media pada elemen `display: none`). Container disisihkan secara visual memakai `fixed -left-[9999px] top-0 invisible pointer-events-none`, dengan `aria-hidden="true"` dan `tabIndex={-1}` pada iframe agar fokus keyboard `Tab` tidak bocor ke frame tersembunyi.
- Batas sesi aktif default adalah `3` aplikasi di mode normal dan `2` aplikasi di Mode Ringan (~2 GB RAM).

## 4. Struktur Direktori Runtime

| Jalur | Fungsi | Kebijakan saat Uninstall |
|---|---|---|
| `/usr/local/bin/bumiayu-hall` | Binary utama Bumiayu Hall | Tidak dihapus oleh uninstall app |
| `/etc/bumiayu-hall/` | `config.yaml`, `secrets.json`, `icon_cache/` | Dipertahankan saat self-update |
| `/opt/bumiayu-apps/<slug>/` | Binary app, cadangan `.bak`, dan `metadata.json` | Dihapus saat uninstall app |
| `/etc/bumiayu-apps/<slug>.env` | Variabel lingkungan app (`PORT`, `DATA_DIR`, dll.) | Dipertahankan kecuali purge ganda |
| `/etc/systemd/system/bumiayu-<slug>.service` | Unit `systemd` terkelola Hall | Dihentikan dan dihapus saat uninstall |
| `/var/lib/<slug>/` | Database SQLite, state aplikasi, log | **Aman secara default**; hanya dihapus jika admin mengetik ulang `<slug>` pada konfirmasi ganda |
| `/mnt/hdd1/<slug>/` | Media (musik Senandung) dan cadangan (Bugar) | **Selalu dipertahankan** untuk mencegah kehilangan data |

## 5. Deteksi Instalasi Lama (Legacy Migration)

Pada Linux ber-`systemd`, modul `src/manager.rs` memeriksa keberadaan unit lama seperti `senandung.service`, `bugar.service`, dan `dompetmungil.service` selain `bumiayu-<slug>.service`. Jika ditemukan:
- Aplikasi tampil di tab **Katalog** dengan penanda `Legacy Terdeteksi`.
- Status aktif dan port diambil dari file unit atau `systemctl show` tanpa menimpa data di `/var/lib/<slug>` maupun `/mnt/hdd1/<slug>`.
- Saat admin memilih **Perbarui**, unit lama dinonaktifkan dengan aman dan aplikasi dipindahkan ke jalur standar `/opt/bumiayu-apps/<slug>/` sambil mempertahankan direktori data asli.

## 6. Kontrak REST API dan SSE v2

Endpoint publik (baca saja / peluncuran):
- `GET /api/health`
- `GET /api/system-info`, `GET /api/system-stats`, `GET /api/v1/system/stats`
- `GET /api/v1/mobile/dashboard`, `GET /api/v1/mobile/performance`
- `GET /api/v1/events` (SSE: event `status` tiap 3 detik dan event `job` real-time saat install/update/uninstall/self-update)
- `GET /api/v2/catalog` (mengembalikan katalog embedded + hasil sync cache + custom apps + environment + status terpasang + status update Hall)
- `POST /api/v2/catalog/sync` (menyegarkan `catalog.json` online dan metadata rilis GitHub terbaru tanpa memblokir kegagalan offline)
- `GET /api/apps/:slug/icon`

Endpoint mutasi yang **wajib** menyertakan header `X-Admin-Token` valid (Argon2 session token):
- `POST /api/v2/catalog/custom` dan `DELETE /api/v2/catalog/custom/:slug`
- `POST /api/v2/apps/:slug/install`
- `POST /api/v2/apps/:slug/update`
- `POST /api/v2/apps/:slug/uninstall` (body: `{ "purge_data": false, "confirm_slug": null }`; bila `purge_data: true` maka `confirm_slug` wajib sama persis dengan `slug`)
- `POST /api/v2/apps/:slug/control` (body: `{ "action": "start" | "stop" | "restart" }`)
- `POST /api/v2/deps/install` (allowlist ketat: `"yt-dlp"` atau `"ffmpeg"`)
- `POST /api/v2/proxy/apply` (menulis `Caddyfile` / `nginx.conf` dengan header `frame-ancestors`, validasi konfigurasi, reload, dan rollback `.bak` bila gagal)
- `POST /api/v2/system/self-update`
- `GET/PUT /api/config/yaml`
- `POST /api/service/toggle` (delegasi `systemd` mandiri lebih dulu, fallback legacy Mastermind bila tidak ada unit lokal)

## 7. Keamanan dan Mode Aman Non-Systemd

- **Autentikasi Admin:** Semua endpoint mutasi sistem memeriksa `X-Admin-Token`. Password disimpan menggunakan Argon2 di `secrets.json`.
- **Validasi Slug & Allowlist Dependensi:** Input `slug` dibatasi hanya `[a-z0-9-]` (1 sampai 48 karakter) guna mencegah path traversal dan command injection. Pemasangan dependensi dibatasi allowlist `yt-dlp` dan `ffmpeg`.
- **Verifikasi SHA-256 Opsional:** Jika rilis menyediakan `checksums.txt` dan hash untuk nama file yang diunduh ditemukan, ketidakcocokan hash membatalkan instalasi dan menghapus file `.tmp`. Bila `checksums.txt` tidak tersedia, sistem menampilkan peringatan pada log SSE dan tetap melanjutkan sesuai kebijakan v2.
- **Header Embed Iframe:** Generator Caddy dan Nginx pada backend (`src/proxy_apply.rs`) dan frontend (`proxyConfigGen.ts`) menghapus `X-Frame-Options` pada block aplikasi serta menambahkan `Content-Security-Policy: frame-ancestors 'self' <scheme>://hall.<domain>`.
- **Mode Aman Non-Systemd:** Pada Windows atau Linux tanpa `systemd` / tanpa hak akses `root`, server otomatis berjalan pada mode `safe_readonly`. Launcher, Mode Kantor Keep-Alive, tampilan Katalog, preview konfigurasi Proxy, dan telemetri tetap berfungsi penuh tanpa mengeksekusi perintah `systemctl` atau `apt-get`.
