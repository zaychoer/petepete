# Petepete

**Patungan bareng, urusan uang nggak perlu ribet.**

Petepete adalah aplikasi web (PWA) untuk mencatat patungan kelompok dan buku kas grup secara rapi, transparan, dan akurat hingga ke rupiah terakhir. Dirancang untuk komunitas rutin (Mini Soccer, Futsal, Badminton, Lari) maupun acara sekali jalan (Outing Vila, Makan Bareng, Bukber, Patungan Kado).

Live produksi: **https://petepete.zaycho.id**

---

## Mengapa Petepete?

Mengurus patungan lewat spreadsheet dan chat WhatsApp sering memicu masalah klasik: siapa yang menalangi duluan, siapa yang baru nyicil, berapa uang yang sedang dipegang bendahara, dan berapa saldo kas grup yang sebenarnya.

Petepete memisahkan **Dana di Bendahara**, **Hak Penggantian Penalang**, dan **Saldo Kas Grup** di atas **buku kas 3-akun double-entry** dalam Rupiah bulat (tanpa pecahan desimal yang bikin selisih), lalu menyajikan tautan publik yang bisa dibuka teman tanpa perlu login.

---

## Fitur Utama

### 1. Grup Rutin & Acara Sekali Jalan
- **Mode Grup Rutin** (olahraga/komunitas berkala) dengan **Jadwal Rutin Otomatis** berbasis RRULE (mingguan, 2 mingguan, bulanan) yang menyiapkan draf sesi otomatis sebelum jadwal main.
- **Mode Acara Sekali Jalan** (vila, liburan, bukber, kado) yang langsung membuat grup dan sesi awal sekaligus.
- **Manajemen Anggota & Tamu**: tambah anggota tetap atau tamu, atur bobot porsi bawaan (`0,5x`, `1x`, `1,2x`, `2x`), edit profil/nomor WA privat, nonaktifkan anggota tanpa menghapus histori keuangan, serta aktifkan kembali kapan saja.

### 2. RSVP Publik Tanpa Login
- Bagikan satu tautan `/rsvp/:token` ke WhatsApp agar anggota memilih status (**Ikut**, **Ragu**, **Tidak**) atau mendaftar sebagai tamu baru tanpa login dan tanpa membocorkan PII (email/nomor HP).
- Host dapat menghapus anggota tamu yang tidak hadir dari pengisian RSVP secara satuan maupun massal 1-klik (`Hapus N Tamu Tidak Hadir`), sekaligus membersihkan data tamu yatim secara otomatis dari daftar RSVP grup.

### 3. Kalkulasi Patungan Fleksibel & Akurat
- Catat banyak pos biaya dengan kategori, kuantitas x harga satuan, penalang masing-masing, serta cakupan **Semua Peserta** atau **Hanya Sebagian (Subset)**.
- Mendukung **Bagi Rata**, **Bobot Porsi**, maupun **Tarif Tetap Seragam / Biaya Kustom** per orang (mis. iuran flat Rp 50.000 per pemain).
- **Pratinjau & Terbitkan** menampilkan proyeksi bagian, potongan talangan, sisa tagihan, serta surplus (kelebihan masuk Kas Grup) atau defisit (kekurangan ditutup Kas Grup) sebelum tagihan diterbitkan secara atomik.

### 4. Revisi Tagihan & Peserta Susulan
- **Peserta Susulan 1-Klik**: tambahkan pemain walk-in yang belum terdata setelah tagihan terbit; tagihan langsung dibuat dan iurannya otomatis menambah saldo Kas Grup.
- **Mode Revisi Tagihan**: koreksi pos biaya, penalang, atau daftar peserta pada sesi yang sudah diterbit/lunas. Sistem menghitung delta ledger secara otomatis, membuka kembali tagihan bila nominal naik, membuat kredit `Perlu Diganti` bila peserta kelebihan bayar, serta melakukan rollback/rekonsiliasi FIFO kredit antar sesi bila diperlukan.

### 5. Buku Kas 3-Akun Double-Entry & Tabel Kas ala Google Sheet
- Setiap transaksi keuangan disegel dalam **3 akun seimbang** (`member:*`, `kas`, `holding`) dengan total penjumlahan seluruh entri selalu tepat `0`.
- **Pelunasan Cepat & Cicilan**: dukung pembayaran penuh (termasuk gestur geser-untuk-lunas + Undo 6 detik), cicilan bertahap, kelebihan bayar opt-in yang otomatis menjadi saldo `Perlu Diganti`, penggantian penalang, pengeluaran kas, dan koreksi melalui jurnal pembalik (tanpa menghapus jejak audit).
- **Input Tabel Kas ala Google Sheet**: migrasi catatan kas lama cukup dengan menyalin baris dari Google Sheet / Excel (`NO`, `TGL`, `KETERANGAN`, `JML`, `DEBIT`, `KREDIT`, `SALDO`) lalu tempel langsung ke tabel interaktif. Mendukung tanggal historis, baris saldo pindahan dengan Debit & Kredit sekaligus, serta tampilan **Tabel Kas** dan **Riwayat Detail** yang dilengkapi pagination dan kontainer scrollable.

### 6. Berbagi ke WhatsApp & Transparansi Publik
- **Tautan Tagihan Pribadi** (`/bill/:token`) berisi rincian porsi, status cicilan, histori revisi, dan tombol salin rekening/e-wallet/QRIS.
- **Tautan Ringkasan Grup** (`/share/:token`) menampilkan progres tagihan sesi, daftar saldo anggota, dan buku kas kronologis tanpa login dan bebas PII.
- **Generator Pesan WhatsApp** (ajakan RSVP, rekap massal, pengingat personal, pengingat H+1) serta **ekspor Kartu Ringkasan PNG** langsung dari browser.

### 7. Keamanan, Privasi (UU PDP), & Pengaturan Admin
- **Autentikasi Host**: Google OAuth 2.0 (PKCE + state HMAC-SHA256) dan Email OTP 6 digit (ZeptoMail / Resend / Brevo / Console dev).
- **Keamanan API**: cookie `HttpOnly` + `SameSite=Lax`, validasi `Origin` anti-CSRF, `Idempotency-Key` pada seluruh mutasi finansial, dan header privasi ketat (`no-referrer`, `noindex, nofollow`, `no-store`) pada semua endpoint publik.
- **Kepatuhan UU PDP**: fitur hapus akun permanen bagi Host dengan anonimisasi PII sambil tetap menjaga keseimbangan buku kas.
- **Halaman Admin (`/admin`)**: pengaturan dinamis kuota paket Gratis/Host Pro dan toggle status Host Pro (dibatasi `ADMIN_EMAILS`).

---

## Arsitektur & Tech Stack

| Lapisan | Teknologi |
| --- | --- |
| **Domain Core** | Rust crate murni (`crates/settlement_core`): kalkulasi pembagian, pembulatan, FIFO, revisi delta, RRULE, dan validasi ledger 3-akun |
| **Backend API** | Rust + Axum dikompilasi ke WebAssembly (`worker-build`) di **Cloudflare Workers** + cron terjadwal |
| **Database** | **Cloudflare D1 (SQLite)** dengan trigger integritas `sealed` ledger & indeks parsial idempotensi |
| **Frontend Web** | **Svelte 5** + TypeScript + **Vite 6** + **Tailwind CSS v4** + **daisyUI v5** di **Cloudflare Pages** (PWA) |
| **Observability** | Sentry (PII scrubbed sebelum dikirim) |

---

## Struktur Repositori

```text
petepete/
├── apps/
│   ├── api/                 # Cloudflare Worker API (Rust + Axum + D1)
│   │   ├── src/routes/      # Auth, groups, members, schedules, sessions, payments, ledger, rsvp, public, insights, admin
│   │   └── wrangler.toml    # Konfigurasi Worker, D1 binding, cron trigger
│   └── web/                 # Frontend SPA & PWA (Svelte 5 + Tailwind v4 + daisyUI v5)
│       ├── src/pages/       # Home, Login, GroupDetail, SessionWorkspace, PublicBill, PublicShare, PublicRsvp, Account, Admin
│       ├── src/components/  # Icon, Modal, PaginationBar, SwipeBillRow, SwapIcon, Toast
│       └── src/lib/         # api, whatsapp, kasSheet, pagination, summaryCardCanvas, motion, fluidPhysics, theme
├── crates/
│   └── settlement_core/     # Engine kalkulasi & ledger double-entry deterministik (pure Rust)
├── migrations/              # Skema D1 SQL (0001_init .. 0004_app_settings)
├── scripts/                 # Unit test helper frontend & E2E suites terhadap Wrangler lokal
├── DESIGN.md                # Panduan desain visual & komponen UI
├── GLOSSARY.md              # Kamus istilah domain Petepete
└── docs/                    # PRD, spesifikasi revisi tagihan, ADR, dan checklist kesiapan rilis
```

---

## Menjalankan di Lokal

### Prasyarat
- **Node.js** v20+ (disarankan v22/v26) & `npm`
- **Rust** toolchain stabil + target `wasm32-unknown-unknown` + `worker-build`
- **Wrangler CLI** (tersedia melalui `npm install`)

### 1. Instalasi Dependensi & Konfigurasi Env
```bash
npm install
cp .env.example apps/api/.dev.vars
```
Untuk pengembangan lokal, `EMAIL_PROVIDER=console` di `apps/api/.dev.vars` akan mencetak kode OTP 6 digit langsung ke log Wrangler.

### 2. Terapkan Migrasi D1 Lokal
```bash
npm run db:migrate:local
```

### 3. Jalankan Frontend & API Bersamaan
```bash
npm run dev
```
- Frontend Vite berjalan di `http://localhost:5173` (dengan proxy `/api/*` ke Worker lokal).
- Backend API Wrangler berjalan di `http://127.0.0.1:8787`.

---

## Pengujian

```bash
# Unit & integration tests Rust (settlement_core + API + skema SQLite/D1)
npm run test:rust

# Cek kompilasi WebAssembly untuk Cloudflare Workers
cargo check --target wasm32-unknown-unknown -p petepete-api

# Typecheck & unit test helper frontend (Rupiah, WhatsApp, parser Google Sheet, pagination)
npm run check:web
npm run test:web

# E2E suites terhadap Wrangler lokal (http://127.0.0.1:8787)
npm run test:e2e
node scripts/e2e_session_revision.mjs
node scripts/e2e_admin_settings.mjs
```

---

## Build & Deploy Produksi

Selalu terapkan urutan deploy berikut agar endpoint API terbaru sudah aktif sebelum frontend menggunakannya:

```bash
# 1. Terapkan migrasi D1 produksi (jika ada migrasi baru)
npm run db:migrate:prod

# 2. Deploy API Worker (petepete-api-prod)
cd apps/api && npx wrangler deploy --env production

# 3. Build & deploy frontend ke Cloudflare Pages (petepete)
cd ../..
npm run build:web
npx wrangler pages deploy apps/web/dist --project-name=petepete --branch=main
```

---

## Dokumentasi Terkait

- [DESIGN.md](./DESIGN.md): sistem desain, palet tema terang/gelap, dan pedoman UI.
- [GLOSSARY.md](./GLOSSARY.md): definisi istilah domain (Kas Grup, Dana di Bendahara, Talangan, Revisi Tagihan, dll.).
- [docs/PRD-dan-Spec-Teknis-Petepete-MVP.md](./docs/PRD-dan-Spec-Teknis-Petepete-MVP.md): spesifikasi produk dan arsitektur inti.
- [docs/SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md](./docs/SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md): spesifikasi alur revisi tagihan dan delta ledger.
- [docs/BETA-READINESS-CHECKLIST.md](./docs/BETA-READINESS-CHECKLIST.md): daftar periksa keamanan dan operasional rilis.
