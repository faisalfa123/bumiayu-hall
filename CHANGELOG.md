# Changelog

## [2.2.06] - 2027-01-02
### Fixed & Improved
- **Perbaikan Hang `whiptail` pada `curl | sudo bash` (`deploy/install.sh`)**:
  - Menambahkan deteksi TTY interaktif aman (`CAN_INTERACT` dan `PIPED_SUDO_TTY_DETACHED`). Saat skrip dijalankan lewat pipe ke `sudo bash` (Debian 12 / DietPi dengan `Defaults use_pty`), `sudo` memutus input keyboard `/dev/tty` sehingga `whiptail` membeku sambil mencetak escape sequence panah (`^[[C^[[B`). Kini installer otomatis beralih ke mode non-interaktif yang aman agar tidak pernah hang, sambil menampilkan tips menjalankan `curl -fsSL ... | bash` tanpa `sudo` sebelum `bash` bila ingin wizard interaktif.
  - Menambahkan helper `use_whiptail` (memeriksa `TERM` bukan `dumb` serta flag baru `--no-whiptail` / `--text`), mengubah seluruh redirect `whiptail` dari `3>&1 1>&2 2>&3 < /dev/tty` menjadi `3>&1 1>/dev/tty 2>&3 < /dev/tty`, dan menangani status batal (`Esc` / kode keluar selain `0`/`1`) pada dialog `--yesno` secara bersih (`exit 130`).
- **Preservasi Konfigurasi AI pada `--update` & Flag Baru (`deploy/install.sh`)**:
  - Pada mode `--update`, wizard Asisten AI kini dilewati secara default kecuali pengguna menambahkan flag baru `--reconfigure-ai`.
  - Sebelum memperbarui service, installer membaca pengaturan yang sudah ada dari `/etc/bumiayu-hall/hall.db` (`ai_settings`: `chat_ai_enabled`, `ai_engine_kind`, `ai_bind_mode`, `ai_bind_host`, `publish_domain`) dengan fallback `Environment=HOST=` dari `bumiayu-9router.service`, serta melewatkan `bumiayu-hall init-ai` agar mode Tailscale/LAN atau engine custom tidak tertimpa ke `local` (`127.0.0.1`).
  - Menambahkan pembersihan pengaman unit duplikat `bumiayu-9router-go.service` apabila berdampingan dengan `bumiayu-9router.service` (termasuk saat `--skip-9router` aktif) tanpa menghapus `/var/lib/9router`.
  - Memperbaiki `install_cli_wrapper` dan pemasangan `bumiayu-hall-tui` di `deploy/install.sh` agar menghapus symlink lama atau putus (`[ -L ]`) dan menulis wrapper secara atomik lewat berkas sementara (`mv -f`), mencegah error `tee: ...: No such file or directory` maupun tertimpanya target symlink.
- **Sinkronisasi Versi & `User-Agent` Dinamis (`VERSION`, `Cargo.toml`, `src/manager.rs`, `README.md`, `docs/ARCHITECTURE.md`)**:
  - Menaikkan versi ke `2.2.06` (`Cargo.toml` `2.2.6`), mengubah `User-Agent` di `src/manager.rs` agar otomatis mengikuti `env!("CARGO_PKG_VERSION")`, dan menyelaraskan dokumentasi instalasi serta versi terbaru di `README.md` dan `docs/ARCHITECTURE.md`.

## [2.2.05] - 2027-01-02
### Fixed & Improved
- **Hapus Duplikasi Instalasi `9router-go` (`deploy/install.sh`, `catalog.json`, `src/manager.rs`)**:
  - Menghapus `9router-go` dari checklist `[4/4]` aplikasi katalog pada `deploy/install.sh` (ARM64 whiptail, non-ARM64 whiptail, menu teks, dan `case` install) sehingga `9router-go` hanya dikelola satu kali melalui tahap Asisten AI `[1b/4]`. Menu `[4/4]` kini menampilkan 10 aplikasi katalog opsional.
  - Menetapkan `bumiayu-9router.service` sebagai unit kanonis `9router-go` lewat `canonical_unit_name` di `src/manager.rs` (digunakan pada deteksi status, install/update, kontrol service, dan uninstall) serta menambahkan `bumiayu-9router-go.service` ke `legacy_units` di `catalog.json`.
  - Otomatis menghentikan, menonaktifkan, dan menghapus unit duplikat `bumiayu-9router-go.service` saat installer maupun Web UI memperbarui `9router-go`, sambil tetap menjaga seluruh data `/var/lib/9router` dan menyinkronkan symlink `/usr/local/bin/9router-go`.
- **Wrapper CLI Otomatis `/usr/local/bin/<slug>` (`deploy/install.sh`, `src/manager.rs`)**:
  - Menambahkan `install_cli_wrapper` pada `deploy/install.sh` dan `render_cli_wrapper` / `install_cli_wrapper` pada `src/manager.rs` yang memasang wrapper `0755` bertanda `# bumiayu-hall-cli-wrapper` untuk setiap aplikasi terkelola (selain `9router-go`) di `/usr/local/bin/<slug>`.
  - Wrapper memuat `/etc/bumiayu-apps/<slug>.env` jika ada, menyetel default `BUGAR_DB_PATH` dan `BUGAR_HDD_DIR` untuk `bugar`, serta `DATA_DIR` untuk `dompetmungil`, sehingga perintah CLI dapat langsung dijalankan dari terminal SSH tanpa path penuh `/opt/bumiayu-apps/...`.
  - Menyimpan cadangan `<slug>.pre-hall.bak` bila sebelumnya ada binary non-wrapper di `/usr/local/bin/<slug>`, dan hanya menghapus wrapper pada `uninstall_app` bila memiliki penanda `# bumiayu-hall-cli-wrapper`.
  - Menjalankan penyegaran wrapper pada mode `--update --skip-apps` untuk seluruh aplikasi yang sudah terpasang di `/opt/bumiayu-apps/*`.
- **Sinkronisasi Versi & Panduan CLI (`VERSION`, `Cargo.toml`, `AdminAiSettings.tsx`, `README.md`, `docs/ARCHITECTURE.md`, `docs/AI_GUIDE.md`)**:
  - Menaikkan versi ke `2.2.05` (`Cargo.toml` `2.2.5`), mengganti string versi hardcoded `2.2.01` di `deploy/install.sh` dengan `HALL_VERSION="2.2.05"`, serta memperbarui `User-Agent` `src/manager.rs` menjadi `bumiayu-hall/2.2.05`.
  - Memperbarui petunjuk CLI di kartu **Koneksi Bridge Master** (`AdminAiSettings.tsx`) dan `docs/AI_GUIDE.md` agar menyertakan `sudo` serta pengingat pembaruan **Bugar (`v0.1.9+`)** dan **DompetMungil (`V04.04.003+`)** lewat tab **Katalog**.
  - Menambahkan unit test `test_canonical_unit_name_and_cli_wrapper_rendering` di `src/manager.rs`.

## [2.2.04] - 2027-01-02
### Added & Changed
- **Arsitektur Master Bridge Token (1 Token per Aplikasi) & Sesi Perangkat (`src/db.rs`, `src/bridge.rs`, `src/v2_api.rs`, `src/main.rs`)**:
  - Menambahkan tabel SQLite `bridge_master_config` (di-seed untuk `bugar` dan `dompetmungil`, menyimpan token Master `bhb_...` terenkripsi `ChaCha20Poly1305`) dan `bridge_device_sessions` (menyimpan hash SHA-256 dari token perangkat `bhd_...` dengan masa berlaku 30 hari, perbandingan constant-time, tanpa menyimpan token mentah maupun kata sandi pengguna).
  - Menambahkan migrasi idempoten kolom `device_session_id` pada `pending_drafts` dan indeks `idx_device_sessions_active`. Tabel `bridge_profiles` lama tetap dipertahankan agar tidak ada data yang terhapus.
  - Menambahkan helper `probe_bridge_master_app` (memverifikasi `is_master` atau scope `admin`), `fetch_bridge_directory_users`, `verify_bridge_user_credentials`, `fetch_bridge_meta_with_master`, `fetch_bridge_read_context_for_device`, `build_bugar_bridge_log_body`, `build_dm_bridge_tx_body`, dan `confirm_draft_with_master` (mengirim header `X-Bridge-Token`, `X-Bridge-Account-Id`, dan `Idempotency-Key: hall-draft-<id>`).
  - Menambahkan endpoint Admin (wajib `X-Admin-Token`): `PUT /api/v2/admin/bridge/master`, `POST /api/v2/admin/bridge/master/:app/test`, `GET /api/v2/admin/bridge/devices`, `DELETE /api/v2/admin/bridge/devices/:id`, serta bidang `bridge_master` dan `bridge_devices` pada `GET /api/v2/admin/ai/overview`.
  - Menambahkan endpoint Perangkat (`X-Device-Token`): `GET /api/v2/bridge/device/status`, `GET /api/v2/bridge/device/directory?app=`, `POST /api/v2/bridge/device/link`, `PUT /api/v2/bridge/device/wallet`, `POST /api/v2/bridge/device/unlink`, dan `DELETE /api/v2/bridge/device/sessions/:id` (validasi kepemilikan lintas perangkat, menolak pencabutan akun lain dengan HTTP `403`).
  - Memperbarui `chat_handler` dan `confirm_draft_handler` agar ketika Master Bridge aktif, draft yang belum tertaut akun tetap berstatus `PENDING` dengan respons `HTTP 401 NEEDS_APP_LOGIN` (`needs_app_login: true`, `login_app`, `pending_draft_ids`), nama akun tertaut ikut disensor Zero-ID, dan konfirmasi lintas perangkat ditolak dengan `HTTP 409 DEVICE_MISMATCH`.
- **UI Koneksi Bridge Master, Lazy 1-Step Login & Kontrol Multi-Perangkat (`frontend/src/types.ts`, `AdminAiSettings.tsx`, `ChatOverlay.tsx`)**:
  - Menyembunyikan kartu manual multi-profil `v2.2.03` di tab Admin **Bridge & AI** dan menggantinya dengan **Koneksi Bridge Master (1 Token per Aplikasi)** untuk **Bugar** dan **DompetMungil** (input tersembunyi + tombol mata, **Simpan Token**, **Uji Koneksi**, **Hapus Token**, jumlah akun terdaftar, dan perintah CLI terminal) serta daftar **Perangkat Tertaut** dengan tombol **Cabut** 1 langkah.
  - Mengganti pemilih profil lama di **ChatOverlay** dengan **Akun & Perangkat Strip** (status login Bugar/DompetMungil, badge `Aktif di N perangkat` bila lebih dari 1, banner peringatan belum login bahwa catatan belum tersimpan ke database, serta strip peringatan di dalam `DraftVerificationCard`).
  - Menambahkan modal **Akun & Perangkat Saya** (status per aplikasi, Login/Ganti Akun, Putus Koneksi, dropdown dompet default DompetMungil, serta pencabutan mandiri perangkat lain) dan **Lazy 1-Step Login Modal** (dropdown direktori akun live + input username manual + password dengan tombol mata + tombol cepat **Buka Bugar / DompetMungil (Daftar Akun)**) yang langsung menyimpan otomatis draft tertunda begitu login berhasil.
- **Versi, Pengujian & Dokumentasi (`VERSION`, `Cargo.toml`, `docs/AI_GUIDE.md`, `README.md`, `docs/ARCHITECTURE.md`)**:
  - Menaikkan versi ke `2.2.04` (`Cargo.toml` `2.2.4`), menambahkan test integrasi `test_v2204_master_bridge_lazy_login_multidevice_and_admin_revoke`, dan memperbarui dokumentasi untuk pasangan rilis **Bugar `v0.1.9`** dan **DompetMungil `V04.04.003`**.

## [2.2.03] - 2027-01-02
### Fixed & Added
- **Integrasi Bridge API v1 & Multi-Profil Anti Salah Akun (`src/db.rs`, `src/bridge.rs`, `src/v2_api.rs`, `src/main.rs`)**:
  - Menambahkan tabel SQLite terpisah `bridge_profiles` dan `bridge_profile_sessions` (tanpa menambah kolom kredensial pada `bridge_apps`) serta migrasi idempoten `profile_id` dan `account_label` pada `pending_drafts`.
  - Token Bridge API v1 (`bhb_...`) Bugar (`v0.1.7+`) dan DompetMungil (`V04.04.001+`) disimpan terenkripsi dengan `ChaCha20Poly1305` dan dikirim via header `X-Bridge-Token` serta `Idempotency-Key: <draft.id>` ke `POST /api/bridge/v1/logs` dan `POST /api/bridge/v1/transactions` (dengan fallback otomatis ke mode legacy PIN/login bila token belum diatur).
  - Menambahkan kunci PIN Argon2 opsional per profil, sesi unlock 30 hari, penolakan `HTTP 409 PROFILE_MISMATCH` untuk draft lintas profil, dan penyensoran nama profil/label akun ke `[USER]` pada sensor Zero-ID.
  - Menambahkan endpoint publik `GET /api/v2/bridge/profiles`, `POST /api/v2/bridge/profiles/:id/unlock`, `GET /api/v2/bridge/profiles/:id/meta`, serta endpoint admin (wajib `X-Admin-Token`) `POST /api/v2/admin/bridge/profiles`, `PUT /api/v2/admin/bridge/profiles/:id`, `DELETE /api/v2/admin/bridge/profiles/:id`, `POST /api/v2/admin/bridge/profiles/:id/test`, dan daftar `bridge_profiles` pada `GET /api/v2/admin/ai/overview`.
  - Menambahkan `delete_draft` pada `src/db.rs` untuk membersihkan draft regex duplikat bila AI sudah menghasilkan draft `<bh_drafts>` bertipe sama.
- **Konfirmasi Hybrid Seamless, Konteks Baca Zero-ID & Anti-Halusinasi (`src/bridge.rs`, `src/v2_api.rs`)**:
  - Menambahkan `extract_ai_drafts_block`, `store_ai_extracted_drafts`, `detect_chat_save_confirmation`, `enforce_anti_hallucination_reply`, `probe_bridge_app`, `fetch_bridge_meta_for_profile`, dan `fetch_bridge_read_context` (baca saja `/api/bridge/v1/summary`, `/accounts`, dan `/categories` tanpa PII).
  - Jika belum ada draft `PENDING` untuk profil aktif, chat selalu menyiapkan Kartu Verifikasi `PENDING` terlebih dahulu (mencakup `food` dengan estimasi kalori/makro AI, `workout`, `cardio`, `body_metric`, `habit` dengan default air putih `250 ml` dan konversi `sleep_hours` ke `sleep_minutes`, serta transaksi DompetMungil).
  - Jika draft `PENDING` sudah ada, pengguna dapat menekan **Konfirmasi & Simpan** (1 klik) atau membalas persetujuan di chat (mis. `"okey masukkan ya ke bugar yah"`) untuk mengeksekusi panggilan HTTP Bridge nyata (0 token AI) dan menolak klaim palsu tersimpan sebelum respons HTTP `2xx`.
  - Memperbarui `match_instant_app_launch` agar kata log (`masukkan`, `masukin`, `simpan`, `sarapan`, `gym`, `workout`) tidak salah memicu pintasan peluncur aplikasi.
- **Perbaikan `9router-go` (`catalog.json`, `deploy/install.sh`, `src/ai_engine.rs`)**:
  - Menyeragamkan `DATA_DIR=/var/lib/9router` di `catalog.json` dan `deploy/install.sh` untuk mencegah konflik dua file SQLite (`/var/lib/9router` vs `/var/lib/9router-go`).
  - Memperbarui `probe_router_models` agar mendeteksi karakter sensor `•` (HTTP `400`) dan menyertakan ringkasan isi error HTTP `401`/`403` asli dari gateway.
- **Antarmuka Multi-Profil, Markdown Aman & Auto-Reload Iframe (`frontend/src/types.ts`, `AdminAiSettings.tsx`, `ChatOverlay.tsx`, `OfficeWorkspace.tsx`, `App.tsx`)**:
  - Menambahkan tombol mata (tampil/sembunyi) dan peringatan karakter sensor `•` pada `API Key Gateway`, serta kartu **Profil Bridge Multi-Akun (Anti Salah Akun)** lengkap dengan **Uji Bridge**, dropdown dompet default DompetMungil, PIN opsional, dan konfirmasi hapus di sub-tab **Bridge & AI**.
  - Menambahkan komponen `MarkdownText` aman (tanpa `dangerouslySetInnerHTML`), pemilih profil aktif & modal buka PIN di header **ChatOverlay**, pengiriman `profile_id` + `X-Profile-Token`, sinkronisasi status `CONFIRMED` ke kartu sebelumnya, form edit lengkap seluruh tipe draft + dropdown dompet/kategori, badge akun dan `Estimasi AI (bisa diedit)`, serta tombol **Lihat di Bugar** / **Lihat di DompetMungil** yang memuat ulang iframe `OfficeWorkspace` lewat `reloadNonce`.
- **Versi & Dokumentasi (`VERSION`, `Cargo.toml`, `docs/AI_GUIDE.md`, `README.md`, `docs/ARCHITECTURE.md`)**:
  - Menaikkan versi dari `2.2.02` ke `2.2.03` (`Cargo.toml` `2.2.3`) dan memperbarui panduan Bridge API v1 multi-profil, arsitektur, serta catatan troubleshooting `9router-go`.
  - Kompatibilitas: tetap backward-compatible penuh; endpoint, tabel lama, `config.yaml`, `secrets.json`, dan mode login/PIN cadangan tetap dipertahankan.

## [2.2.02] - 2027-01-01
### Fixed & Added
- **Perbaikan Koneksi `9router-go` & Auto-Resolve Model (`src/ai_engine.rs`, `src/db.rs`)**:
  - Menambahkan `normalize_openai_base_url` yang otomatis menormalkan URL gateway (menghapus akhiran `/chat/completions` atau `/models` dan menambahkan `/v1` jika belum ada path).
  - Menambahkan `probe_router_models` serta `AiHttpTransport::fetch_models` agar `model_id` default `free/auto` pada jalur `9router_go` otomatis memilih combo/model nyata pertama dari `GET /v1/models` alih-alih mengirim string `free/auto` mentah yang memicu HTTP `400`/`404`.
  - Menambahkan `"stream": false` pada payload `/chat/completions`, ringkasan pesan error HTTP aman (`error.message` maks 160 karakter tanpa kredensial) pada `last_error`, dan memperpendek cooldown error koneksi/HTTP menjadi 30 detik.
  - Mereset cooldown dan `last_error` secara otomatis saat admin memperbarui model (`upsert_model`) atau menyimpan pengaturan AI (`PUT /api/v2/admin/ai/settings`), serta menambahkan helper `clear_all_model_cooldowns`.
- **Diagnostik Status Akurat & Endpoint Reset Cooldown (`src/v2_api.rs`, `src/main.rs`)**:
  - Memperbarui `GET /api/v2/chat/status` agar memverifikasi keterjangkauan gateway dan ketersediaan `/v1/models` secara white-label (mengembalikan `Belum Terhubung` bila gagal atau kosong, `Siap` hanya jika terhubung atau ada cadangan direct gratis aktif). Memperbaiki bug `status_label` pada `chat_handler` yang sebelumnya selalu mengembalikan `Siap`.
  - Memperbarui `GET /api/v2/admin/ai/overview` dan `POST /api/v2/admin/ai/test-connection` (kini menerima `api_key` opsional dari form sebelum disimpan) agar mengembalikan `auth_ok`, `status_code`, `models_count`, `models_found`, `combo_models`, dan `message` yang akurat (`ok` bernilai `true` hanya bila `auth_ok && models_count > 0`).
  - Menambahkan endpoint admin baru `POST /api/v2/admin/ai/models/reset-cooldown` (wajib `X-Admin-Token`).
- **UI Diagnostik 4 Lampu, Chip Model, & Edit Inline (`frontend/src/components/AdminAiSettings.tsx`, `ChatOverlay.tsx`, `frontend/src/types.ts`)**:
  - Menambahkan Checklist Diagnostik 4 Lampu di sub-tab **Bridge & AI** (`1. Gateway & Service`, `2. API Key Gateway`, `3. Model di Gateway`, `4. Status Chat AI`).
  - Menampilkan chip **Model Terdeteksi di Gateway** yang dapat diketuk langsung untuk menerapkan `model_id` ke model utama, tombol **Reset Cooldown**, tampilan `Error terakhir:` pada tiap baris model, serta tombol **Edit Model ID** inline (seluruh kontrol minimal `44px`).
  - Memperbarui `ChatOverlay.tsx` agar menyinkronkan badge status langsung dari respons `POST /api/v2/chat` dan menampilkan banner netral white-label ketika status `Belum Terhubung`.
- **Panduan Penggunaan & Troubleshooting AI (`docs/AI_GUIDE.md`, `README.md`, `docs/ARCHITECTURE.md`)**:
  - Menambahkan panduan lengkap [docs/AI_GUIDE.md](docs/AI_GUIDE.md) berisi arsitektur 2 lapisan `9router-go`, 5 langkah setup awal, arti status koneksi (Chat white-label, 4 lampu Admin, dan TUI), tabel troubleshooting termasuk perintah `curl`, alternatif Direct OpenAI-compatible/Ollama, dan panduan pemakaian harian.
  - Memperbarui `README.md` dengan ringkasan `v2.2.02`, panduan singkat menghubungkan AI, tautan ke `docs/AI_GUIDE.md`, serta sinkronisasi versi (`2.2.02` / `2.2.2`).

## [2.2.01] - 2027-01-01
### Fixed & Added
- **Opsi AI, Pilihan Engine, dan Akses Non-Lokal pada Installer TUI (`deploy/install.sh`, `src/main.rs`, `src/db.rs`, `src/deps.rs`, `src/tui.rs`)**:
  - Menambahkan wizard interaktif (`whiptail` dan fallback teks) untuk memilih apakah fitur Asisten Chat AI diaktifkan atau tidak. Jika dinonaktifkan, kolom pencarian Home otomatis kembali menjadi filter aplikasi lokal biasa.
  - Jika AI diaktifkan, tersedia pilihan engine: `9router-go` (auto-install port `20130`), `9routerx` (alternatif Go port `20128`), atau `manual_openai` (Ollama, Groq, OpenRouter, Gemini).
  - Menambahkan 3 mode akses jaringan untuk router AI dan aplikasi: `local` (`127.0.0.1`), `tailscale` (`0.0.0.0` / LAN / VPN), dan `publish` (subdomain `9router.<domain>` melalui Reverse Proxy).
  - Menambahkan flag CLI baru: `--no-ai`, `--ai-engine=`, `--bind-mode=`, dan `--publish-domain=`, serta subperintah `bumiayu-hall init-ai` untuk menyinkronkan pilihan installer langsung ke `hall.db` dan `config.yaml`.
  - Menambahkan fungsi kontrol router sadar-engine (`is_router_unit_active_for_engine`, `control_router_service_for_engine`) pada `src/deps.rs` dan `src/v2_api.rs`, serta shortcut `c` (toggle Chat AI) dan `b` (siklus bind mode) di `src/tui.rs`.
- **Panduan Setup Cepat, Uji Koneksi, & Binding di Web UI (`frontend/src/components/AdminAiSettings.tsx`, `src/v2_api.rs`, `src/proxy_apply.rs`, `frontend/src/utils/proxyConfigGen.ts`)**:
  - Menambahkan toggle **Aktifkan Asisten Chat AI**, pemilih **Engine AI**, kontrol 3 mode akses jaringan + tombol **Terapkan Binding & Restart Router** (`POST /api/v2/admin/ai/apply-bind`), tombol **Uji Koneksi Endpoint** (`POST /api/v2/admin/ai/test-connection`), serta panel **Panduan Setup Cepat** dengan URL dashboard terhitung dan langkah penyiapan per engine.
  - Memperbarui generator `Caddyfile` dan `nginx.conf` (backend dan frontend) agar menyertakan blok `9router.<domain>` secara otomatis saat mode publish aktif (melewati duplikasi jika tile `9router` sudah terdaftar).
- **Ekspansi Katalog Resmi dari 3 menjadi 11 Aplikasi (`catalog.json`, `src/catalog.rs`, `src/manager.rs`, `deploy/install.sh`)**:
  - Menambahkan 8 aplikasi self-hosted single-binary ARM64/AMD64 terverifikasi (tanpa Docker): **FileBrowser** (`:8082`), **Memos** (`:5230`), **Homebox** (`:7745`), **Syncthing** (`:8384`), **Beszel Hub** (`:8090`), **Gotify** (`:8086`), **Fusion RSS** (`:8085`), dan **9router-go** (`:20130`), melengkapi **Senandung**, **Bugar** (khusus ARM64), dan **DompetMungil**.
  - Menambahkan pencocokan wildcard (`fnmatch` / `wildcard_match`), ekstraksi arsip `.tar.gz`/`.tgz` dan `.zip` (`archive_binary`), serta substitusi `{BIND_HOST}` pada manajer aplikasi backend maupun `deploy/install.sh`.
  - Memperbarui menu checklist `deploy/install.sh` untuk menampilkan seluruh 11 aplikasi resmi.
- **Animasi Halus Gaya iOS (`MOTION 2`) & Perbaikan Bug UI (`DESIGN.md`, `frontend/src/index.css`, `ChatOverlay.tsx`, `HomeTab.tsx`, `BottomNav.tsx`, `OfficeWorkspace.tsx`, `ActiveAppsDock.tsx`, `App.tsx`, `SettingsTab.tsx`, `AppTileCard.tsx`, `src/main.rs`)**:
  - Menaikkan dial gerak ke `MOTION 2` dengan kurva pegas `cubic-bezier(0.32, 0.72, 0, 1)`: animasi buka dan tutup mulus pada `ChatOverlay` (`ios-sheet-in` / `ios-sheet-out`), transisi perpindahan tab dan sub-tab (`ios-tab-enter`), animasi buka `OfficeWorkspace` (`ios-workspace-in`), `ActiveAppsDock` (`ios-dock-in`), dialog (`ios-modal-in`), serta respons sentuh `.ios-tap` (otomatis dimatikan pada `prefers-reduced-motion` dan `lite-mode`).
  - Memperbaiki error HTTP `404` pada `GET /api/apps/:slug/icon` dengan mengembalikan monogram SVG deterministik HTTP `200 image/svg+xml` saat ikon aplikasi belum terdaftar atau belum tersimpan di cache.
  - Menaikkan seluruh target sentuh `< 44px` di `SettingsTab` (sakelar `ToggleSwitch`, tombol `Tambah`, `Sinkronkan Aplikasi`, `Muat Ulang Ikon`, hapus tile, `Caddy`/`Nginx`, `HTTPS`/`HTTP`, `Kunci Kembali`, `Buka Kunci`, `Lupa Sandi`, `Reset Sandi Admin`, `Test`/`Simpan Koneksi`, pilihan `Admin`/`Root`, simpan sandi/pertanyaan, toggle dan simpan YAML) serta tombol tutup mini-status `OfficeWorkspace` menjadi minimal `44px`.
- **Konsolidasi Branch & Dokumentasi (`README.md`)**: Menggabungkan rilis terbaru `v2.2.01` ke branch default `main`, membuat branch arsip `v2-old` (`v2.1.00`) dan `v1-old` (`v1.0.00`, melengkapi `v1-stable`), serta memperbarui `README.md` dengan tabel struktur branch, perintah installer/flag terbaru, lokasi panel pengaturan AI/TUI, flowchart, dan panduan uninstall.

## [2.2.00] - 2026-12-31
### Added & Changed
- **Integrasi Asisten AI Hybrid (`9router-go`), Guardrail Rp0 & White-Label (`src/ai_engine.rs`, `src/db.rs`, `src/v2_api.rs`)**:
  - Menambahkan database terpusat SQLite `hall.db` (WAL, izin `0600`, `rusqlite` bundled dengan FTS5) serta enkripsi simetris lokal `ChaCha20Poly1305` (`hall.key`) untuk menyimpan konfigurasi AI, model gratis, penggunaan token, kamus medis, dan draft `PENDING` secara sinkron antara Web UI Admin dan Terminal TUI. File `config.yaml` dan `secrets.json` lama tetap utuh.
  - Mode routing **Hybrid**: memprioritaskan `9router-go` lokal (`http://127.0.0.1:20130/v1`) dengan dukungan fallback langsung ke provider OpenAI-compatible gratis bila admin mengisi API key.
  - **Hard Free-Only Lock (Rp0)**: menolak model non-`free` di level validasi API, pre-dispatch, dan constraint `CHECK (tier = 'free')` SQLite.
  - Pelacakan token harian/bulanan (`prompt_tokens`, `completion_tokens`, `total_tokens`), rate limit per sesi anonim, auto-switch di ambang aman default `90%`, serta cooldown dan fallback otomatis saat HTTP `429`, `402`, atau error billing. Jika semua kuota gratis penuh, panggilan dihentikan dengan pesan ramah tanpa biaya.
  - Antarmuka pengguna biasa bersifat white-label penuh: hanya menampilkan status netral (`Siap`, `Batas Kuota`, atau `Belum Aktif`) tanpa membocorkan nama provider, model, atau router.
- **Search-to-Chat AI, Peluncur 0-Token & Bridge Aplikasi Ephemeral (`src/bridge.rs`, `frontend/src/components/ChatOverlay.tsx`, `HomeTab.tsx`)**:
  - Mengetuk kolom pencarian di **Home** membuka layar **Asisten Bumiayu Hall** dengan animasi halus `animate-chat-enter` (menghormati `prefers-reduced-motion` dan `lite-mode`).
  - Mengetik nama aplikasi terdaftar (`senandung`, `bugar`, `dompetmungil`) dideteksi lokal (0 token AI) dan menampilkan kartu peluncur bergambar; mengetuknya menyalakan layanan otomatis bila mati (`POST /api/v2/apps/:slug/ensure-running`) lalu membukanya di `Kantor Keep-Alive`.
  - Narasi kesehatan dan pengeluaran menghasilkan Kartu Verifikasi terpisah (`Bugar` dan `DompetMungil`) dengan tombol **Konfirmasi & Simpan** / **Batal**. Kredensial Bugar (PIN) dan DompetMungil (username/password) tidak disimpan di server dan hanya diminta sementara saat pengguna mengonfirmasi simpan.
  - Riwayat percakapan disimpan sementara di `sessionStorage` browser saja (Zero-ID).
- **Privasi Zero-ID, RAG Medis FTS5 & Pencarian Whitelist (`src/privacy.rs`, `src/rag.rs`)**:
  - Sensor lokal sebelum panggilan keluar ke AI: email (`[EMAIL_1]`), telepon (`[TELP_1]`), NIK 16 digit (`[ID_1]`), alamat jalan (`[ALAMAT_1]`), dan nama (`[USER]`).
  - Kamus kesehatan lokal SQLite FTS5 berisi 10 entri awal, detektor kata kunci darurat (*red flag*) lokal (119 / IGD), pencarian web live ketat khusus 6 domain whitelist (`kemkes.go.id`, `who.int`, `cdc.gov`, `nhs.uk`, `mayoclinic.org`, `medlineplus.gov`) dengan validasi host anti-spoof dan fallback otomatis ke FTS5 saat offline, serta disclaimer edukasi medis.
- **Terminal TUI & Sub-menu Admin Sinkron (`src/tui.rs`, `frontend/src/components/AdminAiSettings.tsx`, `SettingsTab.tsx`)**:
  - Menambahkan subperintah `bumiayu-hall tui` (`ratatui` + `crossterm`), `bumiayu-hall deps`, dan `bumiayu-hall status` (plus wrapper `/usr/local/bin/bumiayu-hall-tui`).
  - Menambahkan 4 sub-menu Admin di dalam tab **Pengaturan** (`Bridge & AI`, `Privasi & RAG`, `Akses Server` Privat vs Publish tersinkron ke `reverse_proxy`, dan `Update & Dependensi` bergaya `apt`).
- **Smart Installer `apt`-style & Batas Ukuran Biner 50 MB (`deploy/install.sh`, `Cargo.toml`, `.github/workflows/release.yml`)**:
  - Menambahkan pemindaian dependensi otomatis, estimasi ukuran unduhan, konfirmasi `[Y/n]`, dukungan `--dry-run`, `--check-deps`, `--update`, `--skip-9router`, pemasangan `9router-go` terverifikasi SHA-256 ke `bumiayu-9router.service`, serta wrapper `bumiayu-hall-tui`.
  - Menaikkan batas ukuran biner Bumiayu Hall dari 12 MB menjadi 50 MB (`MAX_BYTES=52428800`), mengaktifkan profil rilis hemat ukuran (`lto = "thin"`, `strip = true`), dan menambahkan `CC_aarch64_unknown_linux_gnu` di CI untuk cross-compile SQLite ARM64.

## [2.1.00] - 2026-12-26
### Fixed & Added
- **Perbaikan Safe-Area iPhone PWA & Tinggi Bar Mode Kantor (`frontend/index.html`, `App.tsx`, `OfficeWorkspace.tsx`)**:
  - Menambahkan `env(safe-area-inset-top)`, `env(safe-area-inset-left)`, dan `env(safe-area-inset-right)` pada wrapper utama aplikasi serta `#office-workspace-bar` agar tidak lagi menabrak jam, sinyal, dan baterai iPhone.
  - Mengubah meta `apple-mobile-web-app-status-bar-style` agar mengikuti tema (`default` pada mode siang, `black-translucent` pada mode malam) sehingga teks status bar iOS selalu terbaca.
  - Mengganti offset `top` hardcode (`top-[104px]` / `top-[56px]`) dengan pengukuran tinggi nyata `#office-workspace-bar` menggunakan `ResizeObserver`, mencegah teks bantuan terpotong atau menindih iframe aplikasi seperti Senandung.
  - Meringkas banner bantuan menjadi 1 baris padat, menyimpan status tutup secara permanen di `localStorage` (`bumiayu_office_hint_dismissed`), dan menyediakan tombol **Info** untuk membukanya kembali (atau reset lewat tombol ulangi tutorial).
- **Mode Layar Penuh (Sembunyikan Bar) di Mode Kantor (`OfficeWorkspace.tsx`)**:
  - Menambahkan tombol **Sembunyikan Bar** agar ruang layar HP maksimal saat membuka aplikasi seperti Senandung.
  - Saat bar disembunyikan, tombol pil mengambang `Hall` muncul di pojok kanan-atas tepat di bawah `safe-area-inset-top` agar tidak menutupi bottom navigation aplikasi target.
- **Mini-Status Server di Bar Mode Kantor (`OfficeWorkspace.tsx`)**:
  - Menampilkan titik status kesehatan server (dan suhu CPU bila tersedia) langsung di bar Mode Kantor; mengetuknya membuka baris ringkas `CPU %`, suhu, dan `RAM` tanpa menambah beban polling baru.
- **Notifikasi Alert Sederhana (`AlertBanner.tsx`, `TopHeader.tsx`)**:
  - Menampilkan banner peringatan yang dapat ditutup sementara (`sessionStorage`) di bagian atas tab **Home** dan **Performa** serta badge jumlah peringatan pada ikon header saat suhu CPU `>= 75°C`, disk utama `> 90%`, atau ada layanan berstatus `Down` / `Offline` / `Stopped`.
- **Pintasan Quick Actions PWA (`manifest.webmanifest`, `App.tsx`)**:
  - Memperbarui warna `manifest.webmanifest` agar selaras dengan `DESIGN.md` (`#F4FBF4` / `#076453`) dan menambahkan shortcut layar utama untuk **Senandung** (`/?open=senandung`), **Bugar** (`/?open=bugar`), **DompetMungil** (`/?open=dompetmungil`), dan **Katalog** (`/?tab=catalog`).

## [2.0.00] - 2026-12-23
### Added & Changed (Major Architecture Release)
- **Standalone App Manager & Katalog Hybrid (`src/catalog.rs`, `src/manager.rs`, `catalog.json`)**:
  - Bumiayu Hall v2 kini mengelola pemasangan, pembaruan, kontrol service (`start`/`stop`/`restart`), dan pencopotan aplikasi secara mandiri via `systemd` tanpa wajib bergantung pada Mastermind v2 (integrasi Mastermind dipindahkan ke mode opsional/legacy).
  - Menyertakan katalog bawaan tertanam untuk **Senandung** (`:8989`), **Bugar** (`:8080`, ditandai `Khusus ARM64` pada host amd64), dan **DompetMungil** (`:1100`), ditambah sinkronisasi online ke `catalog.json` serta dukungan tambah/hapus aplikasi custom (`POST /api/v2/catalog/custom`, `DELETE /api/v2/catalog/custom/:slug`).
  - Mendeteksi instalasi lama (`senandung.service`, `bugar.service`, `dompetmungil.service`, `bumiayu-*.service`) tanpa menimpa folder data `/var/lib/<slug>` maupun `/mnt/hdd1/<slug>`.
  - Menambahkan mode aman otomatis (`safe_readonly`) saat berjalan di Windows atau Linux tanpa `systemd`/non-root sehingga Launcher, Mode Kantor, dan Katalog tetap berjalan tanpa error.
- **Pengaman Update, Uninstall, & Dependensi**:
  - Verifikasi SHA-256 opsional dari `checksums.txt` (membatalkan instalasi bila hash tidak cocok; mencatat peringatan di log bila `checksums.txt` tidak tersedia).
  - Cadangan binary lama (`.bak`), health-check HTTP/TCP hingga 15 detik, dan auto-rollback bila service baru gagal menyala.
  - Kebijakan uninstall aman secara default (mempertahankan `/var/lib/<slug>` dan `/mnt/hdd1/<slug>`); penghapusan permanen `/var/lib/<slug>` wajib melewati konfirmasi ganda dengan mengetik ulang slug aplikasi.
  - Pemeriksaan dan pemasangan dependensi opsional dengan allowlist ketat (`yt-dlp`, `ffmpeg`).
  - Stream progres real-time via SSE `GET /api/v1/events` (`event: job`) dan fitur Cek & Self-Update Bumiayu Hall (`POST /api/v2/system/self-update`).
- **Mode Kantor Keep-Alive & Mini-Dock (`OfficeWorkspace.tsx`, `ActiveAppsDock.tsx`)**:
  - Membuka aplikasi di dalam wadah `iframe` persisten agar audio, WebSocket, dan state (misal Senandung Room Play) tetap berjalan saat di-minimize atau berpindah ke aplikasi lain seperti Bugar.
  - Mini-Dock aplikasi aktif tampil tepat di atas navigasi bawah untuk pemulihan 1 ketukan atau penutupan untuk membebaskan RAM browser.
  - Membatasi sesi aktif menjadi maksimal 3 aplikasi (mode normal) dan 2 aplikasi (Mode Ringan) dengan dialog konfirmasi saat batas penuh, deteksi mixed content HTTPS ke HTTP, serta tombol cepat **Tab Baru** di setiap kartu dan bar ruang kerja.
- **Auto-Port Pintar & Reroute Reverse Proxy (`src/proxy_apply.rs`, `proxyConfigGen.ts`)**:
  - Memilih port default aplikasi atau menggeser `+1` jika port bentrok, mendaftarkan Tile otomatis ke `config.yaml`, dan menyegarkan konfigurasi Caddy/Nginx dengan header `Content-Security-Policy: frame-ancestors 'self' <scheme>://hall.<domain>` serta penghapusan `X-Frame-Options` pada blok aplikasi.
  - Endpoint `POST /api/v2/proxy/apply` (Admin) mendukung validasi konfigurasi, cadangan `.bak`, dan reload otomatis.
- **Navigasi 4 Tab Baru & Pembersihan `antislop` (`DESIGN.md`, `docs/ARCHITECTURE.md`)**:
  - Mengganti tab `3D · Soon` dengan tab **Katalog**, memindahkan ringkasan **Alur Rute & Topologi Jaringan** ke tab **Performa**, serta menghapus `Topology3DTab.tsx`.
  - Menerapkan aturan `DESIGN.md` dan `antislop` Mode 1: menghapus pola titik `.ghibli-bg`, menghapus sparkle dekoratif di header, menghentikan seluruh animasi loop > 5 detik, menyesuaikan kontras status mode siang agar lolos WCAG AA (`>= 4.5:1` teks / `>= 3:1` UI), memperbaiki semantik `AppTileCard` (tanpa `<button>` di dalam `<a>`), serta menaikkan tap target mobile minimal 44px.
- **Installer CLI/TUI v2 (`deploy/install.sh`)**: Menambahkan menu pilihan aplikasi katalog (`whiptail` atau prompt bernomor dengan opsi `--skip-apps`/`--non-interactive`), cadangan `.bak`, verifikasi SHA-256 opsional, dan health-check otomatis.
- **Dokumentasi `README.md`**: Menambahkan ringkasan aliran kerja aplikasi, flowchart Mermaid (instalasi, auto-rollback, proxy, Mode Kantor Keep-Alive, Mini-Dock), serta panduan uninstall aman untuk aplikasi katalog maupun Bumiayu Hall.
- **Kompatibilitas**: Skema `config.yaml` v1 tetap kompatibel penuh karena seluruh field baru (`office`, `catalog_sync_url`, `custom_catalog`, `reverse_proxy.config_path`, `reverse_proxy.auto_reload`, `tiles[].open_mode`, `tiles[].managed_by`) memakai `#[serde(default)]`.

## [1.0.00] - 2026-12-23
### Added & Released (Stable Milestone)
- **Rilis Stabil Pertama (`v1.0.00`)**: Mengonsolidasikan seluruh fitur seri `v0.1.00` hingga `v0.11.00` menjadi rilis stabil arsip di branch `v1-stable` dan tag `v1.0.00` sebelum pengembangan arsitektur v2.
- **Ringkasan Fitur v1 Stable**:
  - Antarmuka **Botanical Anime Dual-Mode** (Siang dan Malam) serta **Mode Ringan** untuk SBC berdaya rendah (Odroid C2 / STB HG680P).
  - Arsitektur **Subdomain Reverse Proxy** (generator `Caddyfile` dan `nginx.conf` dengan preset `sslip.io`) ditambah fallback otomatis **Direct Port** (`http://<host-aktif>:<port>`).
  - **Telemetri Server Nyata** (`SystemMonitor` stateful) dengan grafik histori `15m`, `1j`, dan `24j`, suhu termal, penyimpanan, load average, serta proses teratas.
  - **Auto-Extractor Logo Aplikasi** (`GET /api/apps/:slug/icon`) dengan validasi magic bytes, cache lokal, dan proteksi anti-SSRF same-origin.
  - **Keamanan Admin Argon2** (`secrets.json`), autentikasi header `X-Admin-Token` untuk editor YAML dan pengaturan Mastermind v2, serta reset sandi melalui 3 pertanyaan verifikasi.
  - **Integrasi Mastermind v2** (sinkronisasi manifest, bridge token, SSE status, dan kontrol ON/OFF service).
- **Aturan Dokumentasi Proyek (`AGENTS.md` dan `GEMINI.md`)**: Menambahkan aturan wajib di root repositori agar setiap perubahan memperbarui `CHANGELOG.md`, menyesuaikan `README.md` (serta dokumen arsitektur terkait bila ada), dan mematuhi skema versi `A.B.CC`.

## [0.11.00] - 2026-12-18
### Changed & Added
- **Arsitektur Subdomain Reverse Proxy + Fallback Direct Port**: Menghapus internal path-proxy `/p/<slug>/` yang sebelumnya memicu konflik origin, WebSocket, dan Service Worker pada aplikasi seperti Senandung Room Play. Bumiayu Hall kini fokus menjadi launcher, monitor, dan generator config **Caddyfile / nginx.conf** dengan fallback otomatis **Direct Port** (`http://<host-aktif>:<port>`).
- **Penyegaran Desain Stitch Anime (Mode Siang & Malam)**: Mengadopsi tampilan Ghibli Botanical Light & Night Forest Dark lengkap dengan maskot *kuro* dan ilustrasi ruang kerja WebP ringan (~152 KB total), navigasi 4 tab responsif (*Home*, *Performa*, *3D · Soon*, *Pengaturan*), Mode Ringan (~2 GB RAM), serta ikon `lucide-react` lokal tanpa ketergantungan CDN eksternal.
- **Telemetri Nyata & Grafik Histori (15m / 1j / 24j)**: Menggunakan `SystemMonitor` stateful + ring buffer in-memory (`< 15 KB` RAM) untuk grafik beban CPU nyata, suhu termal, partisi penyimpanan, load average, dan daftar proses teratas; sekaligus menghapus tombol stub Poweroff/Reboot.
- **Keamanan Endpoint Admin**: Mewajibkan header `X-Admin-Token` pada editor YAML (`GET/PUT /api/config/yaml`) serta mengisolasi pengaturan Mastermind v2 di `PUT /api/config`, sementara pengelolaan Webapps & Generator Caddy/Nginx tetap cepat diakses di jaringan pribadi.

## [0.10.00] - 2026-12-11
### Added
- **Favicon & Ikon PWA iOS/Android**: Logo minimalis 2x2 Metro Tiles (`favicon.svg`, multi-size `favicon.ico`, `apple-touch-icon.png` 180x180 opaque `#0a0a0c`, `icons/icon-192.png`, `icons/icon-512.png`, `icons/icon-512-maskable.png`) beserta pembaruan `manifest.webmanifest`, `index.html`, `sw.js` (`bumiayu-hall-v2`), dan logo pada top bar aplikasi.
- **Auto-Extractor Logo Aplikasi Asli (`GET /api/apps/:slug/icon`)**: Mengekstrak ikon asli dari HTML dan web manifest tiap aplikasi target (mendukung inline SVG `data:image/svg+xml` seperti Senandung, path relatif, dan sub-path seperti Kompic) dengan perlindungan anti-SSRF same-origin, validasi magic bytes, cache memori + disk (`icon_cache/`), serta fallback monogram 2 huruf pengganti bola globe.
- **Kontrol & Konsistensi UI (`AppLogo`)**: Field opsional `icon_url` di `config.yaml`, endpoint admin `POST /api/apps/icons/refresh` + tombol **Muat Ulang Ikon** di tab Pengaturan, dan tampilan thumbnail logo asli di dashboard kartu aplikasi maupun daftar Aplikasi Terdaftar.

## [0.9.00] - 2026-12-11
### Fixed & Added
- **Fix Seamless Reverse Proxy (`/p/<slug>/`)**: Menambahkan route `/p/:slug/` yang sebelumnya jatuh ke fallback `index.html`, dukungan HTTPS self-signed lokal, serta HTML `<base>` / `href` / `src` / `Location` rewriting agar aplikasi tujuan benar-benar terbuka ke port targetnya.
- **Reset Sandi Admin (3 Pertanyaan Verifikasi)**: Admin dapat mengatur 3 pertanyaan mudah diingat (terenkripsi Argon2) di Pengaturan dan mereset sandi Admin jika lupa dengan menjawab ketiganya benar.
- **Tutorial Interaktif dengan Spotlight & Garis Panah**: Tutorial otomatis berpindah ke tab yang sedang dijelaskan (`Home`, `Performa`, `Pengaturan`), menyorot kotak bagian aslinya, dan menarik garis panah penunjuk ke elemen target.

## [0.8.00] - 2026-12-11
### Changed & Added
- **Integrasi Mastermind v2 + Refined UI/UX Overhaul**: Menggabungkan autentikasi Bridge Token (`X-Bumiayu-Bridge-Token`), manifest sync, SSE status, dan kontrol service Mastermind v2 ke dalam antarmuka baru.
- **Refined Top Bar & Surface UI**: Logo + nama server/user & indikator jaringan seimbang di kiri, avatar rapi di kanan, dan kartu aplikasi bergaya netral gelap dengan 1 warna aksen harmonis.
- **Navigasi Permanen & Halaman Pengaturan Penuh**: Bottom navigation bar selalu tampil di mobile maupun desktop; tab **Pengaturan** menjadi halaman penuh (bukan popup) dengan pola **Unlock-to-Manage** untuk akses Admin.
- **Deteksi Layanan Nyata (Tanpa Dummy/Template)**: Menghapus daftar port tebakan palsu (AdGuard, Portainer, Jellyfin, Cockpit) dan menggantinya dengan pembacaan port aktif (`ss -tlnH` + `<title>` HTML) serta endpoint `POST /api/discover/sync`.
- **Peta 3D Dinonaktifkan Sementara**: Mengganti Three.js dengan halaman ringan **Coming Soon** sehingga ukuran bundle jauh lebih kecil dan responsif di ARM64.
- **Bantuan & Tutorial Interaktif**: Panduan cara pakai lengkap dan tombol **Mulai Tutorial Langkah Demi Langkah** tersedia langsung di halaman Pengaturan untuk semua pengguna.

## [0.3.00] - 2026-11-26
### Added
- **Smart-Hub Mobile UI**: Greeting + User Avatar di kanan atas, kartu **Cuaca Hari Ini** & **Load Sistem (%)**, serta 4-ikon Bottom Bar (`Home`, `Performa`, `3D` / `App Mgr`, `Pengaturan`).
- **Role System (Admin & User)**:
  - Password **Admin** dan **Root** terenkripsi menggunakan **Argon2** di `secrets.json` (dipertahankan saat update).
  - Admin: Quick Access server, kontrol **ON/OFF** aplikasi (Mastermind / `systemd`), dan tombol **Masuk ke User Mode**.
  - User: Tampilan bersih dengan Search Bar, tombol **Launch**, Detail Performa Server, dan akses login Admin tersembunyi di **Pengaturan → Tentang Aplikasi Bumiayu Hall**.
- **2.5D Isometric Office (`Office3DView`)**: Visualisasi server poligon client-side yang di-*lazy-load* (`0.89 kB` gzip).
- **First-Launch Device Token**: Registrasi token perangkat otomatis saat menekan tombol **Mulai** di akhir tutorial.

## [0.2.00] - 2026-11-26
### Added
- Penamaan binary rilis bersih (`bumiayu-hall-linux-arm64`, `bumiayu-hall-linux-amd64`, `bumiayu-hall-windows-amd64.exe`).
- Dukungan `systemd` (`deploy/bumiayu-hall.service` dan `deploy/install.sh`).
- Deteksi aplikasi via **Mastermind API** (`GET /api/apps`) + fallback local port scan.
- Mobile Bottom Bar (Thumb Zone) + iPhone `safe-area-inset-bottom`.

## [0.1.00] - 2026-11-26
### Added
- Rilis awal Bumiayu Hall (Rust Axum + React Vite TypeScript + Tailwind CSS).
- Auto-port `1001` (+1 increment), same-origin reverse proxy (`/p/<slug>/`), deteksi Tailscale, dan konfigurasi `config.yaml`.
