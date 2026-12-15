---
id: WF-9
title: Kurasi scope akhir MVP, monetisasi/pengingat web, dan rekomposisi backlog tiket terpadu
status: closed
labels:
  - wayfinder:grilling
parent: WF-1
assignee: zaycho
blocked_by:
  - WF-8
---

## Question

Bergantung pada cetak biru teknis dari [Menyelaraskan skema Cloudflare D1, kontrak API workers-rs, dan struktur UI Svelte SPA](./0008-skema-d1-kontrak-api-dan-struktur-ui-web-spa.md).

Menutup seluruh keputusan operasional dan menyusun spesifikasi final (PRD & Spec Teknis Terpadu + daftar Epic & Tiket MVP yang sudah direkonsiliasi) agar pas dengan kapasitas solo dev + AI ~8–12 minggu:

1. **Notifikasi & pengingat di Web-only (tanpa FCM native):** Apakah cukup menggunakan berbagi ke WhatsApp (`wa.me` untuk tagihan, pengingat personal, dan ringkasan sesi), kartu *"Ingatkan X orang"* di beranda host, serta ekspor kartu ringkasan sesi ke gambar PNG di sisi browser — atau perlu Web Push?
2. **Menutup pertanyaan terbuka tersisa dari `Petepete MVP`:**
   - Jadwal generate `Session` rutin: `H-3` tetap atau bisa diatur per `Schedule`?
   - Batas paket Gratis & aktivasi manual Host Pro (`PP-REL-04`): tetap dimasukkan sebagai flag ringan di MVP atau ditunda sepenuhnya ke P1?
   - Kebijakan privasi/S&K, pelacakan metrik validasi MVP di web (menggantikan metrik Play Store), dan target beta tertutup web (5–10 grup).
3. **Rekomposisi Epic, Story Point & Rencana Sprint:** Memetakan ulang daftar Epic dan tiket pengembangan (mengganti 42 tiket lama yang masih berbasis Flutter/Elixir/Xendit/WA OTP) menjadi backlog baru yang realistis untuk 8–12 minggu solo dev, lengkap dengan jalur kritis, dependensi, dan *Definition of Done* versi Web SPA + Rust + D1.

## Resolution

Seluruh keputusan operasional, kurasi scope akhir, dan rekomposisi backlog dikunci dan diterbitkan menjadi dokumen sumber kebenaran terpadu di [docs/PRD-dan-Spec-Teknis-Petepete-MVP.md](../docs/PRD-dan-Spec-Teknis-Petepete-MVP.md):

1. **Pengingat Web & kartu PNG *client-side* (menutup item kabut terakhir):** Mengandalkan tombol `wa.me` + *Salin Teks* (*Share Link*, *RSVP Link*, pengingat tagihan massal/personal *Bill Link*), kartu **"Ingatkan X orang"** (otomatis untuk tagihan terbuka > H+1), dan render kartu ringkasan sesi ke gambar PNG melalui **HTML5 Canvas 2D murni** di browser (`1080 × auto`, bebas PII, tombol *Unduh* + `navigator.share`). Web Push dan kartu PNG rekap bulanan ditunda ke P1.
2. **Penutupan 3 pertanyaan terbuka tersisa:**
   - `schedules.lead_days`: default **`H-3`**, dapat diatur per `Schedule` dalam rentang **1–7 hari**.
   - Paket Gratis/Host Pro: flag ringan `groups.plan` (`free | pro`, batas Gratis 1 grup aktif / 1 jadwal rutin / 20 peserta/sesi) dengan **aktivasi Pro manual** tanpa billing otomatis & tanpa pemotongan riwayat 3 bulan di MVP (kandidat pertama digeser bila mepet).
   - Beta & validasi web: beta tertutup **5–10 grup** (grup olahraga rutin + minimal 2–3 acara sekali jalan) di domain produksi Cloudflare, halaman publik Kebijakan Privasi & S&K (UU PDP + Google OAuth), serta 4 metrik inti (durasi buat sesi→terbit, jumlah tagihan terbit, median waktu menuju lunas, rasio akses tanpa login; gerbang P1: 30 grup aktif, retensi sesi ke-4 ≥ 60%).
3. **Backlog MVP terpadu & rencana sprint:** Direkomposisi dari 11 Epic / 42 Tiket (120 SP) lama menjadi **9 Epic, 32 Tiket, total 89 SP** (Fibonacci) dalam **5 sprint × 2 minggu = 10 minggu** (4 sprint bangun 19–20 SP/sprint + Sprint 5 11 SP + cadangan beta & perbaikan), lengkap dengan *Definition of Done* versi Web SPA + Rust + D1 (termasuk uji di HP Android kelas menengah bawah pada Chrome & WebView WhatsApp).
4. **Arsip sumber:** Kedua file sumber awal (`Petepete MVP — Spec Teknis & Tiket Pengembangan (1).md` dan `brainstroming.md`) tetap dipertahankan utuh sebagai referensi.
