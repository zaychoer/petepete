# Petepete v2: Design System (`Deep Teal & Coral Hangat`)

Sistem visual resmi untuk frontend web SPA & PWA Petepete (`apps/web`), dibangun di atas **Tailwind CSS 4** + dua tema adaptif **daisyUI 5** (`petepete` Terang Hangat & `petepete-dark` Lapangan Malam), **Apple Fluid Chrome & Physics**, **4-Tab App Shell + Mobile Bottom Nav**, serta maskot interaktif **Piko**.

---

## 1. Adegan Fisik & Arah Visual
- **Adegan penggunaan:** Kapten mini soccer/futsal/badminton atau bendahara acara di Indonesia membuka HP pukul 22.00 di bawah lampu lapangan atau di kafe, membagi struk Rp 650.000 dalam 30 detik sementara teman-teman menunggu tautan di grup WhatsApp.
- **Mode per permukaan:**
  - **Persuade** (`/` saat belum login, `LandingView.svelte`): 5-band color-field editorial page (`max-w-6xl` full-bleed bands: Hero Warm Ivory + **Demo Interaktif Bareng Piko**, Deep Teal `#003F40` alur 4 langkah, bukti nyata **Tabel Kas Google Sheet / Link WA Peserta**, Warm Sand showcase **2 Video petepete v2** dengan poster WebP, dan Warm Peach closing CTA bareng Piko). Tanpa eyebrow/kicker di atas judul dan tanpa nested card.
  - **Operate** (Host `/`, `/groups`, `/kas`, `/activity`, `/g/:gid`, `/g/:gid/s/:sid`, `/account`, `/admin`, serta publik `/rsvp/:token`, `/bill/:token`, `/share/:token`, `/login`): Keterbacaan cepat, hirarki angka Rupiah tabular, target sentuh minimal `44px`, daftar panjang ber-kontainer scrollable + pagination, dan Fluid Sheet untuk form/konfirmasi.
  - **Read** (`/privacy`, `/terms`): Lebar baca `68ch`, kontras tinggi, struktur bernomor yang mudah dipindai.
- **Identitas & Signature Moves v2:**
  1. **Logo Lingkaran Patungan & Wordmark `petepete`:** Ikon `logo.webp` (`36-40px`) + teks `petepete` lowercase bold; PWA `icon-maskable` berskala `75%` di atas `#FAF9F7` (`?v=4`); favicon `16px/32px` disederhanakan menjadi lingkaran emas `#FFB800` + huruf `p` Deep Teal `#003F40`.
  2. **App Shell 4-Tab + Mobile Bottom Navigation Bar:** 4 tab utama Host (**Beranda**, **Grup Saya**, **Buku Kas**, **Aktivitas**) lengkap dengan ikon SVG (Desktop Top Nav dengan pill aktif oranye lembut `#FFF0E6`/`#C23F0A`; Mobile Bottom Nav fixed bottom; otomatis tersembunyi di halaman publik & Ruang Kerja Sesi).
  3. **Hero Saldo Lintas Grup + Maskot Piko (`Tanya Piko`):** Menampilkan **Total Saldo Kas Grup**, **Dana di Bendahara**, dan **Perlu Diganti** (3 metrik real Buku Kas 3-Akun), tombol sembunyikan nominal (`localStorage`), dan akses cepat Fluid Sheet *Tanya Piko* (penjelasan 3-akun real, kalkulator cepat, video lazy-load).
  4. **Flattened Inset Paper Ledger (`.pt-inset-group`, `.pt-scroll-list`, `.pt-scroll-table`)**: Permukaan datar radius `18px-20px` berpemisah hairline `0.5px` tanpa *nested cards*, dilengkapi kontainer scrollable & pagination untuk daftar panjang.
  5. **Swipe-to-Pay Direct Manipulation** (`SwipeBillRow.svelte`) dengan **Undo Forgiveness** dan **Interruptible Draggable Fluid Bottom Sheet** (`Modal.svelte` + `fluidPhysics.ts`).

---

## 2. Token Warna Adaptif WCAG 2.1 AA (`apps/web/src/app.css`)

Seluruh pasangan teks dan permukaan dikalibrasi secara matematis memenuhi **WCAG AA >= 4.5:1** (dan batas kontrol UI `>= 3.0:1` per WCAG 1.4.11) pada kedua tema:

### Tema Terang: `petepete` (default)
| Peran Semantik | Nilai Hex | Rasio & Penggunaan |
| :--- | :--- | :--- |
| `base-100` | `#FFFFFF` | Permukaan kerja utama (`.pt-inset-group`, Fluid Sheet, formulir) |
| `base-200` | `#FAF9F7` | Kanvas halaman hangat & backdrop chrome |
| `base-300` / Border kontrol | `#E6E2DA` / `#8A867E` | Pemisah hairline `0.5px` / border `.input` & `.checkbox` (`3.63:1`) |
| `base-content` / `muted` | `#242321` / `#66635E` | Teks utama (`15.70:1`) / teks sekunder & placeholder (`5.98:1`) |
| `primary` (Coral Deep AA) | `#C23F0A` (hover `#A63407`) | CTA utama berteks `#FFFFFF` (`5.24:1`), highlight tab aktif |
| `secondary` (Deep Teal) | `#003F40` (hover `#004646`) | Brand anchor, wordmark, pill `Tanya Piko` (`11.76:1` dengan `#FFFFFF`) |
| `coral-decorative` | `#EF5516` | Khusus ikon/grafis non-teks & indikator notifikasi (`>= 3.0:1`) |
| `gold-surface` / `warning` | `#FFB800` / `#855D00` | Badge emas berteks `#242321` (`9.05:1`) / teks status menunggu (`5.89:1`) |
| Hero / Piko Mint Surface | `#FFF2DB -> #FFD2A3` / `#E6F9F5` | Hero Saldo hangat / kartu panduan *Tanya Piko* (teks `#003F40`, `10.77:1`) |
| `success` / `info` / `error` | `#0E6B47` / `#0B5E75` / `#B91C1C` | Lunas & Kas Grup / Cicilan & Perlu Diganti / Koreksi & Dibatalkan |

### Tema Malam: `petepete-dark` (*Lapangan Malam*)
| Peran Semantik | Nilai Hex | Rasio & Penggunaan |
| :--- | :--- | :--- |
| `base-100` / `base-200` | `#142121` / `#0E1717` | Permukaan gelap / kanvas malam bebas silau |
| `base-300` / Border kontrol | `#243838` / `#627A77` | Hairline / border kontrol UI (`3.60:1`) |
| `base-content` / `muted` | `#F2F7F6` / `#9EB0AE` | Teks utama (`15.29:1`) / teks sekunder (`7.31:1`) |
| `primary` (Coral Malam) | `#FF7A45` | CTA utama berteks `#1A0B04` (`7.43:1`) |
| `secondary` (Teal Malam) | `#2DD4BF` | Brand anchor & pill `Tanya Piko` berteks `#062121` (`9.04:1`) |
| `warning` / Gold Malam | `#FFB800` | Emas penuh berteks `#1A1300` (`10.65:1`) / teks status (`9.54:1`) |
| Hero / Piko Dark Mint | `#162C2C -> #2B1F18` / `#163333` | Hero gelap / kartu Piko gelap (teks `#5EEAD4`, `9.13:1`) |
| `success` / `info` / `error` | `#4ADE9B` / `#5AC8FA` / `#FF736B` | Semantik status malam |

**Aturan warna:** Selalu gunakan kelas semantik daisyUI / variabel CSS tema. Dilarang memakai `#EF5516` atau `#FF6525` untuk teks normal ukuran kecil di tema terang.

---

## 3. Tipografi & Numerik Tabular
- **Display & Judul (`h1`, `h2`, `h3`, `.font-display`):** `"Bricolage Grotesque"` (weights 600-800) dengan fallback `-apple-system, BlinkMacSystemFont, "SF Pro Display"`, `letter-spacing: -0.025em`, `text-wrap: balance`.
- **UI & Teks Tubuh:** `"Figtree"` (weights 400-700) dengan fallback `-apple-system, BlinkMacSystemFont, "SF Pro Text"`.
- **Angka Keuangan (`.num`, `table`, `.stat-value`):** `font-variant-numeric: tabular-nums` wajib agar nominal Rupiah sejajar per digit.
- **Monospace (`font-mono`):** Khusus nomor rekening bank/e-wallet dan kode OTP 6 digit.

---

## 4. Aset Merek, Maskot Piko, Ikon, & Aksesibilitas
- **Maskot Piko (`apps/web/public/brand/`):** 3 pose ter-recenter (`piko.webp`, `hitung.webp`, `sukses.webp`). Hadir hanya di Hero Saldo, Laci *Tanya Piko*, Demo Landing Page, Empty State, Login, serta momen konfirmasi RSVP & status Lunas di halaman publik. Dilarang muncul di form input biaya/pembayaran, baris tagihan, atau tabel Buku Kas.
- **Ikon Kategori Grup (`.tile`):** 6 ikon SVG ilustratif berlatar pastel adaptif (Mini Soccer/Futsal, Badminton, Lari/Olahraga, Liburan/Vila, Makan/Bukber, Kado/Lainnya).
- **Ikon UI (`apps/web/src/components/Icon.svelte`):** SVG single-stroke `1.85px-1.9px` rounded-cap (`24x24`, `currentColor`). Status selalu menyertakan **ikon + teks**.
- **Target Sentuh Mobile (`>= 44px`):** Seluruh tombol aksi utama, navigasi, stepper, dan input minimal `min-h-11` (`44px`).
- **Preferensi Sistem:** Mendukung penuh `prefers-reduced-motion`, `prefers-reduced-transparency`, dan `prefers-contrast: more`.
