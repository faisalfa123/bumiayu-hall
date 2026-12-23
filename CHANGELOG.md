# Changelog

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
- **Dokumentasi `README.md` v1**: Menambahkan aliran kerja aplikasi v1.0.00, flowchart Mermaid sistem, dan panduan uninstall dari `systemd`.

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
