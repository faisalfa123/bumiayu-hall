# Bumiayu Hall

**Bumiayu Hall** adalah *web app launcher* dan monitor server super ringan yang dibangun dengan **Rust (Axum)** dan **React + TypeScript + Tailwind CSS**. Dirancang khusus untuk perangkat ARM64 berdaya rendah seperti **Odroid C2** atau **STB HG680P (DietPi)**, lengkap dengan antarmuka **Botanical Anime Dual-Mode (Siang & Malam)** dan dukungan penuh **Tailscale**.

---

## ✨ Fitur Utama

1. **Tampilan Botanical Anime (Siang & Malam + Mode Ringan)**
   - Desain cel-shaded ringan tanpa blur berat, lengkap dengan maskot server dan ilustrasi ruang kerja siang/malam dalam format WebP hemat ruang (~152 KB).
   - **Mode Ringan (~2 GB RAM)** mematikan animasi dekoratif agar tetap responsif di SBC maupun browser mobile.
   - Seluruh ikon dan gaya dibundel lokal (*offline-safe* di LAN tanpa bergantung pada CDN font eksternal).
2. **Akses WebApp Terisolasi (Direct Port & Subdomain Reverse Proxy)**
   - Setiap aplikasi dibuka di tab baru dengan origin tersendiri sehingga **WebSocket, audio streaming, Service Worker, dan `localStorage`** (seperti *Senandung Room Play*) berjalan penuh tanpa bentrok.
   - **Fallback Direct Port Otomatis:** Sebelum memasang reverse proxy, aplikasi ber-host `127.0.0.1` otomatis diarahkan ke IP LAN atau IP Tailscale yang sedang dipakai browser.
   - **Generator Config Caddy & Nginx:** Tersedia langsung di halaman **Pengaturan**, lengkap dengan preset `sslip.io` (*Zero-DNS*) serta header WebSocket dan streaming untuk Nginx.
3. **Telemetri Server Nyata & Grafik Histori (`15m / 1j / 24j`)**
   - Pemantauan stateful CPU, suhu termal, RAM, partisi penyimpanan, *uptime*, *load average*, dan proses teratas dengan ring buffer hemat memori.
4. **Topologi Alur Kerja Interaktif (`3D · Soon`)**
   - Memvisualisasikan jalur permintaan dari pengguna → Tailscale/LAN → Bumiayu Hall → WebApps terdaftar beserta form tambah cepat.
5. **Auto-Port `1001` (+1 Increment) & Ekstraktor Logo Aplikasi**
   - Otomatis mencari port kosong mulai dari `1001` dan mengambil logo/ikon asli dari setiap aplikasi lokal (`GET /api/apps/:slug/icon`).
6. **Integrasi Mastermind v2 & Keamanan Admin Argon2**
   - Mendukung sinkronisasi manifest Mastermind v2, *unlock* Admin terenkripsi Argon2 (`secrets.json`), reset sandi via 3 pertanyaan verifikasi, serta editor `config.yaml` yang dilindungi token admin.

---

## 🏷️ Sistem Versioning (`A.B.CC`)

Bumiayu Hall menggunakan skema versi **`A.B.CC`** (tercatat di file [`VERSION`](VERSION) dan GitHub Releases):

- **`A` (Major / Stable Release):** Dirilis saat fitur dan stabilitas sudah teruji dan siap digunakan secara penuh.
- **`B` (Beta / Unstable Release):** Dirilis saat ada penambahan banyak fitur baru dibandingkan perbaikan bug.
- **`CC` (Canary / Nightly Release):** Dirilis langsung setiap kali ada perbaikan bug (*bugfix*) cepat.

Contoh: `0.11.00` (Pembaruan fitur dan UI besar), `0.11.01` (Canary bugfix), `1.0.00` (Rilis stabil v1 saat ini, diarsipkan di branch `v1-stable`).

---

## 📜 Aturan Kontribusi & Dokumentasi Proyek
Repositori ini menetapkan aturan kerja di [AGENTS.md](AGENTS.md) dan [GEMINI.md](GEMINI.md):
- Setiap perubahan fitur, perbaikan bug, atau perubahan konfigurasi wajib mencatat detail pada [CHANGELOG.md](CHANGELOG.md).
- Setiap perubahan fitur utama, alur instalasi, API, atau arsitektur wajib memperbarui [README.md](README.md) (dan dokumen arsitektur terkait bila ada).
- Nomor versi mengikuti skema `A.B.CC` pada [VERSION](VERSION) dan disinkronkan dengan `Cargo.toml`.

---

## 🚀 Cara Menjalankan

### 1. Instalasi Otomatis di Linux / Odroid C2 / STB HG680P (`systemd`)
Jalankan perintah berikut agar Bumiayu Hall terinstall di `/usr/local/bin/bumiayu-hall` dan aktif otomatis saat boot melalui `systemd`:
```bash
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash
```

Atau unduh binary sesuai arsitektur dari halaman [GitHub Releases](https://github.com/faisalfa123/bumiayu-hall/releases):
- `bumiayu-hall-linux-arm64` (Odroid C2 / STB HG680P ARM64)
- `bumiayu-hall-linux-amd64` (Linux x64)
- `bumiayu-hall-windows-amd64.exe` (Windows x64)

Jalankan langsung:
```bash
chmod +x bumiayu-hall-linux-arm64
./bumiayu-hall-linux-arm64
```
Server akan otomatis membuat `config.yaml` dan `secrets.json` di direktori kerja serta berjalan di `http://0.0.0.0:1001` (atau port kosong berikutnya).

### 2. Build dari Source
Pastikan **Rust** dan **Node.js** sudah terinstall:
```bash
# 1. Build Frontend
cd frontend
npm install
npm run build
cd ..

# 2. Build Rust Single Binary (frontend otomatis ter-embed)
cargo build --release
./target/release/bumiayu-hall
```

---

## 🔧 Kustomisasi
- **Tampilan & Mode Ringan:** Buka tab **Pengaturan → Preferensi Tampilan** untuk beralih antara Mode Gelap/Terang, Mode Ringan (~2 GB RAM), profil, atau mengulang tutorial.
- **Menambah Aplikasi & Subdomain Proxy:** Buka **Pengaturan → Kelola Webapps** untuk menambah/menyinkronkan aplikasi, lalu gunakan **Reverse Proxy & Subdomain** untuk menyalin konfigurasi `Caddyfile` atau `nginx.conf`.
- **Panel Administrator:** Buka kunci di bagian **Akses Administrator** (sandi default awal: `admin123`) untuk mengatur Mastermind v2, editor `config.yaml`, dan keamanan sandi.
