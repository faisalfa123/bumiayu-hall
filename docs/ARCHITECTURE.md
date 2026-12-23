# Arsitektur Bumiayu Hall v2 (`docs/ARCHITECTURE.md`)

Bumiayu Hall v2 berperan sebagai **Control Plane ringan** sekaligus **Wadah Kantor Keep-Alive** untuk ekosistem aplikasi self-hosted pada perangkat ARM64/AMD64 (Odroid C2, STB HG680P, server Linux rumah, atau lingkungan uji Windows/non-systemd).

Binary utama tetap kecil karena tidak membundel binary aplikasi lain di dalamnya. Setiap aplikasi (**Senandung**, **Bugar**, **DompetMungil**, maupun aplikasi custom) dikelola melalui katalog manifest, dipasang sebagai unit `systemd` terpisah, dirutekan ulang lewat reverse proxy subdomain atau direct port, dan dapat dibuka di dalam wadah *iframe* persisten tanpa mematikan audio maupun koneksi WebSocket saat pengguna berpindah aplikasi.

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
