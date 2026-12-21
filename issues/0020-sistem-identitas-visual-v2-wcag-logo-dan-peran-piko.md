---
id: WF-20
title: Menetapkan sistem identitas visual Petepete v2, kalibrasi warna WCAG AA, logo PWA, dan peran domain Piko
status: closed
labels:
  - wayfinder:grilling
parent: WF-18
assignee: zaycho
blocked_by:
  - WF-19
---

## Question

Berdasarkan hasil audit aset & rasio kontras pada [Riset teknis toolchain video marketing (HyperFrames vs Remotion), narasi audio Indonesia, dan audit aset Petepete 2](./0019-riset-toolchain-video-audio-dan-audit-aset-petepete-2.md), tetapkan fondasi sistem desain dan merek Petepete v2:

1. **Palet Warna Semantik Light & Dark Mode (WCAG AA):** Memilih kombinasi resmi peran warna daisyUI (`primary`, `secondary`, `accent`, `success`, `warning`, `info`, `error`, `base-100/200/300`) dari keluarga **Deep Teal + Oranye Koral + Emas + Krem Hangat** yang lolos WCAG AA `>= 4.5:1` di tema terang maupun **Lapangan Malam (Dark Mode)**. Apakah tombol aksi utama memakai **Deep Teal** atau **Oranye Gelap Terkalibrasi**?
2. **Tipografi & Bahasa Permukaan:** Apakah tetap mempertahankan `Bricolage Grotesque` + `Figtree` dengan `tabular-nums` dan *Flattened Inset Paper Ledger* (`0.5px` hairline) dari `DESIGN.md`, atau mengadopsi gaya kartu membulat (`20px-22px`) + Hero gradien hangat dari prototipe `Petepete 2` (atau perpaduan keduanya)?
3. **Logo, Wordmark, Favicon, PWA Icons, & Ikon Kategori:** Menentukan aturan pemasangan `logo.webp/png` di header (`petepete` lowercase vs `Petepete`), penambahan padding zona aman untuk `icon-maskable`, serta pengadopsian 4+ ikon kategori ilustratif warna-warni (Mini Soccer/Futsal, Liburan/Vila, Badminton, Kado, Makan/Bukber, Lainnya).
4. **Identitas Domain & Batas Kemunculan Maskot Piko:** Mengunci definisi kanonis **Piko** untuk `GLOSSARY.md` (maskot & panduan deterministik), titik kemunculan wajib vs terlarang (mis. hadir di Hero, *Tanya Piko*, Empty State, dan Selebrasi Lunas; tidak mengganggu form cepat input biaya/pembayaran), serta nada suara copywriting Piko.

## Resolution

Keputusan disahkan secara bulat dengan pembaruan kosakata kanonis **Piko** di [GLOSSARY.md](../GLOSSARY.md):

1. **Palet Warna Semantik WCAG AA (Opsi A, Terang & Gelap):**
   - **Tema Terang (`petepete`):**
     - `base-200` (kanvas): `#FAF9F7`, `base-100` (permukaan): `#FFFFFF`, `base-300` (hairline): `#E6E2DA`, border kontrol interaktif: `#8A867E` (`3.63:1`).
     - `base-content`: `#242321` (`15.70:1`), `muted`: `#66635E` (`5.98:1`).
     - **CTA Utama (`primary`):** **Coral Deep AA `#C23F0A`** (`5.24:1` dengan `#FFFFFF`, hover `#A63407`). `#EF5516` dibatasi hanya untuk aksen grafis/ikon non-teks (`>= 3.0:1`).
     - **Brand Anchor (`secondary` / navigasi / Piko):** **Deep Teal `#003F40`** (`11.76:1` dengan `#FFFFFF`, hover `#004646`).
     - **Emas (`gold-surface`):** `#FFB800` khusus permukaan badge berteks gelap `#242321` (`9.05:1`) atau `#003F40` (`6.78:1`); teks/ikon `warning` terang memakai `#855D00` (`5.89:1`).
     - Permukaan tematik: Hero Cream `#FFF2DB -> #FFD2A3`, Laci Piko Mint `#E6F9F5` (berteks `#003F40` = `10.77:1`). Status `success` `#0E6B47`, `info` `#0B5E75`, `error` `#B91C1C`.
   - **Tema Gelap (`petepete-dark` / Lapangan Malam):**
     - `base-200`: `#0E1717`, `base-100`: `#142121`, `base-300`: `#243838`, border kontrol: `#627A77` (`3.60:1`).
     - `base-content`: `#F2F7F6` (`15.29:1`), `muted`: `#9EB0AE` (`7.31:1`).
     - **CTA Utama:** **Coral Malam `#FF7A45`** berteks `#1A0B04` (`7.43:1`); **Brand Anchor:** **Teal Malam `#2DD4BF`** berteks `#062121` (`9.04:1`); **Emas / Warning:** `#FFB800` (`9.54:1`).
     - Permukaan Hero gelap memakai gradien `#162C2C -> #261D17`; badge lunak memakai `#163333` (`#5EEAD4`), `#331B12` (`#FFA07A`), `#2E240B` (`#FFD166`); `success` `#4ADE9B`, `info` `#5AC8FA`, `error` `#FF736B`.
2. **Tipografi & Bahasa Permukaan:**
   - Mempertahankan **`Bricolage Grotesque`** (display/judul) + **`Figtree`** (body) + `tabular-nums` (angka Rupiah) + `font-mono` (rekening/OTP) serta disiplin *single elevation / zero nested cards* (`0.5px` hairline) dari [DESIGN.md](../DESIGN.md).
   - Mengadopsi kanvas hangat `#FAF9F7`, radius kartu `18px-20px`, serta **Hero Saldo bergradien hangat** (terang & gelap) dari prototipe `Petepete 2`.
3. **Standar Logo, Wordmark, Favicon, PWA Icons, & Ikon Kategori Grup:**
   - **Header Wordmark:** Ikon `logo.webp` (`36-40px`) + teks **`petepete`** (lowercase bold, `#003F40` di tema terang / `#F2F7F6` di tema gelap).
   - **PWA `icon-maskable` (`192/512`):** Bersihkan noise alpha tepi `logo.png`, skala konten ke **75%** di tengah latar solid `#FAF9F7`, perbarui seluruh ikon PWA & `apple-touch-icon` dengan cache-busting `?v=4` dan pembaruan versi cache `sw.js`.
   - **Favicon `16x16` & `32x32`:** Varian disederhanakan berupa **lingkaran emas `#FFB800` + huruf `p` Deep Teal `#003F40`** (identik dengan inti logo dan lencana topi Piko).
   - **Ikon Kategori Grup (`.tile`):** Set **6 ikon kategori ilustratif SVG** berlatar pastel adaptif (terang & gelap): Mini Soccer/Futsal, Badminton, Lari/Olahraga, Liburan/Vila, Makan/Bukber, dan Kado/Lainnya.
4. **Identitas Domain, Kemunculan, Pose, & Suara Maskot Piko:**
   - **GLOSSARY.md:** Istilah kanonis **Piko** ditambahkan (maskot & pemandu interaktif deterministik tanpa AI/LLM).
   - **Titik wajib hadir** (setelah `hitung` & `sukses` di-trim dan di-recenter): Hero Saldo Beranda (`piko` + pill `Tanya Piko`), Laci *Tanya Piko* (`piko`/`hitung`/`sukses`), Demo Interaktif Landing Page `/`, Empty state grup/sesi kosong (`piko`), dan momen selebrasi *Lunas* / konfirmasi RSVP (`sukses`).
   - **Titik dilarang hadir:** Form input biaya/pembayaran, baris daftar tagihan/peserta, dan tabel Buku Kas agar alur operasional 30 detik tetap bebas distraksi.
   - **Nada suara & animasi:** Bahasa santai, ramah, lugas ala teman satu grup (sapaan `"aku"`/`"kamu"`, maksimal 2 baris singkat). Cukup menggunakan **3 pose yang sudah ada** (`piko`, `hitung`, `sukses`) tanpa pose ke-4, dengan micro-animation halus yang otomatis mati saat `prefers-reduced-motion` aktif.
