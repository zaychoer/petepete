---
id: WF-22
title: Merancang pengalaman Tanya Piko, Landing Page interaktif, dan penyelarasan tautan publik
status: closed
labels:
  - wayfinder:grilling
parent: WF-18
assignee: zaycho
blocked_by:
  - WF-20
---

## Question

Berdasarkan sistem visual di [Menetapkan sistem identitas visual Petepete v2, kalibrasi warna WCAG AA, logo PWA, dan peran domain Piko](./0020-sistem-identitas-visual-v2-wcag-logo-dan-peran-piko.md), tetapkan desain seluruh titik interaksi Piko dan permukaan publik:

1. **Isi & Alur Laci "Tanya Piko" di Aplikasi Host:** Fitur apa saja yang masuk ke dalam Fluid Sheet *Tanya Piko*: (a) Penjelasan visual perbedaan *Dana di Bendahara* vs *Perlu Diganti* vs *Saldo Kas Grup* memakai angka nyata grup saat ini, (b) Kalkulator patungan cepat (bagi rata + tarif tetap) tanpa mengubah buku kas, (c) Pemutar video tutorial singkat, dan (d) pintasan konteks (*Buat Grup* / *Buat Sesi* / *Input Tabel Kas*)?
2. **Pengalaman Demo Interaktif Bareng Piko di Landing Page (`/`):** Bagaimana meng-upgrade simulator yang sudah ada di `HomePage.svelte` menjadi pengalaman interaktif bergaya cerita bareng Piko (pilih skenario Mini Soccer / Futsal / Acara Vila, ubah jumlah peserta/biaya/penalang, lihat pose Piko berubah dari `piko` -> `hitung` -> `sukses`, lihat preview tautan WA, lalu CTA daftar/masuk)?
3. **Penyelarasan Halaman Publik (`/rsvp/:token`, `/bill/:token`, `/share/:token`) & Login:** Bagaimana menerapkan logo baru, palet Deep Teal/Oranye, serta sentuhan ringan Piko (mis. `sukses.webp` saat tagihan berstatus *Lunas* atau setelah berhasil kirim RSVP) sambil menjaga 100% bebas PII, bobot bundle ringan, dan keterbacaan instan di WebView WhatsApp.

## Resolution

Keputusan pengalaman Piko, Landing Page interaktif, permukaan publik, dan aset preview link disahkan:

1. **Fluid Sheet "Tanya Piko" di Aplikasi Host (4 Modul Fokus):**
   - **Kenapa saldo berbeda?** (`hitung.webp`): Penjelasan visual memakai **angka nyata** dari grup/dashboard Host saat ini (*Dana di Bendahara*, *Perlu Diganti*, *Kas Grup*, ditambah penjelasan bila masih ada tagihan terbuka).
   - **Kalkulator patungan cepat** (`hitung.webp` -> `sukses.webp`): Simulasi cepat *Bagi Rata* (dengan pilihan pembulatan Rp 1.000 / eksak) atau *Tarif Tetap* tanpa mengubah Buku Kas.
   - **Tonton panduan singkat**: Pemutar video Explainer Mini Soccer yang **lazy-load saat diklik** (nol beban muatan awal aplikasi).
   - **Pintasan aksi kontekstual**: `Buat Grup Baru` (di Beranda) atau `Buat Sesi` / `Input Tabel Kas (Sheet)` (di Detail Grup).
2. **Pengalaman Demo Interaktif Bareng Piko di Landing Page (`/`):**
   - Mempertahankan headline **`Patungan bareng, urusan uang nggak perlu ribet.`**, CTA utama **`Mulai Kelola Patungan`**, dan tombol sekunder **`Tonton Video 30 Detik`** (modal video promo lazy-load).
   - Kotak simulasi kanan di-upgrade dengan **3 skenario preset** (`Mini Soccer` tarif tetap Rp 50.000/orang + selisih Kas Grup, `Futsal Rutin` bagi rata + pembulatan Rp 1.000 + penalang, dan `Acara Vila` multi-biaya + porsi keluarga 2x).
   - Transisi **3 pose Piko** secara hidup: `piko.webp` (sapaan awal) -> `hitung.webp` (saat ubah jumlah peserta/metode) -> `sukses.webp` (saat klik **`Lihat Contoh Pesan WA`**).
   - Mendukung deep-link parameter URL **`?demo=minisoccer` / `?demo=futsal` / `?demo=vila`** sebagai tautan pendaratan dari CTA Video Marketing.
3. **Penyelarasan Halaman Publik (`/rsvp`, `/bill`, `/share`) & `/login`:**
   - Mengadopsi palet Deep Teal + Coral Deep AA (`#C23F0A`), wordmark lowercase `petepete`, dan logo baru di seluruh permukaan publik.
   - Sentuhan Piko dibuat selektif agar tetap ringan di WebView WhatsApp dan 100% bebas PII: `sukses.webp` (`56px`) pada konfirmasi pasca-kirim `/rsvp/:token`, status `Lunas` di `/bill/:token` (saat `Menunggu`/`Cicilan` tetap fokus penuh ke nominal & salin rekening), status semua lunas (`0 tagihan terbuka`) di `/share/:token`, serta sambutan singkat `piko.webp` di `/login`.
4. **Kartu Preview Tautan WhatsApp & Sosial Media (`og:image`):**
   - Menyediakan 1 gambar statis **`og:image` (`1200x630`, < 150 KiB)** di `apps/web/index.html` (logo `petepete`, maskot Piko, dan headline *"Patungan bareng, urusan uang nggak perlu ribet."*), sementara seluruh tautan publik `/rsvp`, `/bill`, `/share` tetap `noindex, nofollow` & bebas PII.
