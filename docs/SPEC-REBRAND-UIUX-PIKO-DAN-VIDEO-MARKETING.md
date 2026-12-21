# Spesifikasi Terpadu & Backlog Implementasi: Rebrand Petepete v2, Maskot Piko, 4-Tab App Shell, & Interactive Video Marketing

- **Peta Wayfinder Induk:** [WF-18](../issues/0018-peta-rebrand-uiux-piko-dan-interactive-video-marketing.md)
- **Tiket Handoff:** [WF-25](../issues/0025-spesifikasi-terpadu-dan-backlog-rebrand-v2-dan-video.md)
- **Prototipe Visual Tervalidasi:** [docs/prototype-petepete-v2.html](./prototype-petepete-v2.html) + aset bersih/re-center di `docs/assets/petepete-v2/`
- **Laporan Riset Empiris:** [docs/research/toolchain-video-audio-dan-audit-aset-petepete-2.md](./research/toolchain-video-audio-dan-audit-aset-petepete-2.md)
- **Kamus Domain & Desain:** [GLOSSARY.md](../GLOSSARY.md), [DESIGN.md](../DESIGN.md)

---

## 1. Tujuan & Prinsip Non-Regresi

Evolusi **Petepete v2** menyatukan identitas visual baru (logo lingkaran patungan `p`, palet hangat **Coral Deep + Deep Teal + Emas**, dan maskot **Piko**), navigasi aplikasi mobile-first (**4-Tab App Shell + Bottom Navigation Bar + Hero Saldo lintas grup**), serta paket **Interactive Video Marketing** (HyperFrames MP4 9:16 & 16:9 + Demo Interaktif Landing Page `/`).

**Prinsip wajib:**
1. **Nol pemangkasan fitur produksi:** Seluruh fitur yang sudah live di `https://petepete.zaycho.id` (Revisi Tagihan + FIFO, Tabel Kas & impor Google Sheet `kas-batch`, Bobot Porsi/Subset/Tarif Tetap, Hapus Tamu RSVP tidak hadir, Aktivasi ulang & Edit Anggota, Scrollable + Pagination, UU PDP, dan Admin Settings) wajib tetap utuh 100%.
2. **Nol migrasi D1 destruktif:** Seluruh endpoint agregasi baru membaca tabel `groups`, `group_members`, `sessions`, `bills`, `ledger_txns`, `ledger_entries` yang sudah ada.
3. **Kepatuhan aksesibilitas WCAG 2.1 AA:** Teks normal `>= 4.5:1`, batas kontrol UI `>= 3.0:1`, target sentuh `>= 44px`, dukungan Dark Mode (`petepete-dark`), dan `prefers-reduced-motion`.
4. **Zero-cost & bebas PII:** Piko murni deterministik (tanpa AI/LLM); seluruh halaman publik (`/rsvp`, `/bill`, `/share`) dan `og:image` 100% bebas PII.

---

## 2. Sistem Identitas Visual, Aset Merek, & Maskot Piko (WF-19, WF-20)

### 2.1 Palet Semantik Terkalibrasi WCAG AA (`apps/web/src/app.css`)

| Peran Semantik | Tema Terang (`petepete`) | Tema Gelap (`petepete-dark`) | Aturan Penggunaan |
| --- | --- | --- | --- |
| `base-200` (Kanvas) | `#FAF9F7` | `#0E1717` | Latar halaman utama |
| `base-100` (Permukaan) | `#FFFFFF` | `#142121` | `.pt-inset-group`, Fluid Sheet, formulir |
| `base-300` / Border kontrol | `#E6E2DA` / `#8A867E` (`3.63:1`) | `#243838` / `#627A77` (`3.60:1`) | Hairline `0.5px` + border `.input`/`.checkbox` `>= 3.0:1` |
| `base-content` / `muted` | `#242321` / `#66635E` (`5.98:1`) | `#F2F7F6` / `#9EB0AE` (`7.31:1`) | Teks utama & sekunder/placeholder |
| `primary` (CTA Utama) | **`#C23F0A`** (`5.24:1` dgn `#FFF`, hover `#A63407`) | **`#FF7A45`** (`7.43:1` dgn `#1A0B04`) | Tombol aksi utama (`Buat Grup`, `Terbitkan`, `Lunas`) |
| `secondary` (Brand Anchor) | **`#003F40`** (`11.76:1` dgn `#FFF`, hover `#004646`) | **`#2DD4BF`** (`9.04:1` dgn `#062121`) | Wordmark, pill `Tanya Piko`, aksi brand |
| `coral-decorative` | `#EF5516` (`3.51:1`) | `#FF7A45` | Khusus ikon/grafis non-teks & titik notifikasi |
| `gold-surface` / `warning` | `#FFB800` (teks `#242321` `9.05:1`) / `#855D00` (`5.89:1`) | `#FFB800` (`9.54:1`) / `#FFD166` | Badge emas & teks status menunggu |
| Hero Gradient | `#FFF2DB -> #FFE1BD -> #FFD2A3` | `#162C2C -> #1F2A26 -> #2B1F18` | Hero Saldo lintas grup & per grup |
| Piko Mint Surface | `#E6F9F5` (teks `#003F40` `10.77:1`) | `#163333` (teks `#5EEAD4` `9.13:1`) | Banner & kartu panduan *Tanya Piko* |
| `success` / `info` / `error` | `#0E6B47` / `#0B5E75` / `#B91C1C` | `#4ADE9B` / `#5AC8FA` / `#FF736B` | Status lunas, cicilan/kredit, koreksi/hapus |

### 2.2 Pipeline Aset Merek & Maskot
Sumber master: `/Users/zaycho/Downloads/Petepete 2` (`1254x1254` PNG).
- **Header Wordmark:** `logo.webp` (`36-40px`, noise alpha dibersihkan & centered) + teks **`petepete`** (lowercase bold, `Bricolage Grotesque`).
- **PWA Icons (`?v=4` + bump cache `sw.js`):**
  - `icon-maskable-192.png` & `icon-maskable-512.png`: konten `logo.png` diskalakan ke **75%** di tengah latar solid `#FAF9F7` (aman dalam lingkaran 80% Android/iOS).
  - `icon-192.png`, `icon-512.png`, `apple-touch-icon.png`: versi bersih terpusat.
  - `favicon.ico`, `favicon-16x16.png`, `favicon-32x32.png`: varian disederhanakan berupa **lingkaran emas `#FFB800` + huruf `p` Deep Teal `#003F40`**.
- **Aset Piko (`apps/web/public/brand/`):** `piko.webp`, `hitung.webp` (wajib **trim & re-center horizontal** mengompensasi margin kanan `21.69%`), dan `sukses.webp` (re-center), ukuran `400x400` (`~23-26 KiB` per file). Untuk produksi video HD, gunakan master PNG `1254x1254` yang sudah di-recenter.
- **Open Graph (`apps/web/public/og-petepete-v2.png`):** `1200x630` (< 150 KiB) menampilkan logo `petepete`, Piko, dan headline `"Patungan bareng, urusan uang nggak perlu ribet."`, dipasang di `apps/web/index.html`.
- **6 Ikon Kategori Grup (`.tile`):** SVG warna pastel adaptif (Terang & Gelap) untuk `Mini Soccer/Futsal`, `Badminton`, `Lari/Olahraga`, `Liburan/Vila`, `Makan/Bukber`, dan `Kado/Lainnya`.

### 2.3 Aturan Domain & Kemunculan Piko (`GLOSSARY.md`)
- **Hadir:** Hero Saldo Beranda (`piko` + pill `Tanya Piko`), Laci *Tanya Piko* (`piko`/`hitung`/`sukses`), Demo Interaktif Landing Page `/`, Empty state grup/sesi kosong (`piko`), konfirmasi pasca-kirim `/rsvp` & status `Lunas` `/bill` & semua lunas `/share` (`sukses`), serta sambutan `/login` (`piko`).
- **Dilarang hadir:** Form input biaya/pembayaran, baris daftar tagihan/peserta, dan tabel Buku Kas.
- **Suara & Animasi:** Sapaan `"aku"`/`"kamu"`, santai-lugas maksimal 2 baris; micro-animation halus yang mati otomatis saat `prefers-reduced-motion`.

---

## 3. Arsitektur Navigasi 4-Tab, Hero Saldo, & Kontrak API Agregasi (WF-21, WF-24)

### 3.1 App Shell & Navigasi
- **4 Route Global Host:** `/` (**Beranda**), `/groups` (**Grup Saya**), `/kas` (**Buku Kas**), `/activity` (**Aktivitas**).
- **Desktop (`>= 920px`):** Top Nav menampilkan 4 tab lengkap dengan **ikon SVG** (`home`, `users`, `wallet`, `history`) dan highlight pill aktif oranye lembut (`#FFF0E6` / `#C23F0A` di terang; `#331B12` / `#FF7A45` di gelap); kanan berisi *Tema Terang/Malam*, **Lonceng Pengingat H+1** (titik oranye bila `overdue_reminders_count > 0`), *Admin* (`is_admin`), dan *Akun* (dengan chevron) + *Keluar*.
- **Mobile (`< 920px`):** 4 tab pindah ke **Bottom Navigation Bar** (`.pt-bottom-dock` fixed bottom dengan `env(safe-area-inset-bottom)`), setiap tab menampilkan **ikon SVG di atas label**.
- **Aturan sembunyi Bottom Nav:** Disembunyikan pada `/rsvp/:token`, `/bill/:token`, `/share/:token`, `/login`, `/privacy`, `/terms`, dan **Ruang Kerja Sesi (`/g/:gid/s/:sid`)**.

### 3.2 Hero Saldo Lintas Grup & Privasi Nominal
- 3 metrik real hasil agregasi `ledger_entries` khusus grup `status = 'active'`:
  1. **Total Saldo Kas Grup** (`SUM(kas_balance)`)
  2. **Dana di Bendahara** (`SUM(-raw_holding_balance)`, disertai ikon dompet)
  3. **Perlu Diganti** (`SUM(positive member balances)`, disertai ikon koin)
- Toggle ikon mata **sembunyikan nominal (`Rp ••••••`)** tersimpan di `localStorage` (`petepete_hide_amounts`).
- **Grup Diarsipkan (`archived`)** dikeluarkan dari total Hero aktif dan dapat diakses melalui filter `Diarsipkan` di `/groups`.

### 3.3 Kontrak API Backend Baru (`apps/api`)
Kedua endpoint bersifat **non-breaking** (endpoint `/api/groups` lama tetap utuh) dan wajib menegakkan isolasi `WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1`:

1. **`GET /api/dashboard`**:
   - Maksimal 4 query SQL terindeks (menghindari N+1 query D1).
   - Mengembalikan:
     - `totals`: `{ kas_balance, treasury_balance, total_to_reimburse, total_open_bills, overdue_reminders_count }` (grup `active` saja).
     - `groups`: array grup (aktif & arsip) diperkaya `member_count`, `kas_balance`, `treasury_balance`, `total_to_reimburse`, `open_bills_count`, `active_schedules_count`.
     - `recent_activity`: 20 transaksi ledger terbaru lintas grup aktif (`id`, `group_id`, `group_name`, `kind`, `summary_text`, `kas_delta`, `amount_display`, `direction`, `created_at`, `is_reversed`).
     - `overdue_reminders`: ringkasan tagihan terbuka >24 jam lintas grup aktif untuk Lonceng Pengingat H+1.
2. **`GET /api/activity?group_id=&direction=&kind=&cursor=&limit=30`**:
   - Cursor pagination (`created_at|id`) untuk tab `/kas` dan `/activity`, mendukung filter `group_id`, `direction` (`in` / `out`), dan `kind`.

---

## 4. Tanya Piko, Landing Page Interaktif, & Tautan Publik (WF-22)

1. **Fluid Sheet `Tanya Piko`:** (a) Penjelasan 3-akun dengan angka real grup/dashboard saat ini, (b) Kalkulator cepat (*Bagi Rata* + pembulatan Rp 1.000 / eksak atau *Tarif Tetap*) tanpa mengubah Buku Kas, (c) Pemutar video Explainer **lazy-load saat diklik**, dan (d) pintasan kontekstual (`Buat Grup`, `Buat Sesi`, `Input Tabel Kas`).
2. **Landing Page `/` (Demo Interaktif Bareng Piko):** Headline *"Patungan bareng, urusan uang nggak perlu ribet."*, CTA `Mulai Kelola Patungan` + `Tonton Video 28 Detik` (modal lazy-load), kotak simulasi **3 skenario** (`Mini Soccer`, `Futsal Rutin`, `Acara Vila`), stepper peserta + toggle `Tarif Tetap`/`Bagi Rata`, transisi 3 pose Piko (`piko -> hitung -> sukses`), preview pesan WA, dan dukungan deep-link **`?demo=minisoccer|futsal|vila`**.
3. **Halaman Publik & Login:** Tema & logo v2 menyeluruh, Piko `sukses.webp` selektif pada konfirmasi `/rsvp`, status `Lunas` `/bill`, semua lunas `/share`, dan `piko.webp` pada `/login`.

---

## 5. Spesifikasi Produksi Interactive Video Marketing (WF-19, WF-23)

- **Engine:** **HyperFrames (`v0.9.75`)** di direktori terpisah `marketing/video/` (terisolasi dari `apps/web`).
- **Standar Render:** `30 fps` CFR, H.264 High (`CRF 18-20` untuk master sosial media; versi web `< 5 MB` di `apps/web/public/media/` khusus lazy-load), stereo AAC **`-14 LUFS`**, font lokal `.woff2` (`Bricolage Grotesque` & `Figtree`), Piko master `1254x1254` PNG (re-centered), validasi wajib `npx hyperframes check --safe-zone tiktok`, plus ekspor thumbnail `1080x1920` & `1280x720`.
- **Video 1 (Promo Singkat 28 dtk, 9:16):** 6 beat (Hook chat WA -> RSVP 10 pemain tanpa login -> Biaya Rp 500rb penalang Dimas -> Hitung Rp 50rb + ganti Rp 450rb -> Share WA & Lunas -> CTA `petepete.zaycho.id/?demo=minisoccer`).
- **Video 2 (Explainer Mini Soccer 50-55 dtk, 9:16 & 16:9):** 7 beat (Intro 14 pemain Rp 50rb -> RSVP & Hapus 2 Tamu Tidak Hadir -> Biaya & Tarif Tetap -> Pratinjau & Terbitkan -> Share WA `/bill` & Swipe-to-Pay -> Hero 3-Akun & Tabel Kas Google Sheet -> CTA).
- **Audio & Caption:** Narasi `id-ID` modular (`uvx edge-tts` `id-ID-GadisNeural` dengan word timestamps, slot mudah ditukar ke rekaman suara manusia / HeyGen Free Voice Turbo), 19 SFX offline terbundel HyperFrames + 1 BGM CC0/bebas royalti di-duck `-18 dB`, dan **subtitle baked-in wajib** di dalam safe-zone.

---

## 6. Backlog Implementasi Terurut (4 Fase Aman)

| Fase | Tiket Implementasi | Ringkasan Lingkup & Deliverables |
| --- | --- | --- |
| **Fase 1: Fondasi Brand & Tema** | `IMP-1` Pipeline Aset Merek & Piko | Ekspor bersih `logo.webp`, PWA maskable 75% (`?v=4`, `sw.js`), favicon `p` emas `16/32px`, re-center `piko/hitung/sukses.webp` ke `apps/web/public/brand/`, dan `og-petepete-v2.png` (`1200x630`) di `index.html`. |
| **Fase 1: Fondasi Brand & Tema** | `IMP-2` Token Warna WCAG AA & Wordmark | Terapkan token tema `petepete` & `petepete-dark` di `apps/web/src/app.css`, perbarui wordmark `petepete` + ikon kategori SVG (`.tile`) + cek kontras di kedua tema. |
| **Fase 2: Agregasi API & 4-Tab Shell** | `IMP-3` Backend `GET /api/dashboard` & `GET /api/activity` | Implementasi route Rust + unit/E2E tests (isolasi multi-host, grup arsip dikecualikan dari total aktif, cursor pagination), deploy API Worker lebih dulu. |
| **Fase 2: Agregasi API & 4-Tab Shell** | `IMP-4` 4-Tab App Shell, Bottom Nav, Hero Saldo, & Lonceng H+1 | Implementasi route `/`, `/groups`, `/kas`, `/activity`, Top Nav + Mobile Bottom Nav berikon SVG, Hero Saldo 3-akun + hide nominal `localStorage`, lonceng Pengingat H+1, dan tab global `Buku Kas` & `Aktivitas`. |
| **Fase 2: Agregasi API & 4-Tab Shell** | `IMP-5` Fluid Sheet `Tanya Piko` | Implementasi 4 modul *Tanya Piko* (penjelasan saldo real, kalkulator cepat, slot video lazy-load, pintasan kontekstual) terhubung dari Hero Beranda, Buku Kas, & Detail Grup. |
| **Fase 3: Landing & Publik** | `IMP-6` Landing Demo Interaktif Bareng Piko | Upgrade `HomePage.svelte` dengan 3 skenario (`Mini Soccer`, `Futsal`, `Vila`), transisi 3 pose Piko, preview pesan WA, modal Video Promo, dan dukungan `?demo=...`. |
| **Fase 3: Landing & Publik** | `IMP-7` Penyelarasan Halaman Publik & Login | Terapkan tema v2 + sentuhan selektif Piko pada `/rsvp`, `/bill`, `/share`, `/login`, dan pastikan nol PII serta keterbacaan optimal di WebView WhatsApp. |
| **Fase 4: Video Marketing** | `IMP-8` Produksi 2 Video HyperFrames + Embed Web | Scaffold `marketing/video/`, buat & render Video Promo 28 dtk (9:16) + Explainer Mini Soccer 52 dtk (9:16 & 16:9) + thumbnail + audio `id-ID` + subtitle baked-in, lalu pasang versi web `< 5 MB` di `apps/web/public/media/` untuk lazy-load di *Tanya Piko* & Landing Page. |

---

## 7. Gerbang Verifikasi Wajib Sebelum Deploy

1. **Backend:** `cargo test --workspace` (0 gagal) & `cargo check --target wasm32-unknown-unknown -p petepete-api` (0 warning).
2. **Frontend:** `npm run check:web` (0 error/warning), `npm run test:web` (100% lulus), `npm run build:web` sukses.
3. **E2E Lokal (Wrangler):** `e2e_full_suite.mjs`, `e2e_session_revision.mjs`, `e2e_admin_settings.mjs`, plus skenario baru `GET /api/dashboard` & `GET /api/activity` 100% lulus.
4. **Visual & Aksesibilitas:** Uji Desktop `1440px` & Mobile `390px` di tema **Terang** dan **Malam**, verifikasi ikon SVG Top Nav / Bottom Nav / Hero / Aktivitas, serta verifikasi zero em-dash dan zero PII pada tautan publik.
5. **Video QA:** `npx hyperframes check --safe-zone tiktok` lulus, loudness `-14 LUFS`, ukuran versi web `< 5 MB`.
6. **Urutan Deploy Produksi:** Selalu deploy **API Worker (`petepete-api-prod`) terlebih dahulu**, baru **Web Pages (`petepete`)**, lalu verifikasi `/api/health` HTTP 200 dan bundle terbaru live di `https://petepete.zaycho.id`.
