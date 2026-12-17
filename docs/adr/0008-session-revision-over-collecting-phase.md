---
status: accepted
date: 2026-12-17
---

# Mempertahankan 3 Status Sesi dengan Revisi Tagihan (Tanpa Fase Pengumpulan DP Terpisah)

Di lapangan, Host sering mencatat biaya secara bertahap (misalnya sewa vila di awal lalu konsumsi di akhir acara) atau baru menyadari kesalahan input nominal maupun Penalang setelah sebagian peserta sudah membayar atau terpotong otomatis oleh talangan. Kami memutuskan mempertahankan 3 status Sesi (`draft -> billed -> settled`) dan menambahkan **Session Revision (Revisi Tagihan)** di dalam Sesi yang sama, alih-alih menambah status ke-4 (`open / collecting`) atau memaksa Host memecah revisi ke Sesi baru (*Biaya di Jalan*).

## Considered Options

1. **Tetap 3 status (`draft -> billed -> settled`) + Revisi Tagihan berbasis delta (Dipilih):** Host tetap menerbitkan tagihan berdasarkan pos biaya yang nyata (sehingga peserta selalu mendapat nominal transfer yang jelas), lalu dapat merevisi Pos Biaya maupun Peserta Sesi kapan saja pada Sesi `billed` maupun `settled` selama Grup masih aktif, dengan alasan revisi wajib (1 sampai 200 karakter).
2. **Menambah status ke-4 `open / collecting` (fase DP bebas sebelum final):** Menambah konsep baru yang membingungkan Host olahraga rutin maupun peserta (tidak ada angka porsi pasti saat mulai mengumpulkan dana) serta memperumit mesin state Sesi dan RSVP.
3. **Tetap mengunci Sesi terbit dan mengandalkan Sesi baru (`Biaya di Jalan`):** Tidak dapat memperbaiki kesalahan input pada Sesi asal (seperti salah nominal atau salah pilih Penalang) dan memecah Target Anggaran serta tautan tagihan peserta menjadi banyak Sesi.

## Consequences

- `Batalkan Tagihan` tetap dipertahankan khusus untuk kembali bersih ke `draft` saat belum ada pembayaran aktif (misalnya salah klik terbit atau ingin membuka kembali RSVP publik).
- Tombol `Biaya di Jalan` di dalam Tab Biaya Sesi yang sudah terbit digantikan oleh `Revisi Tagihan` sebagai satu jalur utama; pembuatan Sesi baru yang memang terpisah tetap dilakukan dari halaman Grup.
- `rounding_unit` tetap terkunci mengikuti nilai saat Sesi pertama kali diterbitkan agar aturan pembulatan tidak berubah di tengah jalan, sedangkan `target_budget` tetap dapat diedit terpisah kapan saja.
- Sesi berstatus `settled` yang direvisi akan otomatis kembali ke `billed` bila revisi memunculkan sisa tagihan baru, dan seluruh revisi dinonaktifkan saat Grup diarsipkan.
