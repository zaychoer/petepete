---
id: WF-13
title: Menetapkan interaksi Revisi Tagihan dengan alokasi FIFO dan Penggantian Talangan
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by:
  - WF-12
---

## Question

Menetapkan batas keamanan dan aturan rekonsiliasi ketika **Revisi Tagihan** (berdasarkan aturan delta & ledger pada [Merumuskan aturan kalkulasi delta dan pembukuan append-only 3-akun saat Revisi Tagihan](./0012-aturan-kalkulasi-delta-dan-ledger-revisi-tagihan.md)) menyentuh kredit talangan yang efeknya sudah merambat ke luar Sesi asal:

1. **Interaksi dengan alokasi FIFO (`bill_credit_allocations`):** Saat Sesi asal diterbitkan, kelebihan talangan Budi (`session_excess_talangan > 0`) mungkin sudah otomatis memotong tagihan lama Budi di Sesi sebelumnya dan mengubah status Sesi lama menjadi `settled`. Jika Sesi asal direvisi sehingga kelebihan talangan Budi menyusut atau hilang (mis. salah pilih Penalang atau biaya porsi Budi naik):
   - Apakah seluruh `bill_credit_allocations` dari Sesi asal ditarik balik lalu dihitung ulang secara atomik dalam satu batch revisi (termasuk mengembalikan Sesi lama dari `settled -> billed` bila tagihan lamanya terbuka kembali)?
   - Bagaimana bila Sesi lama sendiri sudah pernah direvisi atau punya pembayaran lanjutan?
2. **Interaksi dengan `Penggantian Talangan` (`Reimbursement`) yang sudah terlanjur keluar:** Jika Bendahara sudah sempat mentransfer uang fisik dan mencatat `Reimbursement` Rp 300.000 ke Budi, lalu Sesi direvisi sehingga hak ganti Budi turun jadi Rp 100.000 (atau hilang karena salah pilih Penalang):
   - Opsi A: Tetap izinkan Revisi dengan peringatan eksplisit; selisih Rp 200.000 otomatis membuat saldo buku kas Budi negatif (hutang ke Bendahara/Grup) yang tampak jelas di ringkasan saldo & tagihan.
   - Opsi B: Blokir Revisi dan wajibkan Host me-`Reversal` transaksi `Reimbursement` terkait terlebih dahulu di Buku Kas.
   - Mana perilaku yang paling aman sekaligus paling praktis di lapangan?
3. **Interaksi dengan `prior_balance` Sesi lain yang terbit setelah Sesi asal:** Jika setelah Sesi A terbit, Host sudah menerbitkan Sesi B yang ikut memotong kredit saldo Budi dari Sesi A, apakah Revisi pada Sesi A tetap diizinkan (karena saldo `member:<id>` di ledger adalah saldo berjalan lintas sesi) atau dibatasi?

## Resolution

Keputusan disahkan dalam satu ronde:

1. **Rekonsiliasi FIFO atomik pada setiap `Revisi Tagihan`:** Dalam satu `D1Database::batch()` atomik yang sama dengan transaksi `session_revision`, sistem (a) menandai `reverted_at = now` pada seluruh `bill_credit_allocations` aktif yang memiliki `source_session_id = sid` sambil mengurangi `bills.fifo_credit_applied` dan memperbarui status tagihan serta status Sesi target (`settled -> billed` bila tagihan terbuka lagi, mengabaikan tagihan `void`); lalu (b) menghitung ulang dan menerapkan alokasi FIFO baru dari `session_excess_talangan` hasil revisi (termasuk untuk Penalang baru hasil koreksi) ke tagihan terbuka milik masing-masing Penalang di sesi lain (`ORDER BY created_at ASC`), lalu menyinkronkan status `settled`/`billed` pada seluruh Sesi terdampak.
2. **Interaksi dengan `Penggantian Talangan (Reimbursement)` yang sudah dibayarkan:** Revisi **tetap diizinkan** (tidak diblokir) agar catatan transfer fisik tidak dipaksa di-`Reversal` secara artifisial. API Pratinjau Revisi wajib mengembalikan peringatan eksplisit bila ada Penalang yang sudah menerima `Reimbursement` sehingga saldo akhirnya menjadi negatif di luar sisa tagihan sesi ini, dan Bendahara tetap dapat melakukan `Reversal` manual atas `Reimbursement` di Buku Kas jika transfer fisiknya memang dibatalkan.
3. **Interaksi dengan `prior_balance` Sesi yang lebih baru:** Revisi pada Sesi lama **tetap diizinkan** tanpa mengubah paksa baris `bills` milik Sesi yang lebih baru (menghindari efek domino lintas sesi). Saldo berjalan `member:<id>` di Buku Kas Grup tetap 100% akurat mencatat selisih lintas sesi, dan Pratinjau Revisi menampilkan peringatan eksplisit bila kredit anggota tersebut sebelumnya sudah sempat terpakai pada Sesi lain (Host dapat merevisi Sesi yang lebih baru tersebut secara terpisah bila ingin membuka kembali tagihannya).
