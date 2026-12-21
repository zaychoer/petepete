---
id: WF-18
title: Peta Rebrand UI/UX Petepete v2, Logo, Maskot Piko, & Interactive Video Marketing
status: closed
labels:
  - wayfinder:map
parent: null
assignee: null
---

## Destination

Menghasilkan **paket spesifikasi terpadu dan keputusan terverifikasi** untuk:
1. Rebrand visual **Petepete v2** (logo baru, palet Deep Teal + Oranye Koral + Emas terkalibrasi WCAG AA di tema terang & gelap, serta peran dan aset maskot **Piko** berdasarkan `/Users/zaycho/Downloads/Petepete 2`).
2. Cetak biru migrasi UI/UX & kontrak API agregasi lintas grup (App Shell 4-tab + Bottom Nav mobile, Hero Saldo lintas grup, ikon kategori ilustratif, laci *Tanya Piko*, serta penyelarasan Landing Page & tautan publik tanpa memangkas satu pun fitur produksi yang sudah live).
3. Konsep, skrip storyboard, audio/narasi, dan rencana produksi **Interactive Video Marketing** (Video Promo 25-30 detik 9:16, Video Explainer Mini Soccer 45-60 detik 9:16 & 16:9, serta Pengalaman Demo Interaktif Bareng Piko di Landing Page `petepete.zaycho.id`).

## Notes

- **Sumber Prototipe & Aset Awal:** `/Users/zaycho/Downloads/Petepete 2` (`index.html`, `mobile.html`, `style.css`, `app.js`, `logo.png/webp`, `piko.png/webp`, `hitung.png/webp`, `sukses.png/webp`, `wallet.svg`, `Piko.mp4`).
- **Domain & Kosakata:** Manajemen patungan biaya kelompok & buku kas 3-akun Petepete (`Group -> Session` dengan `Schedule` opsional). Kosakata kanonis ada di [GLOSSARY.md](../GLOSSARY.md); perbarui secara inline bila istilah baru (seperti **Piko**) disahkan. Istilah baku wajib dipertahankan (*Dana di Bendahara*, *Kas Grup*, *Penggantian Talangan*, *Sesi*, *Revisi Tagihan*).
- **Fondasi Produksi yang Wajib Dipertahankan 100%:**
  - Stack: Svelte 5 + TypeScript + Tailwind CSS v4 + daisyUI v5 (Cloudflare Pages), Rust + Axum + `settlement_core` (Cloudflare Workers + D1 SQLite).
  - Seluruh fitur produksi aktif: Revisi Tagihan + FIFO, Tabel Kas & impor Google Sheet, Bobot Porsi / Subset / Tarif Tetap, Hapus Tamu RSVP tidak hadir, Aktivasi ulang & Edit Anggota, Scrollable + Pagination, UU PDP, dan Admin Settings.
  - Standar aksesibilitas [DESIGN.md](../DESIGN.md): kontras teks WCAG AA `>= 4.5:1`, kontrol UI `>= 3.0:1`, target sentuh `>= 44px`, dukungan Dark Mode (`petepete-dark`), dan `prefers-reduced-motion`.
- **Kesepakatan Awal (Ronde 1 & 2):**
  - Mengadopsi palet baru **Deep Teal + Oranye Koral + Emas** (terkalibrasi WCAG AA) untuk tema terang & gelap menggantikan *Court Emerald*.
  - Maskot **Piko** berperan sebagai maskot merek & panduan interaktif deterministik (zero-cost, bukan chatbot AI/LLM).
  - Host mendapat 4-tab global (**Beranda**, **Grup Saya**, **Buku Kas**, **Aktivitas**) + Bottom Nav mobile + Hero Saldo lintas grup, sedangkan halaman publik (`/rsvp`, `/bill`, `/share`) tetap fokus tanpa navigasi Host.
  - *Interactive Video Marketing* mencakup 2 paket video animasi (Promo 25-30 detik 9:16 dan Explainer Mini Soccer 45-60 detik 9:16 & 16:9) yang terhubung ke Pengalaman Demo Interaktif Bareng Piko di Landing Page `/`.
- **Konvensi tracker:** Local-markdown tracker di folder `issues/`. Tiket anak menyimpan `parent: WF-18` dan `blocked_by` pada frontmatter YAML.
- **Skills wajib per sesi:** Konsultasikan `grilling` dan `domain-modeling` untuk setiap tiket `wayfinder:grilling`; konsultasikan `antislop` / `better-colors` / `apple-design` saat mengkalibrasi UI/warna; konsultasikan `hyperframes` / `media-use` / `remotion-best-practices` saat memutuskan produksi video.

## Decisions so far

<!-- the index: one line per closed ticket, enough to judge relevance, then zoom the link for the detail the ticket holds -->

- [Riset teknis toolchain video marketing (HyperFrames vs Remotion), narasi audio Indonesia, dan audit aset Petepete 2](./0019-riset-toolchain-video-audio-dan-audit-aset-petepete-2.md): `logo.png` butuh padding aman (isi 74-76% di atas latar solid `#FAF9F7`) untuk PWA maskable & favicon 16px disederhanakan; `hitung.png/webp` butuh re-center (margin kanan 21.69%); palet dikalibrasi WCAG AA (`#C23F0A` CTA Coral terang, `#855D00` teks emas terang, `#2DD4BF`/`#FF7A45`/`#FFB800` di gelap `#0E1717`/`#142121`); HyperFrames `v0.9.75` dipilih untuk video MP4 (Demo `/` tetap Svelte 5), dengan scratch TTS `Damayanti (id_ID)` dan final via rekaman/HeyGen Free/`edge-tts` karena Kokoro tidak mendukung `id-ID`.
- [Menetapkan sistem identitas visual Petepete v2, kalibrasi warna WCAG AA, logo PWA, dan peran domain Piko](./0020-sistem-identitas-visual-v2-wcag-logo-dan-peran-piko.md): Disahkan Opsi A WCAG AA (CTA Coral `#C23F0A`/gelap `#FF7A45`, Brand Anchor Deep Teal `#003F40`/gelap `#2DD4BF`, Gold `#FFB800`), tipografi `Bricolage Grotesque` + `Figtree` + *zero nested cards* + Hero gradien hangat, wordmark lowercase `petepete`, PWA maskable 75% `?v=4` & favicon `p` emas, 6 ikon kategori ilustratif, serta definisi kanonis **Piko** di [GLOSSARY.md](../GLOSSARY.md) dengan 3 pose re-center dan aturan hadir/dilarang yang ketat.
- [Merancang arsitektur navigasi 4-tab, Hero Saldo lintas grup, Bottom Nav mobile, dan kontrak API agregasi](./0021-arsitektur-navigasi-4-tab-hero-saldo-dan-api-agregasi.md): Disahkan 4 route global Host (`/`, `/groups`, `/kas`, `/activity`) dengan Desktop Top Nav + Mobile Bottom Nav (tersembunyi di halaman publik & Ruang Kerja Sesi), lonceng Pengingat H+1, Hero 3 metrik real Buku Kas 3-Akun khusus grup aktif + toggle privasi `localStorage`, serta 2 endpoint agregasi hemat query (`GET /api/dashboard` & `GET /api/activity` cursor-paginated) non-breaking.
- [Merancang pengalaman Tanya Piko, Landing Page interaktif, dan penyelarasan tautan publik](./0022-pengalaman-tanya-piko-landing-interaktif-dan-tautan-publik.md): Disahkan 4 modul *Tanya Piko* (penjelasan saldo real, kalkulator cepat, video lazy-load, pintasan kontekstual), Demo Interaktif Landing Page `/` (3 skenario `Mini Soccer`/`Futsal`/`Vila`, transisi 3 pose Piko, preview WA, deep-link `?demo=...`), sentuhan Piko selektif di `/rsvp`/`/bill`/`/share`/`/login` (bebas PII), serta `og:image` statis `1200x630`.
- [Menentukan konsep, skrip storyboard, voiceover, dan engine produksi Interactive Video Marketing](./0023-konsep-storyboard-audio-dan-engine-video-marketing.md): Disahkan **HyperFrames** di `marketing/video/` (`30 fps` CFR, `-14 LUFS`, `1080x1920` & `1920x1080`, safe-zone check + thumbnail), storyboard 6-beat Video Promo 28 dtk (9:16) & 7-beat Explainer Mini Soccer 50-55 dtk (9:16 & 16:9), narasi `id-ID` modular (`edge-tts` `id-ID-GadisNeural` / tukar ke rekaman manusia atau HeyGen Free), 19 SFX offline + BGM ducked `-18 dB`, dan subtitle baked-in.
- [Membuat prototipe visual interaktif terpadu (Light/Dark Mode, 4-tab App Shell, dan Demo Piko)](./0024-prototipe-visual-terpadu-v2-light-dark-dan-demo-piko.md): Prototipe [prototype-petepete-v2.html](../docs/prototype-petepete-v2.html) + aset bersih/re-center (`docs/assets/petepete-v2/`) disahkan setelah dilengkapi ikon SVG pada Top Nav, Bottom Nav, Hero Saldo, dan baris Aktivitas (pill aktif `#FFF0E6`/`#C23F0A`), memvalidasi tema Terang/Malam WCAG AA, *Tanya Piko*, Demo Landing Page, dan halaman publik.
- [Menyusun spesifikasi terpadu dan backlog implementasi Rebrand Petepete v2 & Video Marketing](./0025-spesifikasi-terpadu-dan-backlog-rebrand-v2-dan-video.md): Spesifikasi handoff & backlog 4 fase (`IMP-1`..`IMP-8`) diterbitkan di [SPEC-REBRAND-UIUX-PIKO-DAN-VIDEO-MARKETING.md](../docs/SPEC-REBRAND-UIUX-PIKO-DAN-VIDEO-MARKETING.md) beserta pembaruan [DESIGN.md](../DESIGN.md) v2, strategi video web lazy-load `< 5 MB`, dan gerbang verifikasi produksi.

## Not yet specified

<!-- in-scope fog you can't ticket yet; graduates as the frontier advances -->

*(Kosong. Seluruh kabut telah lulus menjadi tiket atau diselesaikan; thumbnail video Reels/Shorts diselesaikan di tiket konsep Video Marketing.)*

## Out of scope

<!-- work ruled beyond the destination; closed, never graduates -->

- **Aplikasi mobile native (Android APK / iOS IPA):** Fokus tetap pada Web Responsive + PWA yang terasa seperti aplikasi native.
- **Integrasi payment gateway otomatis (QRIS dinamis / Virtual Account):** Pembayaran tetap manual dengan panduan rekening & pencatatan Host ([ADR-0002](../docs/adr/0002-manual-payment-first-skip-gateway.md)).
- **Chatbot AI berbasis LLM untuk maskot Piko:** Piko tetap deterministik dan *zero-cost* agar cepat serta bebas biaya API per pertanyaan.
- **Pemangkasan fitur produksi yang sudah live:** Rebrand ini adalah evolusi visual, navigasi, dan pemasaran di atas seluruh kapabilitas produksi yang sudah berjalan.
