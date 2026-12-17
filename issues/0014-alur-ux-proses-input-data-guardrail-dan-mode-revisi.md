---
id: WF-14
title: Merancang alur UX proses input data, guardrail penerbitan, dan pengalaman mode Revisi
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by:
  - WF-11
---

## Question

Memperbaiki akar masalah di sisi **proses input data** pada UI Host (`SessionWorkspacePage`) selaras dengan model siklus hidup yang diputuskan di [Menentukan model siklus hidup Sesi, Revisi Tagihan, dan evaluasi fase DP awal](./0011-model-siklus-hidup-sesi-revisi-tagihan-dan-evaluasi-dp.md), agar Host tidak mudah salah urut atau keliru menerbitkan tagihan di awal, sekaligus membuat alur Revisi terasa jelas dan aman di layar ponsel (390px) maupun desktop:

1. **Alur input data selama status `Draf`:** Apakah urutan tab & ajakan aksi saat `Draf` perlu ditata ulang (mis. penekanan urutan alami `Peserta -> Pos Biaya -> Pratinjau & Terbitkan`) agar Host tidak buru-buru menekan `Terbitkan Tagihan` sebelum biaya & Penalang lengkap?
2. **Guardrail kontekstual sebelum `Terbitkan Tagihan`:** Peringatan ringan (non-blocking) apa yang perlu muncul di modal konfirmasi `Terbitkan Tagihan` untuk mencegah salah input dini, misalnya:
   - Tanggal selesai acara (`ends_at`) masih di masa depan (acara belum selesai),
   - Masih ada anggota yang belum menjawab RSVP,
   - Ada Penalang yang tercantum di Pos Biaya tetapi tidak ikut patungan atau nominalnya mencolok,
   - Hanya ada 1 pos biaya sementara `target_budget` jauh lebih besar?
3. **Pengalaman masuk & keluar mode Revisi Tagihan:** Saat Host menekan `Revisi Tagihan` pada sesi `Ditagih`/`Lunas`, apakah perubahan diedit dalam staging/draft revisi terlebih dahulu lalu dilihat **pratinjau perbandingan (Sebelum vs Sesudah)** per peserta sebelum klik `Terapkan Revisi` (dengan kolom **Alasan Revisi** wajib), agar Host bisa melihat persis siapa yang berubah dari `Lunas` menjadi kurang bayar atau dapat kredit sebelum mengonfirmasi?
4. **Penempatan aksi `Revisi Tagihan` vs `Batalkan Tagihan` di UI:** Karena tombol `Biaya di Jalan` di Tab Biaya digantikan oleh `Revisi Tagihan` ([Menentukan model siklus hidup Sesi, Revisi Tagihan, dan evaluasi fase DP awal](./0011-model-siklus-hidup-sesi-revisi-tagihan-dan-evaluasi-dp.md)), bagaimana UI menempatkan `Revisi Tagihan` (jalur utama di Tab Biaya & Ringkasan) dan `Batalkan Tagihan` (jalur rollback bersih khusus 0-pembayaran) agar Host langsung paham kapan memakai masing-masing tanpa tertukar?

## Resolution

Keputusan disahkan dalam satu ronde:

1. **Urutan tab & titik mendarat fase `Draf`:** Selama Sesi berstatus `draft`, urutan tab mengikuti alur kerja input nyata: **`Biaya (N)` -> `Peserta (M)` -> `Pratinjau & Terbitkan`**. Ketika Sesi Draf belum memiliki pos biaya (`cost_items.length === 0`), tab default otomatis membuka **`Biaya`** agar Host langsung mencatat pengeluaran. Setelah Sesi terbit (`billed` / `settled`), urutan tab kembali ke **`Ringkasan | Biaya | Peserta | Pemasukan`** (default `Ringkasan`).
2. **Ringkasan Penalang & guardrail penerbitan non-blocking:** Modal konfirmasi `Terbitkan Tagihan` menampilkan:
   - **Ringkasan Penalang eksplisit** (daftar nama Penalang, total yang ditalangi, dan proyeksi status langsung `Lunas` + hak `Perlu Diganti`) agar kesalahan memilih Penalang langsung terlihat sebelum terbit.
   - **4 peringatan kontekstual non-blocking** (muncul hanya saat relevan): (a) tanggal mulai/selesai acara masih di masa depan, (b) masih ada anggota dengan RSVP `Belum menjawab`, (c) ada Penalang yang tidak ikut patungan (`is_billed = false`), dan (d) total biaya masih di bawah 50% dari `Target Anggaran` bila diisi.
3. **Mode Revisi Staging + Pratinjau Perbandingan Sebelum vs Sesudah:**
   - Mengklik `Revisi Tagihan` mengaktifkan **Mode Revisi** dengan banner penanda atas (*"Mode Revisi · Perubahan belum disimpan ke Buku Kas"*), tombol `Batal Revisi` (dengan konfirmasi singkat bila sudah ada perubahan lokal), dan tombol utama `Tinjau & Terapkan Revisi`.
   - Selama Mode Revisi, Host bebas menambah/edit/hapus banyak **Pos Biaya** (termasuk ganti Penalang) di Tab Biaya dan mengubah **Peserta** (`Ikut Patungan`, `Bobot`, `Biaya Kustom`, tambah tamu cepat) di Tab Peserta secara lokal tanpa menulis ke Buku Kas satu per satu.
   - Menekan `Tinjau & Terapkan Revisi` membuka Fluid Sheet **Pratinjau Perbandingan (Sebelum vs Sesudah)** yang merinci perubahan per peserta (mis. `Lunas -> Cicilan +Rp 50.000`, `Lunas -> Menunggu`, atau `Perlu Diganti +Rp 150.000`), selisih `Kas Grup`, peringatan interaksi FIFO/`Reimbursement`/`prior_balance` bila ada, dan kolom wajib **Alasan Revisi** (1 sampai 200 karakter) sebelum commit atomik 1 kali.
4. **Penempatan aksi di Sesi terbit (tersembunyi bila Grup diarsipkan):** `Revisi Tagihan` menjadi tombol aksi utama di banner Tab **Biaya** (menggantikan `Biaya di Jalan`), banner Tab **Peserta**, dan header aksi Tab **Ringkasan**. `Batalkan Tagihan` tetap berada di disclosure bawah Tab **Ringkasan** dengan teks penjelas khusus rollback 0-pembayaran.
