# Design System Bumiayu Hall v2 (`DESIGN.md`)

Dokumen ini menjadi acuan identitas visual dan aksesibilitas untuk antarmuka Bumiayu Hall v2.

## Design Read & Dials
> Reading this as: self-hosted home-server workspace and app manager for personal/family SBC users, in a cel-shaded Botanical Anime dual-mode (daylight sage / night forest) style, dial **ENERGY 2 / RHYTHM 2 / MOTION 2**.

- **ENERGY 2 (Balanced):** Ramah dan berkarakter melalui ilustrasi ruang kerja siang/malam dan kartu berpinggir tegas (`cel-card`), tanpa ornamentasi berlebihan.
- **RHYTHM 2 (Balanced):** Komposisi tiap tab berbeda mengikuti tugas utamanya (Home fokus peluncuran cepat dan telemetri ringkas, Katalog fokus daftar manajemen paket dan progres, Performa fokus grafik dan topologi rute, Pengaturan fokus konfigurasi bertahap).
- **MOTION 2 (iOS Spring):** Transisi terarah dan mulus merespons aksi pengguna menggunakan kurva `cubic-bezier(0.32, 0.72, 0, 1)` (buka dan tutup `ChatOverlay`, perpindahan tab/sub-tab, masuk ruang kerja `OfficeWorkspace`, munculnya `ActiveAppsDock`, dialog, dan tekan `.ios-tap`). Tidak ada animasi loop tanpa henti, dan seluruh gerak dimatikan otomatis pada `prefers-reduced-motion` serta `lite-mode`.

## Palet Warna (Dual-Mode)

Maksimal 3 warna inti + 1 aksen utama sesuai prinsip R-29.

### Mode Siang (Light: Daylight Sage)
| Peran | Token | Hex | Catatan |
|---|---|---|---|
| Latar utama (matte) | `light-surface` | `#F4FBF4` | Bersih tanpa pola titik |
| Permukaan kartu rendah | `light-surface-container-low` | `#EFF5EF` | Kartu utama dan panel |
| Permukaan kartu sedang | `light-surface-container` | `#E9F0E9` | Wadah kontrol dan input |
| Permukaan kartu tinggi | `light-surface-container-high` | `#DDE4DE` | Track progress dan pemisah |
| Teks utama | `light-on-surface` | `#161D19` | Kontras tinggi |
| Teks pendukung | `light-on-surface-variant` | `#3F4945` | Label dan metadata |
| Aksen utama (Primary) | `light-primary` | `#076453` | CTA utama, fokus, indikator aktif/live |
| Teks di atas Primary | `light-on-primary` | `#FFFFFF` | Kontras tombol utama |
| Warna sekunder | `light-secondary` | `#056687` | Indikator jaringan & RAM |
| Warna status hangat (Tertiary) | `light-tertiary` | `#874800` | Peringatan, suhu tinggi, badge update |
| Bahaya / Hapus permanen | `light-danger` | `#B3261E` | Khusus aksi destruktif terkonfirmasi |
| Teks di atas Danger | `light-on-danger` | `#FFFFFF` | Kontras tombol hapus |
| Batas kontrol interaktif | `light-outline` | `#6F7975` | Batas input & tombol sekunder |
| Garis pemisah halus | `light-outline-variant` | `#BEC9C4` | Dekoratif / batas non-interaktif |

### Mode Malam (Dark: Night Forest)
| Peran | Token | Hex | Catatan |
|---|---|---|---|
| Latar utama (matte) | `dark-surface` | `#0E1511` | Bersih tanpa pola titik |
| Permukaan kartu rendah | `dark-surface-container-low` | `#161D19` | Panel utama dan navigasi |
| Permukaan kartu sedang | `dark-surface-container` | `#1A211D` | Kartu aplikasi dan input |
| Permukaan kartu tinggi | `dark-surface-container-high` | `#252B27` | Track progress dan pemisah |
| Teks utama | `dark-on-surface` | `#DDE4DE` | Kontras tinggi |
| Teks pendukung | `dark-on-surface-variant` | `#BEC9C4` | Label dan metadata |
| Aksen utama (Primary) | `dark-primary` | `#88D5C0` | CTA utama, fokus, indikator aktif/live |
| Teks di atas Primary | `dark-on-primary` | `#00382D` | Kontras tombol utama |
| Warna sekunder | `dark-secondary` | `#88D0F4` | Indikator jaringan & RAM |
| Warna status hangat (Tertiary) | `dark-tertiary` | `#FFB77D` | Peringatan, suhu tinggi, badge update |
| Bahaya / Hapus permanen | `dark-danger` | `#FFB4AB` | Khusus aksi destruktif terkonfirmasi |
| Teks di atas Danger | `dark-on-danger` | `#690005` | Kontras tombol hapus |
| Batas kontrol interaktif | `dark-outline` | `#88938F` | Batas input & tombol sekunder |
| Garis pemisah halus | `dark-outline-variant` | `#3F4945` | Dekoratif / batas non-interaktif |

## Hasil Verifikasi Kontras WCAG 2.x

Dihitung dengan rumus luminance relatif WCAG 2.x (target >= 4.5:1 teks normal, >= 3.0:1 batas kontrol/ikon).

| Pasangan Warna | Rasio | Status AA Teks | Status AA UI |
|---|---|---|---|
| `#161D19` pada `#F4FBF4` (Light text / surface) | 16.30:1 | PASS | PASS |
| `#161D19` pada `#EFF5EF` (Light text / container-low) | 15.51:1 | PASS | PASS |
| `#3F4945` pada `#F4FBF4` (Light muted / surface) | 8.87:1 | PASS | PASS |
| `#3F4945` pada `#EFF5EF` (Light muted / container-low) | 8.43:1 | PASS | PASS |
| `#076453` pada `#F4FBF4` (Light primary / surface) | 6.75:1 | PASS | PASS |
| `#FFFFFF` pada `#076453` (Light on-primary / primary) | 7.10:1 | PASS | PASS |
| `#056687` pada `#F4FBF4` (Light secondary / surface) | 6.13:1 | PASS | PASS |
| `#874800` pada `#F4FBF4` (Light tertiary / surface) | 6.75:1 | PASS | PASS |
| `#B3261E` pada `#F4FBF4` (Light danger / surface) | 6.21:1 | PASS | PASS |
| `#FFFFFF` pada `#B3261E` (Light on-danger / danger) | 6.54:1 | PASS | PASS |
| `#6F7975` pada `#F4FBF4` (Light outline / surface) | 4.27:1 | N/A (batas) | PASS |
| `#DDE4DE` pada `#0E1511` (Dark text / surface) | 14.31:1 | PASS | PASS |
| `#DDE4DE` pada `#161D19` (Dark text / container-low) | 13.26:1 | PASS | PASS |
| `#BEC9C4` pada `#0E1511` (Dark muted / surface) | 10.88:1 | PASS | PASS |
| `#88D5C0` pada `#0E1511` (Dark primary / surface) | 10.87:1 | PASS | PASS |
| `#00382D` pada `#88D5C0` (Dark on-primary / primary) | 7.69:1 | PASS | PASS |
| `#88D0F4` pada `#0E1511` (Dark secondary / surface) | 10.91:1 | PASS | PASS |
| `#FFB77D` pada `#0E1511` (Dark tertiary / surface) | 10.87:1 | PASS | PASS |
| `#FFB4AB` pada `#0E1511` (Dark danger / surface) | 10.91:1 | PASS | PASS |
| `#690005` pada `#FFB4AB` (Dark on-danger / danger) | 7.72:1 | PASS | PASS |
| `#88938F` pada `#0E1511` (Dark outline / surface) | 5.83:1 | PASS | PASS |

Catatan penting: `#10B981` dan `#F59E0B` hanya mencapai 2.41:1 dan 2.04:1 di atas `#F4FBF4`, sehingga pada mode terang indikator status menggunakan `#076453` (live) dan `#874800` (warn). `#10B981` (7.30:1) dan `#F59E0B` (8.62:1) hanya dipakai pada mode gelap.

## Tipografi
- **Antarmuka & Judul:** `Inter, system-ui, -apple-system, "Segoe UI", sans-serif` (jelas dibaca di layar HP dan SBC tanpa memuat font eksternal dari CDN).
- **Telemetri, Port, Log Instalasi, dan Alamat IP:** `"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace` (angka `tabular-nums` agar lebar kolom stabil saat diperbarui).

## Motif Identitas, Elevasi, dan Radius
- **Cel-Shaded Card (`cel-card`):** Bayangan padat datar `0 3px 0` (tanpa blur berat agar ringan dirender di perangkat mobile/ARM64 dan konsisten dengan ilustrasi anime ruang kerja).
- **Hierarki Radius:** `8px` (`sm`, sub-kartu dan chip internal), `14px` (`icon`, `input`, `telemetry`), `18px` (`card`), `20px` (`nav`), serta `9999px` (`pill`) khusus filter kategori, sakelar toggle, dan indikator status fungsional.
- **Maskot Server (`mascot-kuro.webp`) & Ilustrasi Ruang Kerja (`scene-day.webp` / `scene-night.webp`):** Aset lokal yang sudah ada dari v1 (~152 KB total) yang relevan langsung dengan identitas server rumah Bumiayu Hall.

## Keputusan Pembersihan Antislop (v2)
- Menghapus latar pola titik `.ghibli-bg` (R-07), menggantinya dengan permukaan matte bersih sesuai mode siang atau malam.
- Menghapus ikon bintang sparkle dekoratif di samping judul header (R-04).
- Menghapus animasi loop terus-menerus melebihi 5 detik (`animate-live-breathe`, `animate-mascot-float`, `animate-twinkle-soft`, `animate-nav-float`, `animate-flow-dash`, `animate-packet-drop`) (R-19, R-39).
- Menghindari karakter em dash, emoji dekoratif pada judul/tombol, serta klaim atau angka tanpa sumber data nyata (R-02, R-04, R-17, R-36).
- Memastikan seluruh tombol, tautan, dan kontrol memiliki elemen HTML semantik asli (tidak menaruh `<button>` di dalam `<a>`), `cursor: pointer`, label jelas, fokus keyboard terlihat, ukuran tap target minimal 44px pada aksi utama mobile, serta state loading, empty, dan error (R-03, R-26, R-27, R-32, R-39).

## Standar Safe-Area PWA iPhone (v2.1.00)
- `apple-mobile-web-app-status-bar-style` mengikuti tema aktif (`default` pada mode siang agar teks status bar gelap terbaca jelas, `black-translucent` pada mode malam).
- Wrapper utama (`App.tsx`) dan bar Mode Kantor (`OfficeWorkspace.tsx`) wajib memberi padding `env(safe-area-inset-top)`, `env(safe-area-inset-left)`, dan `env(safe-area-inset-right)` agar tidak menabrak notch, Dynamic Island, maupun indikator jam/baterai iOS.
- Posisi `<iframe>` di Mode Kantor dihitung dinamis memakai `ResizeObserver` terhadap tinggi asli `#office-workspace-bar` (bukan nilai piksel hardcode). Saat mode layar penuh aktif, tombol pil `Hall` diletakkan di pojok kanan-atas di bawah `safe-area-inset-top`.
- `AlertBanner` memakai warna `tertiary` (`#874800` / `#FFB77D`) untuk peringatan dan `danger` (`#B3261E` / `#FFB4AB`) untuk kondisi kritis, selalu berpasangan dengan ikon `AlertTriangle` dan tombol tutup `44px`.

## Standar Chat AI White-Label & Sub-menu Admin (v2.2.00)
- `ChatOverlay` menggunakan permukaan solid (`light-surface` / `dark-surface`) tanpa blur berlebih (R-10) dan transisi satu kali `animate-chat-enter` (240ms) saat dibuka dari kolom pencarian Home, dimatikan otomatis pada `prefers-reduced-motion` dan `lite-mode`.
- Header chat bersifat white-label: hanya menampilkan judul `Asisten Bumiayu Hall`, titik status statis (tanpa pulse), status netral (`Siap` / `Batas Kuota` / `Belum Aktif`), dan indikator `Zero-ID`.
- Kartu Verifikasi `Bugar` dan `DompetMungil` dipisah per aplikasi dengan target sentuh minimal `44px`, input kredensial sekali pakai hanya muncul ketika server tujuan meminta autentikasi, serta label dan fokus keyboard terlihat jelas di mode terang dan gelap.
- Sub-menu Admin v2.2 (`Bridge & AI`, `Privasi & RAG`, `Akses Server`, `Update & Dependensi`) memakai navigasi tab pil `role="tablist"`, grafik batang token berbasis data SQLite nyata, dan palet warna sesuai token `DESIGN.md`.

## Standar Animasi Halus Gaya iOS & Audit Tap Target (v2.2.01)
- Seluruh perpindahan antarmuka memakai kurva pegas `cubic-bezier(0.32, 0.72, 0, 1)`: `animate-ios-sheet-in` (340ms) dan `animate-ios-sheet-out` (220ms) pada `ChatOverlay`, `animate-ios-tab-enter` (280ms) pada tab utama dan sub-tab Admin, `animate-ios-workspace-in` (340ms) pada `OfficeWorkspace`, `animate-ios-dock-in` (280ms) pada `ActiveAppsDock`, `animate-ios-modal-in` (280ms) pada dialog, serta kelas tekan taktil `.ios-tap` (`scale(0.97)`).
- Seluruh animasi dan transisi `.ios-tap` otomatis dimatikan saat `prefers-reduced-motion: reduce` atau `html.lite-mode` aktif demi aksesibilitas dan efisiensi RAM perangkat ARM64.
- Seluruh kontrol interaktif pada `SettingsTab` (termasuk pembungkus sentuh `ToggleSwitch`), `HomeTab`, `ChatOverlay`, dan `OfficeWorkspace` memakai batas minimal `44px` agar nyaman dioperasikan lewat layar sentuh HP.

