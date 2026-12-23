# Aturan Proyek Bumiayu Hall (AGENTS.md)

Dokumen ini berisi aturan kerja wajib untuk setiap agen AI maupun kontributor yang mengubah repositori `bumiayu-hall`.

## 1. Wajib Memperbarui `CHANGELOG.md`
- Setiap perubahan fitur, perbaikan bug, perubahan arsitektur, atau perubahan konfigurasi wajib menambahkan atau memperbarui catatan pada `CHANGELOG.md`.
- Tulis perubahan secara jujur dan spesifik (apa yang diubah, modul/berkas utama yang terdampak, dan implikasi kompatibilitas bila ada).
- Jangan pernah menaikkan nomor versi di `VERSION` tanpa menambahkan bagian versi yang sesuai di `CHANGELOG.md`.

## 2. Wajib Memperbarui `README.md` dan `docs/ARCHITECTURE.md`
- Setiap kali fitur utama, alur instalasi, skema konfigurasi, endpoint API, atau struktur navigasi berubah, perbarui `README.md` agar selalu sesuai dengan perilaku kode terkini.
- Untuk perubahan arsitektur sistem, aliran data, keamanan, atau struktur direktori runtime (terutama mulai v2+), perbarui juga `docs/ARCHITECTURE.md`.

## 3. Skema Versi `A.B.CC`
- Sumber versi utama adalah berkas `VERSION` dengan format `A.B.CC`:
  - `A` (Major / Stable): Rilis stabil penuh atau perubahan arsitektur besar.
  - `B` (Beta / Feature): Penambahan beberapa fitur baru dalam siklus rilis berjalan.
  - `CC` (Canary / Bugfix): Perbaikan bug cepat atau penyesuaian minor.
- Sinkronkan versi di `Cargo.toml` dalam format SemVer yang selaras (`A.B.C`, misalnya `1.0.00` di `VERSION` dan `1.0.0` di `Cargo.toml`).

## 4. Standar Antarmuka dan Aksesibilitas (`DESIGN.md` + `antislop`)
- Untuk setiap perubahan UI (khususnya v2+), patuhi token warna, tipografi, radius, dan aturan visual pada `DESIGN.md`.
- Hindari karakter em dash (`\u2014`) dan double-hyphen ber-spasi pada teks antarmuka, dokumentasi, maupun catatan rilis. Gunakan koma, titik, titik dua, atau tanda kurung.
- Hindari emoji dekoratif pada judul, tombol, atau label UI, serta hindari klaim/angka tanpa sumber nyata.
- Pastikan kontras warna memenuhi WCAG AA (minimal 4.5:1 untuk teks normal, 3:1 untuk teks besar dan batas kontrol interaktif).
- Pastikan seluruh kontrol dapat diakses lewat keyboard (`Tab`, `Enter`, `Space`, `Escape`), memiliki fokus terlihat, ukuran tap target minimal 44px pada mobile, serta state loading, empty, dan error yang jelas.

## 5. Keamanan Data dan Rahasia
- Jangan pernah menghapus data pengguna (`/var/lib/<slug>` maupun `/mnt/hdd1/<slug>`) secara default pada proses uninstall. Penghapusan `/var/lib/<slug>` hanya boleh dilakukan bila admin memberikan konfirmasi ganda eksplisit.
- Kunci semua endpoint mutasi sistem (install, update, uninstall, kontrol service, edit YAML, reload proxy, self-update) di balik autentikasi `X-Admin-Token` (Argon2).
- Validasi ketat input slug, nama paket dependensi (allowlist), serta jangan pernah mencetak token, sandi, atau kredensial ke log maupun antarmuka pengguna.
