# Bumiayu Hall

**Bumiayu Hall v2** adalah control plane ringan, manajer aplikasi mandiri, dan wadah **Kantor Keep-Alive** berbasis **Rust (Axum)** dan **React + TypeScript + Tailwind CSS**. Dirancang untuk perangkat ARM64 berdaya rendah seperti **Odroid C2** atau **STB HG680P (DietPi)**, serta tetap dapat berjalan aman di Linux non-systemd maupun Windows.

Bumiayu Hall tidak membundel binary aplikasi lain ke dalam dirinya. Aplikasi resmi (**Senandung**, **Bugar**, dan **DompetMungil**) maupun aplikasi custom dipasang dari katalog manifest GitHub Releases ke `/opt/bumiayu-apps/<slug>`, dikelola sebagai service `systemd` terpisah, dirutekan ulang lewat reverse proxy subdomain atau direct port, dan dapat dijalankan berdampingan di wadah iframe persisten agar tetap hidup saat di-minimize.

Untuk detail diagram sistem, flowchart instalasi/rollback, struktur direktori, dan kontrak API, baca [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Untuk standar visual, warna, dan aksesibilitas, baca [DESIGN.md](DESIGN.md).

## Fitur Utama v2.0.00

1. **Katalog Hybrid & Standalone App Manager (Tab Katalog)**
   - Katalog bawaan tertanam (`catalog.json`) berisi **Senandung** (port `8989`), **Bugar** (port `8080`, khusus ARM64), dan **DompetMungil** (port `1100`), ditambah sinkronisasi online dan form tambah aplikasi custom.
   - Mengelola instalasi, pembaruan, kontrol `start`/`stop`/`restart`, serta pencopotan langsung via `systemd`. Integrasi Mastermind v2 tetap tersedia sebagai opsi legacy di Pengaturan.
   - Mendeteksi instalasi lama (`senandung.service`, `bugar.service`, `dompetmungil.service`) tanpa menimpa data di `/var/lib/<slug>` maupun `/mnt/hdd1/<slug>`.
   - Menampilkan progres instalasi/update secara real-time via SSE (`event: job`), pemeriksaan dependensi opsional (`yt-dlp`, `ffmpeg`), serta fitur Cek & Self-Update Bumiayu Hall.
2. **Keamanan Update & Uninstall**
   - Verifikasi SHA-256 opsional jika `checksums.txt` tersedia (membatalkan jika hash tidak cocok; memberi peringatan jika checksum tidak tersedia).
   - Cadangan binary lama (`.bak`), health-check HTTP/TCP hingga 15 detik, dan rollback otomatis jika versi baru gagal menyala.
   - Uninstall secara default hanya menghapus service, binary, dan tile launcher; data `/var/lib/<slug>` dan `/mnt/hdd1/<slug>` tetap aman kecuali admin mengetik ulang slug pada konfirmasi ganda.
   - Semua endpoint mutasi sistem dikunci menggunakan `X-Admin-Token` (Argon2).
3. **Mode Kantor Keep-Alive & Mini-Dock**
   - Membuka aplikasi di dalam wadah iframe persisten sehingga audio, WebSocket, dan state aplikasi (seperti Senandung Room Play) tetap berjalan saat pengguna kembali ke Hall atau membuka aplikasi lain.
   - Mini-Dock di atas navigasi bawah memudahkan pindah 1 ketukan dan penutupan aplikasi aktif untuk menghemat RAM browser (batas maksimal 3 aplikasi di mode normal, 2 di Mode Ringan).
   - Menyertakan deteksi mixed content HTTPS ke HTTP dan tombol cepat **Tab Baru** di setiap kartu maupun bar ruang kerja.
4. **Reroute Subdomain Reverse Proxy & Direct Port**
   - Auto-port pintar (memakai port default aplikasi atau menggeser `+1` jika bentrok) dan pendaftaran Tile otomatis di `config.yaml`.
   - Generator dan tombol **Terapkan & Reload Proxy** (`Caddyfile` / `nginx.conf`) yang otomatis menyertakan header `Content-Security-Policy: frame-ancestors 'self' <scheme>://hall.<domain>` agar embed Mode Kantor berjalan mulus.
5. **Telemetri Server Nyata & Topologi Rute (Tab Performa)**
   - Memantau CPU, suhu termal, RAM, partisi penyimpanan, uptime, load average, proses teratas, grafik histori `15m / 1j / 24j`, serta ringkasan **Alur Rute & Topologi Jaringan** tiap aplikasi.
6. **Mode Aman Non-Systemd**
   - Saat dijalankan di Windows atau Linux tanpa `systemd`/non-root, Bumiayu Hall otomatis masuk mode `safe_readonly` (Launcher, Mode Kantor, Katalog baca saja, dan preview Proxy tetap berfungsi tanpa error).

## Skema Versi `A.B.CC`

Sumber versi utama tercatat pada [VERSION](VERSION) dan disinkronkan dalam format SemVer di [Cargo.toml](Cargo.toml):
- **`A` (Major / Stable):** Rilis stabil besar atau perubahan arsitektur (contoh: `1.0.00` arsip di branch `v1-stable`, `2.0.00` rilis saat ini).
- **`B` (Beta / Feature):** Penambahan fitur dalam siklus rilis berjalan.
- **`CC` (Canary / Bugfix):** Perbaikan bug cepat atau penyesuaian minor.

## Aturan Kontribusi & Dokumentasi Proyek

Repositori ini memberlakukan aturan wajib pada [AGENTS.md](AGENTS.md) dan [GEMINI.md](GEMINI.md):
- Setiap perubahan fitur, bugfix, atau konfigurasi wajib memperbarui [CHANGELOG.md](CHANGELOG.md).
- Setiap perubahan fitur utama, instalasi, API, atau arsitektur wajib memperbarui [README.md](README.md) dan [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- Perubahan antarmuka wajib mengikuti [DESIGN.md](DESIGN.md) serta standar aksesibilitas WCAG AA dan `antislop`.

## Cara Menjalankan

### 1. Instalasi Otomatis di Linux / Odroid C2 / STB HG680P (`systemd`)
Script installer memasang Bumiayu Hall sekaligus menawarkan menu pilihan aplikasi katalog (**Senandung**, **Bugar**, **DompetMungil**):
```bash
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash
```
Untuk melewati menu aplikasi katalog (hanya memasang/memperbarui Bumiayu Hall):
```bash
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/install.sh | bash -s -- --skip-apps
```

Untuk tetap memakai **v1.0.00 (arsip)**, gunakan branch `v1-stable`:
```bash
curl -fsSL https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/v1-stable/deploy/install.sh | bash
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
- **Reverse Proxy & Mode Kantor:** Buka **Pengaturan > Reverse Proxy & Subdomain**, aktifkan domain (atau preset `sslip.io`), simpan, lalu gunakan **Terapkan & Reload Proxy** atau salin `Caddyfile`/`nginx.conf` yang sudah menyertakan header `frame-ancestors`.
