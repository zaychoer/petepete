# Petepete: Design System (`Kas Lapangan`)

Sistem visual resmi untuk frontend web SPA Petepete (`apps/web`), dibangun di atas **Tailwind CSS 4** + dua tema adaptif **daisyUI 5** (`petepete` Kertas Lapangan & `petepete-dark` Lapangan Malam), **Apple Fluid Chrome & Physics**, serta aset **PWA** native.

---

## 1. Adegan Fisik & Arah Visual
- **Adegan penggunaan:** Kapten futsal/badminton/padel atau bendahara acara di Indonesia membuka HP pukul 22.00 di bawah lampu lapangan atau di kafe, membagi struk Rp 510.000 dalam 30 detik sementara teman-teman menunggu tautan di grup WhatsApp.
- **Mode per permukaan:**
  - **Persuade** (`/` saat belum login): Layar pertama langsung membuktikan mekanisme melalui **Simulasi Interaktif Pembagian & Kas Grup** (tanpa kicker/eyebrow di atas judul utama) diikuti pita 3 pilar lebar penuh dalam bahasa sehari-hari.
  - **Operate** (`/` Host, `/g/:gid`, `/g/:gid/s/:sid`, `/login`, `/account`, `/rsvp/:token`, `/bill/:token`, `/share/:token`): Keterbacaan cepat, hirarki angka Rupiah tabular, kontrol terpadu, target sentuh minimal `44px`, dan pengungkapan progresif (form pembuatan dilipat ke Fluid Sheet saat Host sudah memiliki grup aktif).
  - **Read** (`/privacy`, `/terms`): Lebar baca `68ch`, kontras tinggi, struktur bernomor yang mudah dipindai.
- **Identitas & Signature Moves:**
  1. **Translucent Apple Floating Chrome (`.pt-chrome`)** dengan blur adaptif (`backdrop-filter: blur(22px) saturate(180%)`), **Ikon Ilustrasi Petepete** (`/icons/icon-192.png` + aset PWA maskable & `apple-touch-icon.png`), toggle tema **Malam / Terang**, dan konfirmasi keluar akun dalam Fluid Sheet.
  2. **Flattened Inset Paper Ledger (`.pt-inset-group`, `.pt-cash-strip`, `.pt-specimen-strip`)**: Satu permukaan datar berpemisah hairline (`0.5px`) tanpa *nested cards*.
  3. **Split Ledger Proportion Bar** & **Swipe-to-Pay Direct Manipulation** (`SwipeBillRow.svelte`) dengan **Undo Forgiveness** berbasis jurnal koreksi nyata pada Ruang Kerja Sesi.
  4. **Interruptible Draggable Fluid Bottom Sheet (`Modal.svelte` + `fluidPhysics.ts`)**: Pegas 1D dengan `damping`/`response`, tarikan 1:1 dengan rubber-banding, dan depth push-back pada `#app-stage`.

---

## 2. Token Warna Adaptif (`apps/web/src/app.css`)

Seluruh pasangan teks dan permukaan diuji memenuhi **WCAG AA >= 4.5:1** (dan batas kontrol UI `>= 3.0:1` per WCAG 1.4.11) pada kedua tema:

### Tema Terang: `petepete` (*Kertas Lapangan*, default)
| Peran Semantik | Nilai Hex | Penggunaan |
| :--- | :--- | :--- |
| `base-100` | `#FFFFFF` | Permukaan kerja utama (`.pt-inset-group`, Fluid Sheet, formulir) |
| `base-200` | `#F4F2EC` | Latar halaman (*Warm Paper Chalk*) & backdrop chrome |
| `base-300` | `#E3DFD5` | Pemisah hairline & trek netral |
| `base-content` | `#131A17` | Teks utama (> 16:1 di atas `base-100`) |
| `primary` | `#0B6B53` | *Court Emerald*: CTA utama, tab aktif, focus ring |
| `primary-content` | `#F7FCFA` | Teks/ikon di atas `primary` (`6.25:1`) |
| `accent` / `warning` | `#9F4B0C` | *Court Terracotta*: sisa tagihan, status *Menunggu*, pengingat H+1 (`5.36:1` pada soft badge) |
| `success` | `#146C34` | Status *Lunas*, *Kredit / Perlu Diganti*, saldo *Kas Grup* |
| `info` | `#0B5E75` | Status *Cicilan*, *Draf*, *Biaya Kustom* |
| `error` | `#B91C1C` | Status *Dibatalkan*, *Koreksi / Reversal*, aksi destruktif |

### Tema Malam: `petepete-dark` (*Lapangan Malam*)
| Peran Semantik | Nilai Hex | Penggunaan |
| :--- | :--- | :--- |
| `base-100` | `#16201C` | Permukaan inset malam (*Deep Court Surface*) |
| `base-200` | `#0D1411` | Kanvas gelap tanpa silau |
| `base-300` | `#283832` | Pemisah hairline & kontrol netral |
| `base-content` | `#F2F7F4` | Teks utama (> 14:1 di atas `base-100`) |
| `primary` | `#34C78F` | *Night Emerald*: CTA utama & indikator aktif (`7.76:1` dengan `#072219`) |
| `accent` / `warning` | `#F29C50` | *Amber Night*: sisa tagihan & status *Menunggu* |
| `success` | `#4CD98B` | Status *Lunas*, *Perlu Diganti*, *Kas Grup* |
| `info` | `#5AC8FA` | Status *Cicilan*, *Draf* |
| `error` | `#FF6961` | Status *Dibatalkan* & aksi destruktif |

**Aturan warna:** Selalu gunakan kelas semantik daisyUI (`bg-base-100`, `text-primary`, `badge-success`, dll.). Dilarang menulis warna abu-abu/slate Tailwind mentah. Batas `.input`/`.select` dan `.checkbox` dijaga `>= 3.0:1` dan teks placeholder `>= 4.5:1` di kedua tema.

---

## 3. Tipografi & Numerik Tabular
- **Display & Judul (`h1`, `h2`, `h3`, `.font-display`):** `"Bricolage Grotesque"` (weights 600-800) dengan fallback `-apple-system, BlinkMacSystemFont, "SF Pro Display"`, `letter-spacing: -0.028em` (`h1`), `text-wrap: balance`.
- **UI & Teks Tubuh:** `"Figtree"` (weights 400-700) dengan fallback `-apple-system, BlinkMacSystemFont, "SF Pro Text"`.
- **Angka Keuangan (`.num`, `table`, `.stat-value`):** `font-variant-numeric: tabular-nums` wajib agar nominal Rupiah sejajar per digit.
- **Monospace (`font-mono`):** Khusus nomor rekening bank/e-wallet dan kode OTP 6 digit.

---

## 4. Elevasi, Kontrol, Ikon & Aksesibilitas
- **Elevasi Tunggal & Zero Nested Cards:** Gunakan `.pt-inset-group` berbingkai hairline `0.5px` dan pembagi internal `divide-y` / `.pt-cash-strip` / `.pt-specimen-strip`. Hindari kotak berbingkai bertumpuk di dalam kartu.
- **Kontrol Terpadu:** Seluruh pengalih mode/tab menggunakan `.pt-segmented` / `.pt-seg-btn`. Seluruh checkbox menggunakan radius kotak (`0.35rem`) agar tidak pernah menyerupai radio button.
- **Target Sentuh Mobile (`>= 44px`):** Seluruh tombol aksi utama, stepper, tab/toggle utama, input formulir, dan kontrol header minimal `min-h-11` (`44px`).
- **Ikon Brand & UI:**
  - **Brand & PWA:** Aset raster tajam dari ikon ilustrasi Petepete (`apps/web/public/icons/icon-192.png`, `icon-512.png`, `icon-maskable-192/512.png`, `apple-touch-icon.png`, `favicon.ico`) + `manifest.webmanifest` + `sw.js`.
  - **Ikon UI (`apps/web/src/components/Icon.svelte`):** SVG single-stroke `1.85px` rounded-cap (`24x24`, `currentColor`). Status selalu menyertakan **ikon + teks**, tanpa emoji pengganti ikon UI.
- **Preferensi Sistem:** Mendukung penuh `prefers-reduced-motion`, `prefers-reduced-transparency` (header menjadi solid `base-100`), dan `prefers-contrast: more`.
