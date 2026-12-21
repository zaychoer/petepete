---
id: WF-21
title: Merancang arsitektur navigasi 4-tab, Hero Saldo lintas grup, Bottom Nav mobile, dan kontrak API agregasi
status: closed
labels:
  - wayfinder:grilling
parent: WF-18
assignee: zaycho
blocked_by:
  - WF-20
---

## Question

Setelah sistem visual terkunci di [Menetapkan sistem identitas visual Petepete v2, kalibrasi warna WCAG AA, logo PWA, dan peran domain Piko](./0020-sistem-identitas-visual-v2-wcag-logo-dan-peran-piko.md), tetapkan arsitektur navigasi dan data untuk aplikasi Host:

1. **Struktur Navigasi App Shell (Desktop Top Nav & Mobile Bottom Nav):** Mengunci 4 tab utama Host (**Beranda**, **Grup Saya**, **Buku Kas**, **Aktivitas**), posisi tombol *Tema Terang/Malam*, *Akun*, *Admin* (khusus `is_admin`), dan *Notifikasi / Pengingat H+1*, serta aturan kapan Bottom Nav disembunyikan (mis. di halaman publik `/rsvp`, `/bill`, `/share`, `/login`, dan saat modal/workspace fokus).
2. **Hero Saldo Lintas Grup & Privasi Nominal:** Memastikan definisi angka pada Hero Beranda selaras 100% dengan Buku Kas 3-Akun (*Total Saldo Kas Grup*, *Dana di Bendahara*, *Perlu Diganti*, dengan tombol sembunyikan nominal `Rp ••••••` yang tersimpan di `localStorage`). Bagaimana menangani grup yang berstatus `archived` (dikeluarkan dari agregasi aktif atau opsional)?
3. **Tab Global "Buku Kas" & "Aktivitas" serta Aksi Cepat "+ Catat Kas":** Bagaimana pengalaman tab global ini berdampingan dengan Tab **Buku Kas** di dalam masing-masing grup (termasuk **Input Tabel Kas ala Google Sheet** dan **Tabel Kas + Pagination** yang baru dirilis) tanpa membuat navigasi membingungkan?
4. **Kontrak Backend API Agregasi & Biaya Baca D1:** Merancang endpoint hemat query D1 (mis. `GET /api/dashboard` atau `GET /api/ledger/overview` yang hanya mengagregasi grup aktif milik Host terautentikasi dengan batas pagination) agar tetap jauh di bawah kuota Free/Paid D1 dan menjaga isolasi antar-grup.

## Resolution

Keputusan arsitektur navigasi dan agregasi data lintas grup disahkan:

1. **Struktur Navigasi App Shell (4 Route Global, Desktop Top Nav, Mobile Bottom Nav, & Lonceng Pengingat):**
   - 4 tab utama Host: **Beranda** (`/`), **Grup Saya** (`/groups`), **Buku Kas** (`/kas`), dan **Aktivitas** (`/activity`).
   - **Desktop (`>= 920px`):** 4 tab tampil di Top Nav tengah; sisi kanan memuat tombol *Tema Terang/Malam*, lonceng *Pengingat H+1* (dengan indikator bila ada tagihan terbuka >24 jam lintas grup aktif), tombol *Admin* (khusus `is_admin`), *Akun*, dan *Keluar*.
   - **Mobile (`< 920px`):** 4 tab pindah ke **Bottom Navigation Bar** (`.pt-bottom-dock` fixed bottom dengan *safe-area inset*), menjaga Top Header mobile tetap ringkas (wordmark `petepete`, *Tema*, lonceng *Pengingat*, dan *Akun*).
   - **Aturan sembunyi Bottom Nav:** Disembunyikan pada seluruh halaman publik (`/rsvp/:token`, `/bill/:token`, `/share/:token`), `/login`, `/privacy`, `/terms`, serta **Ruang Kerja Sesi (`/g/:gid/s/:sid`)** agar Host punya ruang layar penuh saat operasional di lapangan.
2. **Hero Saldo Lintas Grup & Privasi Nominal:**
   - Menampilkan 3 metrik akurat dari Buku Kas 3-Akun produksi (`ledger_entries`) lintas grup **aktif**: **Total Saldo Kas Grup**, **Dana di Bendahara**, dan **Perlu Diganti** (selaras istilah [GLOSSARY.md](../GLOSSARY.md), bukan rumus dummy `cash + debt`).
   - Toggle sembunyikan nominal (`Rp ••••••`) disimpan di `localStorage` (`petepete_hide_amounts`) dan konsisten di Hero maupun daftar grup/kas.
   - **Grup Diarsipkan (`status = 'archived'`)** dikecualikan dari total Hero aktif dan tetap dapat diakses lewat filter `Diarsipkan` di tab **Grup Saya**.
3. **Pembagian Peran Tab Global (`/kas`, `/activity`) vs Detail Grup (`/g/:gid`):**
   - **`/kas`:** Hero Saldo lintas grup + ringkasan saldo per grup + mutasi kas lintas grup (filter grup & jenis) + aksi cepat **`+ Catat Kas`** (memilih grup di Fluid Sheet) serta pintasan **`Input Tabel Kas (Sheet)`** ke grup terpilih.
   - **`/activity`:** Feed kronologis seluruh transaksi lintas grup dengan filter (`Semua` / `Masuk` / `Keluar` / per grup) + scrollable pagination; ketuk baris langsung membuka Grup/Sesi terkait.
   - **`/g/:gid`:** Tetap menjadi ruang kerja lengkap per grup (Sesi, Buku Kas + Tabel Kas Google Sheet, Anggota + Aktivasi/Edit, Jadwal Rutin, Pengaturan) dengan Hero Saldo khusus grup tersebut di bagian atas.
4. **Kontrak Backend API Agregasi Hemat Query D1 (Non-Breaking):**
   - **`GET /api/dashboard`** (Host-only, scoped `user_id` + `role = 'host'` + `is_active = 1`): 4 query SQL terindeks mengembalikan `totals` (agregasi grup aktif), `groups` (diperkaya `member_count`, `kas_balance`, `treasury_balance`, `total_to_reimburse`, `open_bills_count`, `active_schedules_count`), `recent_activity` (20 transaksi terbaru lintas grup aktif), dan `overdue_reminders` (ringkasan tagihan H+1 lintas grup aktif).
   - **`GET /api/activity?group_id=&direction=&kind=&cursor=&limit=30`**: endpoint cursor-paginated lintas grup untuk `/kas` dan `/activity` dengan isolasi ketat grup milik Host. Endpoint lama `/api/groups` tetap dipertahankan 100% kompatibel.
