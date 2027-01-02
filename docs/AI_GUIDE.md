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

## 7. Menghubungkan Bridge API v1 Bugar & DompetMungil (Multi-Profil Anti Salah Akun, v2.2.03)

Mulai **v2.2.03**, Bumiayu Hall mendukung token **Bridge API v1 (`bhb_...`)** resmi dari **Bugar (`v0.1.7+`)** dan **DompetMungil (`V04.04.001+`)** dengan pemisahan profil agar beberapa akun dalam satu keluarga tidak saling tertimpa:

1. **Buat Token Bridge di Aplikasi Target:**
   - **Bugar**: buka menu **Pengaturan > Bridge API (Bumiayu Hall)**, buat token dengan scope `read` dan `write`, lalu salin nilai `bhb_...` (hanya ditampilkan sekali).
   - **DompetMungil**: buka menu **Pengaturan > Bridge API (Bumiayu Hall)**, buat token dengan scope `read` dan `write`, lalu salin nilai `bhb_...` (hanya ditampilkan sekali).
2. **Daftarkan Profil di Bumiayu Hall:**
   - Buka **Pengaturan > Akses Administrator > Bridge & AI > Profil Bridge Multi-Akun (Anti Salah Akun)**.
   - Isi **ID Profil** (mis. `faisal`), **Nama Profil**, **PIN Profil Opsional** (Argon2, disarankan bila perangkat dipakai bersama), tempel **Token Bridge Bugar** dan **Token Bridge DompetMungil** (tersimpan terenkripsi dengan `ChaCha20Poly1305` di `hall.db`, tidak pernah dikirim balik ke browser), lalu tekan **Simpan Profil**.
   - Anda juga dapat mengisi **Label Akun** manual bila versi aplikasi target belum mengembalikan nama akun otomatis pada `/api/bridge/v1/health`.
3. **Uji Koneksi & Pilih Dompet Default:**
   - Tekan **Uji Bridge** pada kartu profil. Sistem memeriksa `GET /api/bridge/v1/health` beserta scope, serta mengambil daftar dompet dan kategori DompetMungil (bila memiliki scope `read`).
   - Edit profil dan pilih **Dompet Default DompetMungil** bila ingin transaksi diarahkan ke dompet tertentu secara default.
4. **Pilih Profil Aktif di Layar Chat AI:**
   - Header **Asisten Bumiayu Hall** menampilkan dropdown **Profil Bridge Aktif** beserta tombol **Buka PIN** bila profil dikunci. Setiap draft yang dibuat mengunci `profile_id` dan menolak konfirmasi lintas profil (`HTTP 409`).
   - Nama profil dan label akun juga otomatis disensor oleh **Zero-ID** menjadi `[USER]` sebelum pesan dikirim ke AI.
   - Saat Anda menanyakan ringkasan kalori/latihan hari ini atau saldo/pengeluaran bulan ini, backend mengambil ringkasan **baca saja (Zero-ID)** dari `/api/bridge/v1/summary` bila token memiliki scope `read`.
5. **Mode Cadangan (Legacy):**
   - Jika profil belum memiliki token `bhb_...`, konfirmasi draft tetap berjalan dengan meminta PIN Bugar atau login DompetMungil sekali pakai (tidak disimpan di server).

Catatan keamanan biaya: **Hard Free-Only Lock (Rp0)** selalu aktif. Model berbayar ditolak di level konfigurasi, database SQLite, dan sebelum request dikirim. Jika seluruh model gratis habis kuota atau error, chat berhenti dengan pesan ramah tanpa biaya apa pun.
