# Panduan Penggunaan & Troubleshooting Asisten Chat AI (`docs/AI_GUIDE.md`)

Panduan ini menjelaskan cara kerja integrasi AI pada **Bumiayu Hall**, langkah menghubungkan `9router-go` (maupun alternatif gratis tanpa router), cara membaca status koneksi, serta solusi bila API key sudah dimasukkan tetapi chat masih menampilkan status belum terhubung.

## 1. Gambaran Cara Kerja (2 Lapisan: `9router-go` dan Bumiayu Hall)

Integrasi AI di Bumiayu Hall memakai arsitektur dua lapisan yang terpisah:

```mermaid
flowchart LR
    User["Pengguna (Chat Home)"]
    Hall["Bumiayu Hall (:1001)\nGuardrail Rp0 + Sensor Zero-ID"]
    Router["9router-go (:20130/v1)\nGateway Lokal"]
    Provider["Provider Gratis\n(Groq / Gemini Free / OpenRouter :free / iFlow)"]

    User --> Hall
    Hall -->|"POST /v1/chat/completions\nBearer API Key 9router"| Router
    Router -->|"Akun & API Key Provider"| Provider
```

**Penting:** `9router-go` hanyalah **jembatan lokal** (bukan penyedia model AI itu sendiri). Karena itu, membuat dan menempelkan API key milik `9router-go` ke Bumiayu Hall **belum cukup** apabila di dalam dashboard `9router-go` Anda belum menghubungkan minimal satu provider gratis. Tanpa provider tersebut, daftar `/v1/models` akan kosong dan chat tidak dapat menerima jawaban.

Selain itu, kode model bawaan Bumiayu Hall (`free/auto`) bekerja dengan cara mengambil daftar model nyata dari `GET /v1/models` milik `9router-go` (mulai v2.2.02). Pada versi sebelumnya (v2.2.01), kode `free/auto` dikirim mentah ke `9router-go` sehingga sering ditolak HTTP `400`/`404` karena `9router-go` mengharapkan format `provider/model` atau nama combo.

## 2. Langkah Setup dari Awal sampai Chat Menjawab (5 Langkah)

### Langkah 1: Pastikan service `9router-go` aktif dan bisa dibuka
Masuk ke terminal SSH server dan cek status service:
```bash
sudo systemctl status bumiayu-9router.service
```
Jika belum berjalan, jalankan:
```bash
sudo systemctl start bumiayu-9router.service
```
- Jika Anda membuka dashboard dari komputer yang sama, alamatnya adalah `http://127.0.0.1:20130`.
- Jika Anda membuka dashboard dari HP lewat jaringan LAN atau Tailscale, buka **Bumiayu Hall > Pengaturan > Akses Administrator > Bridge & AI**, pilih mode **Tailscale / LAN**, lalu tekan **Terapkan Binding & Restart Router**. Alamat dashboard menjadi `http://<IP-TAILSCALE-ATAU-LAN>:20130`.
- Jika Anda memakai mode **Publik Domain**, alamat dashboard menjadi `https://9router.<domain-anda>`.

### Langkah 2: Login dashboard `9router-go` dan hubungkan minimal 1 provider gratis
1. Buka URL dashboard `9router-go` di browser.
2. Login pertama kali menggunakan sandi default `123456`, lalu segera ganti sandi di pengaturan keamanan `9router-go`.
3. Masuk ke menu provider dan hubungkan **minimal satu provider tier gratis**, misalnya:
   - **Groq** (tier gratis API key)
   - **Google Gemini** (tier gratis API key)
   - **OpenRouter** (pilih model berakhiran `:free`)
   - **iFlow** atau provider gratis lain yang tersedia di `9router-go`
4. Opsional: buat **Combo** (daftar urutan model fallback gratis) di dashboard `9router-go` bila Anda menghubungkan lebih dari satu provider.

### Langkah 3: Buat API key gateway di `9router-go`
1. Di dalam dashboard `9router-go`, buka menu **API Keys**.
2. Buat satu API key baru khusus untuk Bumiayu Hall dan salin nilainya.
3. Simpan API key tersebut dengan aman (jangan bagikan di chat publik atau log).

### Langkah 4: Isi endpoint dan API key di Bumiayu Hall
1. Buka **Bumiayu Hall > Pengaturan > Akses Administrator**.
2. Klik **Buka Kunci** (sandi default awal: `admin123`).
3. Masuk ke sub-tab **Bridge & AI** pada panel **Kontrol Asisten, Bridge & Dependensi**.
4. Pastikan:
   - Kotak **Aktifkan Asisten Chat AI** dicentang.
   - **Engine AI** diset ke `9router-go (rekomendasi ARM64, port 20130)` (atau `9routerx` port `20128`).
   - **Alamat Endpoint AI** berisi `http://127.0.0.1:20130/v1` (mulai v2.2.02, URL tanpa `/v1` otomatis dinormalisasi ke `/v1`).
   - Tempel API key gateway dari Langkah 3 ke kolom **API Key Gateway**.
5. Klik **Simpan Pengaturan AI**. (Menyimpan pengaturan pada v2.2.02 sekaligus mereset cooldown error sementara seluruh model.)

### Langkah 5: Uji koneksi dan pilih model
1. Klik **Uji Koneksi Endpoint**.
2. Pastikan keempat lampu diagnostik berubah menjadi hijau (lihat tabel di Bagian 3) dan muncul minimal 1 chip di bawah label **Model Terdeteksi di Gateway**.
3. Anda bisa membiarkan model utama memakai `free/auto` (otomatis memilih combo/model pertama yang muncul di `/v1/models`), **atau** ketuk salah satu chip model terdeteksi untuk langsung menetapkannya sebagai `model_id` utama.
4. Kembali ke tab **Home**, ketuk kolom pencarian untuk membuka **Asisten Bumiayu Hall**, lalu kirim sapaan singkat seperti `halo`.

## 3. Cara Membaca Status Koneksi (Sudah Konek vs Belum Konek)

### A. Status di Layar Chat Pengguna Biasa (White-Label)
Pengguna biasa sengaja tidak diperlihatkan nama `9router-go`, provider, atau kode model agar antarmuka tetap bersih:

| Status di Header Chat | Arti |
| --- | --- |
| `Siap` (titik hijau) | Gateway terjangkau, API key diterima, dan minimal 1 model gratis siap dipakai (atau cadangan direct gratis aktif). |
| `Belum Terhubung` (titik oranye) | Gateway belum terjangkau, API key ditolak, `/v1/models` masih kosong, atau model sedang error/cooldown. Pintasan aplikasi lokal tetap berjalan 0 token. |
| `Batas Kuota` (titik oranye) | Seluruh model gratis mencapai ambang kuota aman atau terkena rate limit sementara (`429`). Tidak ada biaya yang dikenakan. |
| `Belum Aktif` (titik oranye) | Tidak ada model gratis yang diaktifkan di daftar fallback Admin. |
| `Nonaktif` (titik oranye) | Asisten Chat AI dimatikan oleh Admin. |

### B. Checklist Diagnostik 4 Lampu di Web UI Admin (`Bridge & AI`)

| Lampu Diagnostik | Jika Hijau (Siap) | Jika Oranye / Merah (Perlu Tindakan) |
| --- | --- | --- |
| `1. Gateway & Service` | Port gateway merespons HTTP dan service `systemd` aktif. | `Belum Terjangkau`: jalankan `bumiayu-9router.service` atau periksa host/port. |
| `2. API Key Gateway` | respons `/v1/models` berada di rentang HTTP `200` sampai `299`. | `Ditolak (401/403)`: API key kosong atau salah salin dari dashboard `9router-go`. |
| `3. Model di Gateway` | Ditemukan minimal 1 model di `/v1/models`. | `0 model`: API key valid, tetapi belum ada provider gratis yang dihubungkan di dashboard `9router-go`. |
| `4. Status Chat AI` | Fitur aktif dan tidak ada error/cooldown yang menghambat. | `Cooldown / Periksa Error`: cek teks `Error terakhir:` pada kartu model di bagian **Urutan Fallback Model Gratis**, lalu perbaiki dan klik **Reset Cooldown**. |

### C. Cek Cepat via Terminal TUI (SSH)
Jalankan perintah berikut di server:
```bash
bumiayu-hall-tui
```
(atau `bumiayu-hall tui --db /etc/bumiayu-hall/hall.db`). Di dalam TUI, Anda dapat:
- Melihat sinkronisasi pengaturan yang sama dengan Web UI (`hall.db`).
- Menekan `c` untuk mengaktifkan atau menonaktifkan Chat AI.
- Menekan `b` untuk berpindah mode binding (`local`, `tailscale`, `publish`).
- Menekan `1` untuk ubah URL gateway, `2` untuk ubah API key gateway, `t` untuk aktif/nonaktif model, dan `r` untuk menyegarkan status.

## 4. Troubleshooting: Sudah Masukkan API Key 9router Tapi Chat Masih Belum Terhubung

| Gejala | Penyebab Umum | Solusi Cepat |
| --- | --- | --- |
| Uji Koneksi menampilkan `0 model` atau `daftar /v1/models masih kosong` | API key `9router-go` sudah benar, tetapi belum ada provider gratis yang dihubungkan di dashboard `9router-go`. | Buka dashboard `9router-go`, sambungkan minimal 1 provider gratis (Groq/Gemini/OpenRouter `:free`), lalu klik **Uji Koneksi Endpoint** ulang. |
| Error terakhir: `HTTP 400` atau `HTTP 404: model not found` | Pada v2.2.01, `model_id` default `free/auto` dikirim mentah ke `9router-go`, atau kode model salah ketik. | Update ke **v2.2.02**, atau pada v2.2.01 ganti `model_id` model utama menjadi persis seperti `data[].id` dari `/v1/models` (mis. `groq/llama-3.1-8b-instant`). |
| Uji Koneksi menampilkan `HTTP 401` / `403` | API key belum disimpan, salah salin (termasuk tersalin karakter sensor `•`), atau ada dua database SQLite `9router-go` terpisah (`/var/lib/9router` vs `/var/lib/9router-go`). | Pastikan service `9router-go` memakai `DATA_DIR=/var/lib/9router` (default baru mulai v2.2.03 di `catalog.json` dan `deploy/install.sh`), klik ikon mata untuk memeriksa key asli tanpa karakter `•`, klik **Simpan Pengaturan AI**, lalu uji ulang. |
| Uji Koneksi menampilkan `Endpoint belum terjangkau` | Service `bumiayu-9router.service` mati, atau alamat endpoint salah port (`20130` vs `20128`). | Periksa dengan `sudo systemctl status bumiayu-9router.service` (atau `bumiayu-9routerx.service` untuk port `20128`). |
| Uji Koneksi menampilkan `HTTP 404` pada `/models` | Alamat endpoint lupa memakai akhiran `/v1`. | Gunakan `http://127.0.0.1:20130/v1` (atau `v2.2.02` yang otomatis menambahkan `/v1`). |
| Konfigurasi sudah benar tetapi masih gagal selama beberapa detik | Model masuk masa cooldown akibat error percobaan sebelumnya. | Klik tombol **Reset Cooldown** di bagian **Urutan Fallback Model Gratis** (atau klik **Simpan Pengaturan AI** di v2.2.02). |

Perintah diagnostik cepat lewat SSH (ganti `<API_KEY_ANDA>` dengan API key dari dashboard `9router-go`):
```bash
# 1. Pastikan service aktif
sudo systemctl status bumiayu-9router.service --no-pager

# 2. Lihat apakah /v1/models mengembalikan daftar model
curl -sS -H "Authorization: Bearer <API_KEY_ANDA>" http://127.0.0.1:20130/v1/models

# 3. Lihat apakah API key diterima tanpa Bearer error
curl -sS -o /dev/null -w "HTTP %{http_code}\n" -H "Authorization: Bearer <API_KEY_ANDA>" http://127.0.0.1:20130/v1/models
```
Jika langkah 2 menampilkan `"data":[]`, berarti API key sudah benar tetapi **belum ada provider gratis terhubung** di dalam dashboard `9router-go`.

## 5. Alternatif Tanpa `9router-go` (Direct OpenAI-Compatible Gratis)

Jika Anda tidak ingin memakai `9router-go`, Bumiayu Hall tetap mendukung koneksi langsung ke provider gratis OpenAI-compatible (tetap dikunci `tier: "free"`):

1. Buka **Pengaturan > Akses Administrator > Bridge & AI**.
2. Centang **Aktifkan Mode Hybrid (cadangan langsung ke provider gratis jika router lokal offline)**.
3. Pada **Engine AI**, Anda bisa memilih `Manual OpenAI-compatible (Groq / OpenRouter / Gemini)` atau `Ollama lokal`.
4. Di bagian **Tambah Model Gratis Baru**, pilih jalur routing `Direct OpenAI-compatible (Gratis)`:
   - **Contoh Groq (tier gratis):**
     - Base URL: `https://api.groq.com/openai/v1`
     - Kode model: `llama-3.1-8b-instant`
     - Provider: `groq-free`
     - API Key: API key Groq Anda (disimpan terenkripsi lokal)
   - **Contoh OpenRouter (`:free`):**
     - Base URL: `https://openrouter.ai/api/v1`
     - Kode model: `meta-llama/llama-3.2-3b-instruct:free`
     - Provider: `openrouter-free`
     - API Key: API key OpenRouter Anda
   - **Contoh Ollama lokal (di PC/server LAN dengan RAM cukup):**
     - Base URL: `http://<IP-OLLAMA>:11434/v1`
     - Kode model: nama model lokal yang sudah di-`ollama pull` (mis. `llama3.2:3b`)
     - API Key: isi teks dummy (mis. `ollama`) bila form meminta non-kosong.
5. Nonaktifkan baris `Router Lokal Gratis #1` jika tidak dipakai, klik **Simpan Pengaturan AI**, lalu coba chat dari **Home**.

## 6. Cara Menggunakan Fitur Chat AI Sehari-hari

Satu kolom chat di halaman **Home** memiliki 3 fungsi otomatis tanpa perlu mengganti mode:

1. **Buka Aplikasi Instan (0 Token AI):**
   Ketik nama aplikasi terdaftar seperti `senandung`, `bugar`, atau `dompetmungil`. Server mendeteksi secara lokal tanpa memanggil AI, lalu menampilkan kartu bergambar untuk menyalakan layanan otomatis (bila sedang mati) dan membukanya di dalam Mode Kantor.
2. **Catat Lintas Aplikasi (Human-in-the-Loop & Hybrid Seamless, v2.2.03):**
   Tulis cerita singkat seperti `Pagi ini saya sarapan mie chili oil 1 porsi dan minum air putih` atau `Tadi lari pagi 5 km 30 menit lalu beli sarapan bubur 18rb`. Bumiayu Hall menyiapkan **Kartu Verifikasi** terpisah (`Bugar` dan `DompetMungil`) lengkap dengan estimasi nutrisi AI (ditandai `Estimasi AI (bisa diedit)`) dan default `250 ml` untuk air putih tanpa volume.
   - Jika **belum ada** draft `PENDING`, chat **selalu** menampilkan Kartu Verifikasi terlebih dahulu (termasuk bila Anda langsung menulis `"masukkan ke bugar"`). Guardrail anti-halusinasi mencegah AI mengklaim data sudah tersimpan sebelum backend benar-benar menerima respons HTTP `2xx`.
   - Setelah Kartu Verifikasi `PENDING` muncul, Anda dapat mengklik tombol **Konfirmasi & Simpan** (1 klik tanpa login ulang bila token Bridge v1 aktif) **atau** membalas persetujuan di chat seperti `"okey masukkan ya ke bugar yah"` / `"ya simpan"`. Setelah tersimpan, klik **Lihat di Bugar** atau **Lihat di DompetMungil** untuk membuka dan memuat ulang iframe aplikasi.
3. **Konsultasi Kesehatan Terjaga (Zero-ID + RAG FTS5):**
   Pertanyaan kesehatan diproses dengan sensor lokal PII (`[USER]`, `[TELP_1]`, `[EMAIL_1]`, `[ID_1]`, `[ALAMAT_1]`) sebelum dikirim keluar, disertai referensi kamus kesehatan SQLite FTS5, pencarian web ketat khusus 6 domain medis whitelist (`kemkes.go.id`, `who.int`, `cdc.gov`, `nhs.uk`, `mayoclinic.org`, `medlineplus.gov`), detektor tanda bahaya darurat (119 / IGD), dan disclaimer edukasi medis.

## 7. Menghubungkan Bridge Master Bugar & DompetMungil (1 Token per Aplikasi, v2.2.04)

Mulai **v2.2.04** (berpasangan dengan **Bugar `v0.1.9+`** dan **DompetMungil `V04.04.003+`**), Admin **tidak lagi perlu** membuat token Bridge terpisah untuk setiap akun keluarga. Cukup **1 Master Bridge Token** per aplikasi yang dibuat lewat CLI terminal server:

### Langkah 1: Siapkan Admin Aplikasi & Master Bridge Token di Terminal Server
Pastikan **Bugar (`v0.1.9+`)** dan **DompetMungil (`V04.04.003+`)** sudah diperbarui melalui tab **Katalog** Bumiayu Hall terlebih dahulu (sekaligus memasang wrapper CLI `/usr/local/bin/bugar` dan `/usr/local/bin/dompetmungil` pada v2.2.05+).

**Bugar (`v0.1.9+`):**
```bash
# Buat akun Admin Aplikasi mandiri (terpisah dari akun pribadi, tanpa hak root/server)
sudo bugar --setup-admin

# Opsional: atur batas maksimal lencana Admin Aplikasi (default 3, khusus CLI)
sudo bugar --set-max-app-admins 3

# Buat 1 Master Bridge Token (scope read, write, admin; hanya tampil sekali)
sudo bugar --bridge-master-create "Bumiayu Hall"
```

**DompetMungil (`V04.04.003+`):**
```bash
# Buat akun Admin Aplikasi mandiri (terpisah dari akun keuangan pribadi)
sudo dompetmungil -setup-admin

# Opsional: atur batas maksimal lencana Admin Aplikasi (default 3, khusus CLI)
sudo dompetmungil -set-max-app-admins 3

# Buat 1 Master Bridge Token (scope read, write, admin; hanya tampil sekali)
sudo dompetmungil -bridge-master-create "Bumiayu Hall"
```

Jika wrapper `/usr/local/bin/<slug>` belum tersedia atau tertimpa binary lama, panggil binary langsung beserta direktori datanya:
```bash
sudo BUGAR_DB_PATH=/var/lib/bugar/bugar.db BUGAR_HDD_DIR=/mnt/hdd1/bugar /opt/bumiayu-apps/bugar/bugar --setup-admin
sudo DATA_DIR=/var/lib/dompetmungil /opt/bumiayu-apps/dompetmungil/dompetmungil -setup-admin
```

### Langkah 2: Tempel Master Token di Bumiayu Hall Admin
1. Buka **Bumiayu Hall > Pengaturan > Akses Administrator > Bridge & AI > Koneksi Bridge Master (1 Token per Aplikasi)**.
2. Tempel token `bhb_...` masing-masing pada kolom **Bugar** dan **DompetMungil** (tersimpan terenkripsi `ChaCha20Poly1305` di `hall.db`).
3. Tekan **Simpan Token**, lalu **Uji Koneksi** hingga status berubah menjadi **Terhubung** dan menampilkan jumlah akun terdaftar.

### Langkah 3: Login Sekali per Perangkat di Chat AI (Lazy 1-Step Login)
1. Saat pengguna membuka **Asisten Bumiayu Hall** sebelum login, header dan Kartu Verifikasi menampilkan peringatan jelas bahwa catatan **belum tersimpan ke database**.
2. Ketika pengguna menekan **Konfirmasi & Simpan** (atau membalas `"ya simpan"` di chat), **Lazy 1-Step Login Modal** terbuka otomatis. Pengguna dapat memilih nama dari daftar akun terdaftar atau mengetik username manual, mengisi password, lalu menekan **Login & Simpan**.
3. Perangkat otomatis ditautkan dengan token sesi `bhd_...` (disimpan sebagai hash SHA-256 selama 30 hari) dan catatan tertunda langsung dikirim ke akun tersebut. Pengguna yang belum punya akun dapat menekan tombol cepat **Buka Bugar (Daftar Akun)** atau **Buka DompetMungil (Daftar Akun)**.

### Langkah 4: Multi-Perangkat & Pencabutan Sesi
- Jika satu akun dipakai di lebih dari satu perangkat, header chat menampilkan badge **Aktif di N perangkat**.
- Ketuk **Akun & Perangkat** untuk mengganti akun, memilih **Dompet Default Transaksi** DompetMungil, memutus tautan aplikasi, atau memutuskan perangkat lain milik akun yang sama secara mandiri.
- Admin juga dapat memantau dan mencabut seluruh perangkat aktif dari **Pengaturan > Akses Administrator > Bridge & AI > Perangkat Tertaut**.
- Token Master tidak dapat dibuat lewat Web UI maupun dicabut oleh akun biasa (hanya oleh Admin Aplikasi mandiri atau akun pribadi berlencana Admin).

### Mode Cadangan (Legacy)
- Apabila belum ada Master Bridge Token yang dipasang di `bridge_master_config`, Bumiayu Hall tetap mendukung alur lama (`bridge_profiles` atau PIN/login sekali pakai saat konfirmasi).

Catatan keamanan biaya: **Hard Free-Only Lock (Rp0)** selalu aktif. Model berbayar ditolak di level konfigurasi, database SQLite, dan sebelum request dikirim. Jika seluruh model gratis habis kuota atau error, chat berhenti dengan pesan ramah tanpa biaya apa pun.
