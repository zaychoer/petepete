# Petepete — Design System (`Kas Lapangan`)

Sistem visual resmi untuk frontend web SPA Petepete (`apps/web`), dibangun di atas **Tailwind CSS 4** + tema kustom **daisyUI 5** (`name: "petepete"`).

---

## 1. Adegan Fisik & Arah Visual
- **Adegan penggunaan:** Kapten futsal/badminton/padel atau bendahara acara di Indonesia membuka HP Android pukul 22.00 di bawah lampu lapangan atau di kafe, membagi struk Rp 510.000 dalam 30 detik sementara teman-teman menunggu tautan di grup WhatsApp.
- **Mode per permukaan:**
  - **Persuade** (`/` saat belum login): Layar pertama langsung membuktikan mekanisme melalui **Simulasi Interaktif Pembagian & Buku Kas 3-Akun** tanpa kicker/eyebrow di atas judul utama.
  - **Operate** (`/` Host, `/g/:gid`, `/g/:gid/s/:sid`, `/login`, `/account`, `/rsvp/:token`, `/bill/:token`, `/share/:token`): Keterbacaan cepat, hirarki angka Rupiah tabular, satu kosakata kontrol standar, dan detail merek yang konsisten.
  - **Read** (`/privacy`, `/terms`): Lebar baca `68ch`, kontras tinggi, struktur bernomor yang mudah dipindai.
- **Signature Move:**
  1. **Committed Court Emerald Top Shell (`#0B6B53`)** dengan ikon geometris *split-coin* Petepete dan indikator konteks (*Tanpa Login* pada 3 tautan publik).
  2. **Split Ledger Proportion Bar** pada Ruang Kerja Sesi yang memperlihatkan proporsi *Lunas / Cicilan / Menunggu* secara instan tepat di atas grid 2 kolom (*Perlu Diganti* vs *Tagihan Patungan*).

---

## 2. Token Warna (`apps/web/src/app.css`)

Dideklarasikan dalam `@plugin "daisyui/theme"` (`name: "petepete"`, `default: true`, `color-scheme: light`):

| Peran Semantik | Nilai Hex | Penggunaan |
| :--- | :--- | :--- |
| `base-100` | `#FFFFFF` | Permukaan kerja utama (kartu, formulir, modal, tabel) |
| `base-200` | `#F5F3EE` | Latar halaman (*Warm Paper Chalk*), area ringkas & selingan |
| `base-300` | `#E4E0D6` | Garis tepi 1px (*Warm Stone Border*) & pemisah |
| `base-content` | `#151C19` | Teks utama (> 14:1 kontras di atas `base-100`) |
| `primary` | `#0B6B53` | *Court Emerald* — top shell, CTA utama, tab aktif, focus ring |
| `primary-content` | `#F6FBF9` | Teks/ikon di atas `primary` |
| `secondary` | `#1E352F` | *Deep Slate Pine* — penekanan struktural |
| `accent` | `#C86A1B` | *Court Terracotta* — aksen hangat |
| `neutral` | `#24302C` | Badge netral & kontrol filter |
| `success` | `#15803D` | Status *Lunas*, *Kredit / Perlu Diganti*, saldo *Kas Grup* |
| `info` | `#0E7490` | Status *Cicilan*, *Draf*, *Biaya Kustom* |
| `warning` | `#B45309` | Status *Menunggu*, pengingat H+1, *Dana di Bendahara* negatif |
| `error` | `#B91C1C` | Status *Dibatalkan*, *Koreksi / Reversal*, aksi destruktif |

**Aturan warna:** Selalu gunakan kelas semantik daisyUI (`bg-base-100`, `text-primary`, `badge-success`, dll.) — jangan pernah menulis warna abu-abu/merah Tailwind mentah. Kartu Ringkasan PNG client-side (`apps/web/src/lib/summaryCardCanvas.ts`) memakai palet yang sama persis (`#0B6B53` & `#F5F3EE`).

---

## 3. Tipografi & Numerik Tabular
- **Display & Judul (`h1`, `h2`, `.font-display`):** `Bricolage Grotesque` (weights 600–800), `letter-spacing: -0.025em`, `text-wrap: balance`.
- **UI & Teks Tubuh:** `Figtree` (weights 400–700).
- **Angka Keuangan (`.num`, `table`, `.stat-value`):** `font-variant-numeric: tabular-nums` wajib agar seluruh nominal Rupiah (`Rp 500.000`) sejajar per digit.
- **Monospace (`font-mono`):** Khusus untuk nomor rekening bank/e-wallet dan input kode OTP 6 digit.

---

## 4. Elevasi, Radius, Ikon & Browser Surfaces
- **Elevasi Tunggal:** Garis tepi `1px solid var(--color-base-300)` (`--depth: 0`, tanpa *ghost card* border + shadow sekaligus, tanpa *nested cards*).
- **Radius:** `--radius-box: 0.875rem` (14px untuk kartu/modal), `--radius-field: 0.625rem` (10px untuk input/tombol), `--radius-selector: 9999px` (pill untuk badge/switch).
- **Sistem Ikon Tunggal (`apps/web/src/components/Icon.svelte`):** Seluruh ikon UI menggunakan SVG *single-stroke* `1.85px` rounded-cap (`24×24`, `currentColor`). Dilarang menggunakan emoji atau glif Unicode sebagai pengganti ikon UI; status selalu menyertakan **ikon + teks**.
- **Loading States:** Gunakan komponen `skeleton` daisyUI yang mencerminkan bentuk layout halaman, bukan spinner telanjang di tengah layar.
- **Browser Surfaces:** `::selection` berwarna tint emerald 18%, `caret-color` mengikuti `primary`, `:focus-visible` ring 2px emerald dengan offset 2px, `text-underline-offset: 3px`, scrollbar hangat `#CFC9BC`, dan mematuhi `@media (prefers-reduced-motion: reduce)`.
