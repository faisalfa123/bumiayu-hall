# Bumiayu Hall

**Bumiayu Hall v2** adalah control plane ringan, manajer aplikasi mandiri, dan wadah **Kantor Keep-Alive** berbasis **Rust (Axum)** dan **React + TypeScript + Tailwind CSS**. Dirancang untuk perangkat ARM64 berdaya rendah seperti **Odroid C2** atau **STB HG680P (DietPi)**, serta tetap dapat berjalan aman di Linux non-systemd maupun Windows.

Bumiayu Hall tidak membundel binary aplikasi lain ke dalam dirinya. **11 aplikasi resmi** (**Senandung**, **Bugar**, **DompetMungil**, **FileBrowser**, **Memos**, **Homebox**, **Syncthing**, **Beszel Hub**, **Gotify**, **Fusion RSS**, dan **9router-go**) maupun aplikasi custom dipasang dari katalog manifest GitHub Releases ke `/opt/bumiayu-apps/<slug>`, dikelola sebagai service `systemd` terpisah, dirutekan ulang lewat reverse proxy subdomain atau direct port, dan dapat dijalankan berdampingan di wadah iframe persisten agar tetap hidup saat di-minimize.

Untuk panduan lengkap setup, arti status koneksi, dan troubleshooting Asisten Chat AI (`9router-go` maupun alternatif gratis), baca [docs/AI_GUIDE.md](docs/AI_GUIDE.md). Untuk detail diagram sistem, flowchart instalasi/rollback, struktur direktori, dan kontrak API, baca [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Untuk standar visual, warna, dan aksesibilitas, baca [DESIGN.md](DESIGN.md).

## Pembaruan v2.2.06 (Perbaikan Hang Installer & Preservasi Pengaturan Update)

- **Tidak Lagi Hang di `whiptail` (`deploy/install.sh`)**:
  - Installer kini mendeteksi pola `curl ... | sudo bash` (yang memutus `/dev/tty` akibat `Defaults use_pty` di Debian 12 / DietPi) dan otomatis beralih ke mode non-interaktif tanpa membeku.
  - Seluruh dialog `whiptail` kini mengarahkan tampilan langsung ke `/dev/tty` (`3>&1 1>/dev/tty 2>&3 < /dev/tty`), mendukung flag `--no-whiptail` / `--text`, dan menangani tombol `Esc` dengan bersih.
- **Pengaturan AI & Binding Tetap Aman saat `--update` (`deploy/install.sh`)**:
  - Mode `--update` melewatkan wizard AI (gunakan `--reconfigure-ai` bila ingin mengatur ulang), membaca pengaturan aktif dari `/etc/bumiayu-hall/hall.db` (fallback `bumiayu-9router.service`), dan melewatkan `init-ai` agar pengaturan `tailscale`/`publish` atau engine custom tidak tertimpa ke `local`.
  - Menambahkan pembersihan pengaman untuk unit duplikat `bumiayu-9router-go.service` tanpa menyentuh `/var/lib/9router`.

## Pembaruan v2.2.05 (Konsolidasi `9router-go` & Wrapper CLI Aplikasi)

- **Tidak Ada Lagi Instalasi Ganda `9router-go` (`deploy/install.sh`, `catalog.json`, `src/manager.rs`)**:
  - `9router-go` dihapus dari daftar checklist `[4/4]` installer (kini 10 aplikasi katalog opsional) dan hanya dipasang satu kali pada tahap Asisten AI `[1b/4]` dengan unit kanonis `bumiayu-9router.service` (`DATA_DIR=/var/lib/9router`).
  - Unit duplikat lama `bumiayu-9router-go.service` otomatis dihentikan, dinonaktifkan, dan dihapus saat menjalankan installer maupun pembaruan katalog tanpa menghapus data `/var/lib/9router`.
- **Wrapper CLI `/usr/local/bin/<slug>` (`deploy/install.sh`, `src/manager.rs`)**:
  - Setiap aplikasi terkelola (termasuk `bugar` dan `dompetmungil`) otomatis mendapat wrapper di `/usr/local/bin/<slug>` yang memuat env dari `/etc/bumiayu-apps/<slug>.env` dan default path data (`BUGAR_DB_PATH`, `BUGAR_HDD_DIR`, `DATA_DIR`).
  - Binary lama non-wrapper di `/usr/local/bin/<slug>` otomatis dicadangkan ke `<slug>.pre-hall.bak`. Mode `--update --skip-apps` ikut menyegarkan seluruh wrapper untuk aplikasi di `/opt/bumiayu-apps/*`.
- **Petunjuk CLI & Syarat Versi (`AdminAiSettings.tsx`, `docs/AI_GUIDE.md`)**:
  - Perintah setup Master Bridge di Web UI dan panduan memakai `sudo`, dengan pengingat untuk memperbarui **Bugar (`v0.1.9+`)** dan **DompetMungil (`V04.04.003+`)** melalui tab **Katalog** terlebih dahulu.

## Pembaruan v2.2.04 (Master Bridge Token, Lazy 1-Step Login & Multi-Perangkat)

- **1 Master Bridge Token per Aplikasi (Pasangan `Bugar v0.1.9` & `DompetMungil V04.04.003`)**:
  - Admin cukup menempelkan 1 Token Master (`scope: read, write, admin`) per aplikasi yang dibuat lewat CLI terminal server (`bugar --bridge-master-create` dan `dompetmungil -bridge-master-create`). Token disimpan terenkripsi `ChaCha20Poly1305` di `bridge_master_config`.
  - Kartu manual multi-profil `v2.2.03` disembunyikan di Web Admin (tabel lama `bridge_profiles` tetap aman tanpa dihapus) dan digantikan oleh kartu **Koneksi Bridge Master (1 Token per Aplikasi)** serta daftar **Perangkat Tertaut** dengan tombol **Cabut** 1 langkah.
- **Lazy 1-Step Device Login & Kontrol Multi-Perangkat (`ChatOverlay.tsx`, `src/v2_api.rs`, `src/db.rs`)**:
  - Pengguna yang belum login melihat peringatan jelas di layar Chat maupun di dalam Kartu Verifikasi bahwa catatan **belum tersimpan ke database**.
  - Saat pertama kali menyimpan catatan (atau mengetik `"ya simpan"`), **Lazy 1-Step Login Modal** terbuka otomatis dengan dropdown akun terdaftar live, input username manual, password, dan pintasan **Buka Bugar / DompetMungil (Daftar Akun)**. Begitu login berhasil, perangkat dikunci (`bhd_...`, disimpan sebagai hash SHA-256 selama 30 hari) dan draft tertunda langsung tersimpan otomatis.
  - Mendukung banyak perangkat per akun (badge `Aktif di N perangkat`), modal **Akun & Perangkat Saya** untuk Ganti Akun, Putus Koneksi, pemilihan dompet default DompetMungil, dan pencabutan mandiri perangkat lain (dilindungi cek kepemilikan `HTTP 403`).
- **Panduan CLI Lengkap**: lihat Bagian 7 di [docs/AI_GUIDE.md](docs/AI_GUIDE.md) untuk perintah setup **Admin Aplikasi**, batas `max_app_admins`, dan pembuatan Master Bridge Token.

## Pembaruan v2.2.03 (Integrasi Bridge API v1, Multi-Profil Anti Salah Akun & Anti-Halusinasi)

- **Integrasi Penuh Bridge API v1 (`src/bridge.rs`, `src/db.rs`, `src/v2_api.rs`)**:
  - Mendukung token `bhb_...` resmi dari **Bugar (`v0.1.7+`)** (`POST /api/bridge/v1/logs`, `GET /summary`, `GET /health`) dan **DompetMungil (`V04.04.001+`)** (`POST /api/bridge/v1/transactions`, `GET /accounts`, `GET /categories`, `GET /summary`, `GET /health`) dengan header `Idempotency-Key` dan penyimpanan terenkripsi `ChaCha20Poly1305` di tabel terpisah `bridge_profiles`. Mode login/PIN sekali pakai tetap tersedia sebagai cadangan bila token profil belum diatur.
  - **Multi-Profil Anti Salah Akun**: mendukung banyak profil keluarga dengan isolasi draft (`profile_id` + `account_label`), penolakan `HTTP 409 PROFILE_MISMATCH` bila konfirmasi lintas profil, kunci PIN Argon2 opsional (`bridge_profile_sessions`), dompet default DompetMungil, dan penyensoran nama profil lewat **Zero-ID**.
  - **Konfirmasi Hybrid Seamless & Anti-Halusinasi**: jika belum ada draft `PENDING`, chat selalu menampilkan **Kartu Verifikasi** terlebih dahulu (termasuk ekstraksi terstruktur `<bh_drafts>` untuk `food`, `workout`, `cardio`, `body_metric`, `habit` dengan default air putih `250 ml`, dan transaksi DompetMungil). Setelah Kartu Verifikasi muncul, pengguna dapat menekan **Konfirmasi & Simpan** (1 klik) atau membalas persetujuan di chat (mis. `"okey masukkan ya ke bugar yah"`). Guardrail anti-halusinasi memblokir klaim tersimpan palsu bila backend belum menerima respons HTTP `2xx`.
  - **Konteks Baca Zero-ID**: pertanyaan terkait kalori/olahraga hari ini atau saldo/pengeluaran bulan ini mengambil ringkasan baca saja dari `/api/bridge/v1/summary` tanpa membocorkan PII.
- **Perbaikan `9router-go` & UX Chat (`catalog.json`, `deploy/install.sh`, `src/ai_engine.rs`, `AdminAiSettings.tsx`, `ChatOverlay.tsx`, `OfficeWorkspace.tsx`)**:
  - Menyeragamkan `DATA_DIR=/var/lib/9router` pada `catalog.json` dan `deploy/install.sh`, menampilkan detail pesan error HTTP 401/403 asli dari gateway, mendeteksi karakter sensor `•` pada API key/token Bridge, serta menambahkan tombol mata (tampil/sembunyi) pada input rahasia Admin.
  - Menambahkan **Pemilih Profil Aktif**, modal buka PIN, renderer Markdown aman (tanpa `dangerouslySetInnerHTML`), form edit lengkap Kartu Verifikasi (makanan/kalori/makro, latihan, kardio, berat, air/tidur, serta dropdown dompet/kategori DompetMungil), badge `Estimasi AI (bisa diedit)`, serta tombol **Lihat di Bugar** / **Lihat di DompetMungil** yang memuat ulang iframe **Mode Kantor Keep-Alive**.
  - Panduan lengkap integrasi Bridge v1 tersedia di [docs/AI_GUIDE.md](docs/AI_GUIDE.md).

## Pembaruan v2.2.02 (Bugfix Koneksi 9router, Diagnostik AI & Panduan Chat)

- **Perbaikan Koneksi `9router-go` & Auto-Resolve Model (`src/ai_engine.rs`, `src/db.rs`)**:
  - URL gateway tanpa akhiran `/v1` otomatis dinormalisasi ke `/v1`.
  - Model default `free/auto` pada `9router_go` kini otomatis mengambil combo/model nyata pertama dari `GET /v1/models` agar tidak lagi memicu HTTP `400`/`404`.
  - Request `/chat/completions` menyertakan `"stream": false`, menyimpan ringkasan error HTTP aman pada `last_error`, dan mereset cooldown otomatis saat pengaturan disimpan atau model diperbarui.
- **Diagnostik Status Jujur & Endpoint Reset Cooldown (`src/v2_api.rs`, `src/main.rs`)**:
  - `GET /api/v2/chat/status` kini memeriksa keterjangkauan gateway dan daftar `/v1/models` secara white-label (menampilkan `Belum Terhubung` saat gateway mati, API key ditolak, atau belum ada provider di `9router-go`).
  - `POST /api/v2/admin/ai/test-connection` menerima `api_key` sementara dari form dan mengembalikan daftar model siap pakai.
  - Ditambahkan endpoint `POST /api/v2/admin/ai/models/reset-cooldown` (wajib `X-Admin-Token`).
- **UI Diagnostik 4 Lampu & Panduan Lengkap (`AdminAiSettings.tsx`, `ChatOverlay.tsx`, `docs/AI_GUIDE.md`)**:
  - Checklist Diagnostik 4 Lampu di sub-tab **Bridge & AI** (`1. Gateway & Service`, `2. API Key Gateway`, `3. Model di Gateway`, `4. Status Chat AI`), chip model terdeteksi yang bisa diketuk langsung, tampilan `Error terakhir:`, tombol **Reset Cooldown**, dan **Edit Model ID** inline.
  - Banner netral white-label di layar **Chat** saat status `Belum Terhubung`.
  - Panduan lengkap setup dan troubleshooting tersedia di [docs/AI_GUIDE.md](docs/AI_GUIDE.md).

## Panduan Singkat Menghubungkan & Menggunakan Chat AI

1. Pastikan `bumiayu-9router.service` aktif (`sudo systemctl status bumiayu-9router.service`). Untuk akses dari HP, aktifkan mode **Tailscale / LAN** di **Pengaturan > Akses Administrator > Bridge & AI** lalu klik **Terapkan Binding & Restart Router**.
2. Buka dashboard `9router-go` (sandi awal `123456`, segera ganti), lalu **wajib hubungkan minimal 1 provider gratis** (Groq, Gemini free, OpenRouter `:free`, atau iFlow). API key `9router-go` saja belum cukup bila belum ada provider terhubung.
3. Buat API key di menu **API Keys** dashboard `9router-go`.
4. Di Bumiayu Hall, buka **Pengaturan > Akses Administrator > Buka Kunci** (default `admin123`) > **Bridge & AI**, pastikan URL mengarah ke `http://127.0.0.1:20130/v1`, tempel API key gateway, lalu klik **Simpan Pengaturan AI**.
5. Klik **Uji Koneksi Endpoint** sampai ke-4 lampu diagnostik hijau dan muncul minimal 1 model. Biarkan `free/auto` atau ketuk salah satu chip model terdeteksi, lalu coba chat dari kolom pencarian **Home**.

Untuk arti setiap status (`Siap`, `Belum Terhubung`, `Batas Kuota`, `Belum Aktif`, `Nonaktif`), perintah `curl` diagnostik SSH, serta alternatif tanpa `9router-go` (Groq / OpenRouter `:free` / Ollama), baca [docs/AI_GUIDE.md](docs/AI_GUIDE.md).

## Pembaruan v2.2.01 (Bugfix & Penyempurnaan)

- **Opsi AI, Pilihan Engine & Akses Non-Lokal (`deploy/install.sh`, `bumiayu-hall init-ai`)**:
  - Installer TUI kini menanyakan apakah Asisten Chat AI ingin diaktifkan. Bila dimatikan, kolom pencarian **Home** kembali berfungsi sebagai filter aplikasi lokal biasa.
  - Pilihan engine mencakup `9router-go` (port `20130`), `9routerx` (port `20128`), atau `manual_openai` (Ollama, Groq, OpenRouter, Gemini).
  - Pilihan mode akses jaringan untuk router AI dan aplikasi: `local` (`127.0.0.1`), `tailscale` (`0.0.0.0` / LAN / VPN), dan `publish` (subdomain `9router.<domain>` via Reverse Proxy).
  - Flag CLI baru: `--no-ai`, `--ai-engine=<pilihan>`, `--bind-mode=<local|tailscale|publish>`, dan `--publish-domain=<domain>`.
  - Panel **Panduan Setup Cepat**, tombol **Uji Koneksi Endpoint**, dan **Terapkan Binding & Restart Router** tersedia di **Pengaturan > Akses Administrator > Bridge & AI**.
- **Ekspansi Katalog Resmi menjadi 11 Aplikasi**:
  - Ditambahkan: **FileBrowser** (`:8082`), **Memos** (`:5230`), **Homebox** (`:7745`), **Syncthing** (`:8384`), **Beszel Hub** (`:8090`), **Gotify** (`:8086`), **Fusion RSS** (`:8085`), dan **9router-go** (`:20130`), mendukung ekstraksi arsip `.tar.gz`/`.zip`, pencocokan wildcard, dan substitusi `{BIND_HOST}`.
- **Animasi Halus Gaya iOS (`MOTION 2`) & Perbaikan Bug**:
  - Transisi pegas `cubic-bezier(0.32, 0.72, 0, 1)` pada buka/tutup `ChatOverlay`, perpindahan tab/sub-tab, masuk `OfficeWorkspace`, `ActiveAppsDock`, dialog, dan sentuhan `.ios-tap` (otomatis nonaktif pada `prefers-reduced-motion` dan `lite-mode`).
  - Fallback monogram SVG HTTP `200` pada `GET /api/apps/:slug/icon` untuk menghilangkan error `404` pada aplikasi belum terpasang.
  - Seluruh kontrol di `SettingsTab` memenuhi ukuran target sentuh minimal `44px`.

## Fitur Utama v2.2.00

1. **Search-to-Chat AI White-Label & Peluncur Instan 0-Token**
   - Mengetuk kolom pencarian di **Home** membuka layar **Asisten Bumiayu Hall** dengan animasi halus slide-up. Pengguna biasa hanya melihat status netral (`Siap`) tanpa nama provider, model, atau router.
   - Mengetik nama aplikasi terdaftar (`senandung`, `bugar`, `dompetmungil`) langsung menampilkan kartu aplikasi lokal (0 token AI), menyalakan layanan otomatis bila sedang mati, dan membukanya di `Kantor Keep-Alive`.
   - Riwayat percakapan hanya disimpan sementara di `sessionStorage` browser (Zero-ID).
2. **Bridge Lintas Aplikasi (Human-in-the-Loop)**
   - Pesan aktivitas olahraga/kesehatan maupun pengeluaran otomatis diekstrak menjadi **Kartu Verifikasi** terpisah (`Bugar` dan `DompetMungil`) dengan tombol **Konfirmasi & Simpan** / **Batal**.
   - Mendukung token Bridge API v1 terenkripsi per profil (v2.2.03) maupun fallback kredensial sekali pakai bila token belum diatur.
3. **Engine AI `9router-go` Hybrid & Guardrail Nol Biaya (Rp0)**
   - Menghubungkan ke `9router-go` lokal (`http://127.0.0.1:20130/v1`, dikelola via `bumiayu-9router.service`) atau `9routerx` (`20128`) dengan opsi fallback ke provider gratis OpenAI-compatible.
   - **Hard Free-Only Lock** menolak model berbayar di konfigurasi, SQLite, dan sebelum request dikirim; otomatis beralih ke model gratis berikutnya saat mencapai ambang aman (`90%`), `429`, atau error billing.
4. **Privasi Zero-ID & Konsultasi Kesehatan Terjaga**
   - Sensor otomatis nama, telepon, email, NIK, dan alamat sebelum keluar ke layanan AI.
   - SQLite FTS5 lokal + pencarian web ketat khusus 6 domain medis whitelist (`kemkes.go.id`, `who.int`, `cdc.gov`, `nhs.uk`, `mayoclinic.org`, `medlineplus.gov`) + detektor red-flag darurat (119 / IGD) + disclaimer edukasi medis.
5. **Konfigurasi Ganda Sinkron (Web Admin & Terminal TUI)**
   - Sub-menu Admin di tab **Pengaturan**: `Bridge & AI`, `Privasi & RAG`, `Akses Server` (Privat Tailscale vs Publish Domain), dan `Update & Dependensi` bergaya `apt`.
   - Terminal TUI interaktif via perintah SSH `bumiayu-hall-tui` (atau `bumiayu-hall tui --db /etc/bumiayu-hall/hall.db`), sinkron penuh dengan `hall.db` (shortcut `c` toggle Chat AI, `b` siklus bind mode).
6. **Smart Installer `apt`-style & Batas Biner 50 MB**
   - `deploy/install.sh` memindai dependensi (`sqlite3`, `curl`, `git`, `9router-go`/`9routerx`, `tailscale`, `cloudflared`), menampilkan fungsi dan estimasi ukuran unduhan, lalu meminta konfirmasi `[Y/n]`. Mendukung `--dry-run`, `--check-deps`, `--update`, `--skip-9router`, `--skip-apps`, `--no-ai`, `--ai-engine=`, `--bind-mode=`, dan `--publish-domain=`.
   - Batas ukuran biner utama dinaikkan dari 12 MB menjadi **50 MB**.

## Fitur Inti v2.0.00 - v2.1.00

1. **Katalog Hybrid & Standalone App Manager (Tab Katalog)**
   - Katalog bawaan tertanam (`catalog.json`) berisi **11 aplikasi resmi** (termasuk **Senandung** port `8989`, **Bugar** port `8080` khusus ARM64, dan **DompetMungil** port `1100`), ditambah sinkronisasi online dan form tambah aplikasi custom.
   - Mengelola instalasi, pembaruan, kontrol `start`/`stop`/`restart`, serta pencopotan langsung via `systemd`. Integrasi Mastermind v2 tetap tersedia sebagai opsi legacy di Pengaturan.
   - Mendeteksi instalasi lama (`senandung.service`, `bugar.service`, `dompetmungil.service`) tanpa menimpa data di `/var/lib/<slug>` maupun `/mnt/hdd1/<slug>`.
   - Menampilkan progres instalasi/update secara real-time via SSE (`event: job`), pemeriksaan dependensi opsional (`yt-dlp`, `ffmpeg`), serta fitur Cek & Self-Update Bumiayu Hall.
2. **Keamanan Update & Uninstall**
   - Verifikasi SHA-256 opsional jika `checksums.txt` tersedia (membatalkan jika hash tidak cocok; memberi peringatan jika checksum tidak tersedia).
   - Cadangan binary lama (`.bak`), health-check HTTP/TCP hingga 15 detik, dan rollback otomatis jika versi baru gagal menyala.
   - Uninstall secara default hanya menghapus service, binary, dan tile launcher; data `/var/lib/<slug>` dan `/mnt/hdd1/<slug>` tetap aman kecuali admin mengetik ulang slug pada konfirmasi ganda.
   - Semua endpoint mutasi sistem dikunci menggunakan `X-Admin-Token` (Argon2).
3. **Mode Kantor Keep-Alive, Full-Screen & Mini-Dock**
   - Membuka aplikasi di dalam wadah iframe persisten sehingga audio, WebSocket, dan state aplikasi (seperti Senandung Room Play) tetap berjalan saat pengguna kembali ke Hall atau membuka aplikasi lain.
   - Mendukung penuh `safe-area-inset` iPhone (atas, bawah, samping) serta tombol **Sembunyikan Bar (Layar Penuh)** dengan pil `Hall` mengambang di pojok kanan-atas di bawah area aman iOS.
   - Mini-Status Server terintegrasi di bar Mode Kantor untuk melihat CPU, suhu, dan RAM tanpa keluar dari aplikasi aktif.
   - Mini-Dock di atas navigasi bawah memudahkan pindah 1 ketukan dan penutupan aplikasi aktif untuk menghemat RAM browser (batas maksimal 3 aplikasi di mode normal, 2 di Mode Ringan).
   - Menyertakan deteksi mixed content HTTPS ke HTTP dan tombol cepat **Tab Baru** di setiap kartu maupun bar ruang kerja.
4. **Reroute Subdomain Reverse Proxy & Direct Port**
   - Auto-port pintar (memakai port default aplikasi atau menggeser `+1` jika bentrok) dan pendaftaran Tile otomatis di `config.yaml`.
   - Generator dan tombol **Terapkan & Reload Proxy** (`Caddyfile` / `nginx.conf`) yang otomatis menyertakan header `Content-Security-Policy: frame-ancestors 'self' <scheme>://hall.<domain>` agar embed Mode Kantor berjalan mulus.
5. **Telemetri Server Nyata, Alert & Topologi Rute (Tab Performa)**
   - Memantau CPU, suhu termal, RAM, partisi penyimpanan, uptime, load average, proses teratas, grafik histori `15m / 1j / 24j`, serta ringkasan **Alur Rute & Topologi Jaringan** tiap aplikasi.
   - Banner peringatan ringan (dapat ditutup) dan badge angka di header saat suhu CPU `>= 75°C`, disk utama `> 90%`, atau ada aplikasi tidak aktif.
6. **Mode Aman Non-Systemd & Pintasan Quick Actions PWA**
   - Saat dijalankan di Windows atau Linux tanpa `systemd`/non-root, Bumiayu Hall otomatis masuk mode `safe_readonly` (Launcher, Mode Kantor, Katalog baca saja, dan preview Proxy tetap berfungsi tanpa error).
   - Mendukung shortcut layar utama (`manifest.webmanifest`) untuk langsung membuka **Senandung**, **Bugar**, **DompetMungil**, atau **Katalog** (`/?open=<slug>` dan `/?tab=catalog`).

## Skema Versi `A.B.CC`

Sumber versi utama tercatat pada [VERSION](VERSION) dan disinkronkan dalam format SemVer di [Cargo.toml](Cargo.toml):
- **`A` (Major / Stable):** Rilis stabil besar atau perubahan arsitektur (contoh: `1.0.00` arsip di branch `v1-old` / `v1-stable`, serta `2.1.00` arsip pra-AI di branch `v2-old`).
- **`B` (Beta / Feature):** Penambahan fitur dalam siklus rilis berjalan (contoh: `2.2.00`).
- **`CC` (Canary / Bugfix):** Perbaikan bug cepat atau penyesuaian minor (contoh: `2.2.06` versi terbaru saat ini).

## Aturan Kontribusi & Dokumentasi Proyek

Repositori ini memberlakukan aturan wajib pada [AGENTS.md](AGENTS.md) dan [GEMINI.md](GEMINI.md):
- Setiap perubahan fitur, bugfix, atau konfigurasi wajib memperbarui [CHANGELOG.md](CHANGELOG.md).
- Setiap perubahan fitur utama, instalasi, API, atau arsitektur wajib memperbarui [README.md](README.md) dan [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- Perubahan antarmuka wajib mengikuti [DESIGN.md](DESIGN.md) serta standar aksesibilitas WCAG AA dan `antislop`.

## Struktur Branch

| Branch | Versi | Keterangan |
| --- | --- | --- |
| `main` (default) | `v2.2.06` (terbaru) | Perbaikan hang `whiptail` pada `curl \| sudo bash`, preservasi pengaturan AI saat `--update`, konsolidasi unit kanonis `bumiayu-9router.service`, wrapper CLI `/usr/local/bin/<slug>`, Master Bridge Token 1 per aplikasi, Lazy 1-Step Device Login, serta dokumentasi [docs/AI_GUIDE.md](docs/AI_GUIDE.md). |
| `v2-old` | `v2.1.00` | Arsip v2 sebelum integrasi Asisten Chat AI (Mode Kantor Keep-Alive, Katalog 3 aplikasi, safe-area iPhone, PWA Quick Actions). |
| `v1-old` / `v1-stable` | `v1.0.00` | Arsip v1 stabil (launcher awal sebelum standalone app manager dan Mode Kantor Keep-Alive). |

## Cara Menjalankan

### 1. Instalasi Otomatis di Linux / Odroid C2 / STB HG680P (`systemd`)
Script installer menjalankan pemindaian dependensi bergaya `apt` dengan konfirmasi transparan, wizard Asisten Chat AI (pilihan aktif atau nonaktif, engine `9router-go`, `9routerx`, `ollama`, atau `manual_openai`, serta mode akses `local`, `tailscale`, atau `publish`), pemasangan wrapper `bumiayu-hall-tui`, dan menu pilihan **10 aplikasi katalog opsional** (`9router-go` dikelola satu kali pada tahap Asisten AI).

Untuk wizard interaktif (`whiptail` atau menu teks), jalankan **tanpa `sudo` sebelum `bash`** agar input keyboard SSH tidak terputus oleh `Defaults use_pty`. Bila tetap memakai `| sudo bash`, mulai `v2.2.06` installer otomatis beralih ke mode non-interaktif agar tidak hang:
```bash
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash
```

Untuk memperbarui instalasi yang sudah ada (melewatkan wizard AI dan mempertahankan pengaturan `hall.db` / Tailscale):
```bash
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --update
```

Contoh penggunaan flag CLI:
```bash
# Perbarui Bumiayu Hall saja tanpa membuka menu katalog aplikasi
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --update --skip-apps

# Atur ulang wizard Asisten AI saat update dengan menu teks tanpa whiptail
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --update --reconfigure-ai --no-whiptail

# Hanya pasang/perbarui Bumiayu Hall tanpa Asisten Chat AI dan tanpa menu aplikasi katalog
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --no-ai --skip-apps

# Aktifkan engine 9routerx dengan akses Tailscale/LAN tanpa menu aplikasi katalog
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --ai-engine=9routerx --bind-mode=tailscale --skip-apps

# Simulasi tanpa mengubah sistem (dry-run)
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --dry-run
```

Untuk memasang versi arsip lama:
```bash
# Arsip v2.1.00 (tanpa Asisten Chat AI)
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/v2-old/deploy/install.sh | bash

# Arsip v1.0.00 stabil (alias branch v1-stable tetap tersedia)
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/v1-old/deploy/install.sh | bash
```

### 2. Menjalankan Binary Rilis
Unduh binary sesuai arsitektur dari halaman [GitHub Releases](https://github.com/faisalfa123/bumiayu-hall/releases):
- `bumiayu-hall-linux-arm64` (Odroid C2 / STB HG680P ARM64)
- `bumiayu-hall-linux-amd64` (Linux x64)
- `bumiayu-hall-windows-amd64.exe` (Windows x64)

```bash
chmod +x bumiayu-hall-linux-arm64
./bumiayu-hall-linux-arm64
```
Server membuat `config.yaml` dan `secrets.json` otomatis di direktori kerja dan berjalan di `http://0.0.0.0:1001` (atau port kosong berikutnya).

### 3. Build dari Source
Pastikan **Rust** dan **Node.js** sudah terpasang:
```bash
# 1. Build Frontend
cd frontend
npm ci
npm run build
cd ..

# 2. Jalankan Pengujian Backend
cargo test

# 3. Build Single Binary (frontend otomatis ter-embed)
cargo build --release
./target/release/bumiayu-hall
```

## Penggunaan Cepat
- **Launcher & Mode Kantor:** Ketuk kartu aplikasi di tab **Home** untuk membuka di Mode Kantor (bisa di-minimize ke Mini-Dock). Gunakan tombol ikon kanan bawah pada kartu untuk membuka langsung di Tab Baru.
- **Pasang & Update Aplikasi:** Buka tab **Katalog**, buka kunci **Admin** (sandi default awal: `admin123` di **Pengaturan > Akses Administrator**), lalu pilih aplikasi yang ingin dipasang atau diperbarui.
- **Pengaturan AI, Bridge, Privasi, Akses Server & Dependensi (Web UI Admin):** Buka tab **Pengaturan**, gulir ke **Akses Administrator**, klik **Buka Kunci** (sandi default awal: `admin123`), lalu kelola panel **Kontrol Asisten, Bridge & Dependensi** (`Bridge & AI`, `Privasi & RAG`, `Akses Server`, `Update & Dependensi`, termasuk **Panduan Setup Cepat**, **Uji Koneksi Endpoint**, dan **Terapkan Binding & Restart Router**).
- **Terminal TUI (SSH):** Jalankan `bumiayu-hall-tui` (atau `bumiayu-hall tui --db /etc/bumiayu-hall/hall.db`) untuk konfigurasi sinkron dengan Web UI (`c` toggle Chat AI, `b` ubah mode binding).
- **Reverse Proxy & Mode Kantor:** Buka **Pengaturan > Reverse Proxy & Subdomain**, aktifkan domain (atau preset `sslip.io`), simpan, lalu gunakan **Terapkan & Reload Proxy** atau salin `Caddyfile`/`nginx.conf` yang sudah menyertakan header `frame-ancestors`.

## Aliran Kerja Aplikasi

1. **Instalasi Awal & Deteksi Layanan Lama:** Jalankan `deploy/install.sh` untuk memasang binary `bumiayu-hall` dan menyalakan `bumiayu-hall.service`. Saat aktif, Bumiayu Hall otomatis mendeteksi unit `systemd` yang sudah ada (seperti `senandung.service`, `bugar.service`, atau `dompetmungil.service`) tanpa menimpa data pengguna.
2. **Katalog & Instalasi Mandiri:** Saat admin memilih **Pasang** atau **Perbarui** di tab **Katalog** (atau menu checklist `install.sh`), sistem memeriksa kecocokan arsitektur (`linux-arm64` / `linux-amd64`), memilih port kosong (port default atau geser `+1` jika bentrok), mengunduh binary dari GitHub Releases, memverifikasi SHA-256 bila `checksums.txt` tersedia, mencadangkan binary lama ke `.bak`, membuat unit `bumiayu-<slug>.service`, dan menjalankan health-check 15 detik. Jika health-check gagal, sistem otomatis melakukan rollback ke `.bak`.
3. **Registrasi & Reroute Otomatis:** Setelah layanan sehat, Bumiayu Hall mendaftarkan Tile ke `config.yaml`, mengambil ikon aplikasi, dan menyegarkan `Caddyfile`/`nginx.conf` (dengan header `Content-Security-Policy: frame-ancestors`) bila mode Reverse Proxy aktif.
4. **Penggunaan Harian (Mode Kantor Keep-Alive):** Pengguna membuka aplikasi di dalam wadah `iframe` persisten. Saat menekan **Minimize** atau `Escape`, `iframe` dipindahkan ke container offscreen tanpa di-unmount sehingga audio, WebSocket, dan state tetap berjalan, lalu chip aplikasi muncul di **Mini-Dock** untuk pemulihan 1 ketukan atau penutupan.

## Flowchart Sistem dan Alur Kerja

```mermaid
flowchart TD
    User["Pengguna di Browser (HP / PC)"]
    Hall["Bumiayu Hall v2 (Port 1001)"]
    Catalog["Tab Katalog (Embedded + Sync catalog.json + Custom)"]
    Install["Install / Update (SHA-256 opsional + Backup .bak)"]
    Health{"Health-check 15 detik lulus?"}
    Rollback["Auto-Rollback ke binary .bak"]
    Register["Daftarkan Tile ke config.yaml + Auto-Port"]
    Proxy["Reverse Proxy (Caddy/Nginx + frame-ancestors) atau Direct Port"]
    Apps["Service Aplikasi: 11 Aplikasi Katalog + 9router-go / 9routerx"]
    Office["Mode Kantor Keep-Alive (Iframe Pool maks 3 Normal / 2 Lite)"]
    Dock["Mini-Dock (Minimize tetap hidup di background)"]

    User --> Hall
    Hall --> Catalog
    Catalog --> Install
    Install --> Health
    Health -->|"Gagal"| Rollback
    Health -->|"Lulus"| Register
    Register --> Proxy
    Proxy --> Apps
    User --> Office
    Office --> Proxy
    Office -->|"Minimize / Escape"| Dock
    Dock -->|"Restore 1 ketukan"| Office
```

Diagram lengkap (termasuk detail alur rollback dan deteksi mixed content) tersedia di [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Cara Uninstall

### 1. Uninstall Aplikasi Katalog (11 Aplikasi Resmi & Custom)

**Lewat Web UI (disarankan):**
1. Buka **Pengaturan > Akses Administrator** dan buka kunci **Admin**.
2. Masuk ke tab **Katalog**, klik **Copot** pada aplikasi yang ingin dihapus.
3. Secara default, uninstall hanya menghentikan dan menghapus service `systemd`, binary di `/opt/bumiayu-apps/<slug>`, dan tile launcher. Data pengguna di `/var/lib/<slug>` dan `/mnt/hdd1/<slug>` **tetap aman**.
4. Jika ingin menghapus database lokal `/var/lib/<slug>` secara permanen, centang opsi penghapusan data lalu ketik ulang `<slug>` persis sebagai konfirmasi ganda. Folder `/mnt/hdd1/<slug>` (musik/cadangan) tetap dipertahankan.

**Manual lewat terminal (contoh untuk `senandung`):**
```bash
SLUG="senandung"
sudo systemctl stop "bumiayu-${SLUG}.service" "${SLUG}.service" 2>/dev/null || true
sudo systemctl disable "bumiayu-${SLUG}.service" "${SLUG}.service" 2>/dev/null || true
sudo rm -f "/etc/systemd/system/bumiayu-${SLUG}.service"
sudo systemctl daemon-reload
sudo rm -rf "/opt/bumiayu-apps/${SLUG}"
```
Data di `/var/lib/<slug>`, `/etc/bumiayu-apps/<slug>.env`, dan `/mnt/hdd1/<slug>` tidak tersentuh oleh perintah di atas.

### 2. Uninstall Bumiayu Hall

Perintah berikut menghentikan dan menghapus service serta binary **Bumiayu Hall**, wrapper Terminal TUI, sambil tetap menyimpan konfigurasi di `/etc/bumiayu-hall` dan seluruh aplikasi/data yang sudah terpasang:
```bash
sudo systemctl stop bumiayu-hall.service 2>/dev/null || true
sudo systemctl disable bumiayu-hall.service 2>/dev/null || true
sudo rm -f /etc/systemd/system/bumiayu-hall.service
sudo systemctl daemon-reload
sudo rm -f /usr/local/bin/bumiayu-hall /usr/local/bin/bumiayu-hall.bak /usr/local/bin/bumiayu-hall-tui
```

Opsional, jika Anda juga ingin menghentikan dan menghapus service router AI (`9router-go` atau `9routerx`):
```bash
sudo systemctl stop bumiayu-9router.service bumiayu-9routerx.service 2>/dev/null || true
sudo systemctl disable bumiayu-9router.service bumiayu-9routerx.service 2>/dev/null || true
sudo rm -f /etc/systemd/system/bumiayu-9router.service /etc/systemd/system/bumiayu-9routerx.service
sudo systemctl daemon-reload
```

Opsional, jika ingin ikut menghapus konfigurasi, sandi Admin (`secrets.json`), database dan kunci enkripsi AI (`hall.db`, `hall.key`), serta cache ikon Bumiayu Hall:
```bash
sudo rm -rf /etc/bumiayu-hall
```

Catatan: menghapus Bumiayu Hall tidak menghentikan atau menghapus aplikasi yang sudah terpasang di `/opt/bumiayu-apps/<slug>` maupun data di `/var/lib/<slug>` dan `/mnt/hdd1/<slug>`.

