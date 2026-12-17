---
id: WF-12
title: Merumuskan aturan kalkulasi delta dan pembukuan append-only 3-akun saat Revisi Tagihan
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by:
  - WF-11
---

## Question

Merumuskan aturan deterministik di `settlement_core` dan pencatatan Buku Kas 3-Akun (`member:<id>`, `kas`, `holding`) agar setiap **Revisi Tagihan** (mengikuti keputusan siklus hidup pada [Menentukan model siklus hidup Sesi, Revisi Tagihan, dan evaluasi fase DP awal](./0011-model-siklus-hidup-sesi-revisi-tagihan-dan-evaluasi-dp.md)) tetap 100% **append-only** dan seimbang **Rp 0** pada semua kasus lapangan:

1. **Strategi entri ledger saat Revisi:** Apakah Revisi membukukan satu transaksi `session_revision` (atau pasangan `reversal + re-issue`) yang hanya mencatat **selisih (delta)** terhadap `issued_txn_id` sebelumnya pada akun `member:<id>` dan `kas`, tanpa menyentuh transaksi `bill_payment` yang sudah pernah masuk?
2. **Dampak ke `Bill` tiap peserta (termasuk yang sudah `Lunas`):**
   - Jika `share` peserta naik melebihi `paid_amount + credit_applied + fifo_credit_applied`: bagaimana status `Bill` berubah (`paid -> partial` atau `unpaid`) dan bagaimana `amount_due` baru dihitung?
   - Jika `share` peserta turun sehingga `paid_amount` yang sudah dibayar melebihi kewajiban baru: bagaimana kelebihan bayar dicatat (apakah langsung menjadi saldo positif `member:<id> > 0` / *Perlu Diganti* agar bisa dipakai untuk sesi berikutnya atau dikembalikan manual, sementara status `Bill` tetap `paid`)?
   - Jika peserta dikeluarkan dari `is_billed` padahal ia sudah sempat membayar: apakah `Bill`-nya menjadi `void` dan seluruh uang yang sudah ia bayar otomatis menjadi saldo kredit (`Perlu Diganti`)?
   - Jika peserta baru ditambahkan ke `is_billed` saat revisi: apakah langsung lahir `Bill` baru dengan `bill_token` baru?
3. **Koreksi salah pilih Penalang (`Payer`):** Jika di awal Budi tercatat menalangi Rp 400.000 (sehingga Budi langsung `Lunas` + kredit `+Rp 300.000`), lalu saat revisi diganti ke Citra: bagaimana perhitungan delta memastikan kredit Rp 400.000 ditarik dari Budi (memunculkan kembali tagihan Budi sebesar porsinya) dan dipindahkan ke Citra (langsung memotong porsi Citra dan memberi kelebihan kredit ke Citra)?
4. **Dampak ke `Kas Grup` (`kas_delta`):** Jika pembulatan atau surplus `Custom Share` berubah turun (mis. dari `+Rp 6.000` jadi `+Rp 2.000`), bagaimana bila saldo `Kas Grup` saat ini sudah terpakai untuk `kas_expense` sehingga pengurangan `kas_delta` bisa membuat `Kas Grup` negatif? Apakah diblokir atau diperbolehkan dengan peringatan?
5. **Golden test cases:** Apa 5+ skenario angka eksak (termasuk skenario Outing multi-hari dan Mini Soccer salah Penalang) yang wajib menjadi golden unit tests di `settlement_core`?

## Resolution

Keputusan disahkan melalui diskusi dua ronde:

1. **Transaksi ledger `session_revision` berbasis delta neto:** Menambahkan `LedgerTxnKind::SessionRevision` (`session_revision`, wajib `reason`, `reverses_txn_id = NULL`) yang hanya membukukan selisih neto per akun terhadap efek kumulatif `session_issue` + seluruh `session_revision` sebelumnya pada Sesi yang sama (`delta(m) = net_baru(m) - net_lama(m)` untuk setiap `member:<id>`, `delta_kas = kas_delta_baru - kas_delta_lama` untuk `kas`), melewati akun bernilai `0`. Secara matematis `SUM(delta) = 0` selalu terpenuhi tanpa menyentuh baris `bill_payment` atau `holding`. Jika seluruh delta bernilai `Rp 0` (revisi non-nominal seperti edit nama/kategori/catatan pos biaya), sistem hanya mencatat riwayat revisi tanpa membuat baris `ledger_txns` kosong.
2. **Pembaruan `Bill` di tempat (stabilitas `bill_token` & `paid_amount`):** Baris `Bill` peserta lama diperbarui di tempat agar `bill_token` yang sudah dibagikan ke WhatsApp tidak pernah rusak/404:
   - `credit_applied_baru = min(share_baru, max(0, saldo_kredit_di_luar_sesi_ini) + talangan_baru)` (menghitung kredit lama dengan mengecualikan efek ledger sesi ini beserta pembayaran aktif milik sesi ini agar `paid_amount` tidak terhitung ganda).
   - `amount_due_baru = share_baru - credit_applied_baru`; `paid_amount` tetap utuh.
   - `remaining_due = max(0, amount_due_baru - paid_amount - fifo_credit_applied)`: jika `> 0`, status menjadi `partial` (bila `paid_amount + fifo_credit_applied > 0`) atau `unpaid` (bila `0`); jika `== 0`, status menjadi `paid`.
   - Kelebihan bayar (biaya turun di bawah `paid_amount`) maupun talangan susulan dari peserta yang sudah sempat lunas otomatis tercermin sebagai saldo positif `member:<id> > 0` (*Perlu Diganti*) di Buku Kas Grup.
3. **Peserta keluar & masuk saat Revisi:** Peserta yang dikeluarkan dari `is_billed` diubah `Bill`-nya ke `status = 'void'` (`share = 0`, tidak dihapus; pembayaran yang sudah masuk tetap utuh dan otomatis menjadi saldo positif `Perlu Diganti`). Bila dimasukkan kembali pada revisi berikutnya, baris `Bill` yang sama diaktifkan kembali (mempertahankan `bill_token` dan tautan `payments`). Peserta baru yang masuk `is_billed` langsung memperoleh baris `Bill` baru dengan `bill_token` baru.
4. **Invarian `Kas Grup >= Rp 0`:** Jika `delta_kas < 0` dan `saldo_kas_grup_saat_ini + delta_kas < 0`, revisi ditolak dengan pesan jelas agar Host mengoreksi `kas_expense` terkait terlebih dahulu.
5. **Proteksi Reversal & konsistensi `Batalkan Tagihan`:** Transaksi `session_revision` (sama seperti `session_issue`) dilarang di-reverse langsung dari Tab Buku Kas Grup; koreksi atas revisi dilakukan melalui **Revisi Tagihan** baru di Ruang Kerja Sesi. Jika Sesi pernah direvisi namun memiliki 0 pembayaran aktif lalu Host menjalankan `Batalkan Tagihan` (`cancel-issue`), sistem membalik penuh total efek bersih `session_issue` beserta seluruh `session_revision` milik Sesi tersebut sebelum mengembalikan Sesi ke `draft`.
6. **6 Golden Test Cases wajib di `settlement_core`:**
   - Outing multi-hari biaya naik setelah ada peserta lunas (`paid -> partial`, Sesi `settled -> billed`).
   - Peserta sudah transfer lunas Rp 100k lalu menalangi konsumsi Rp 200k di akhir (`Bill` tetap `paid`, saldo otomatis `+Rp 150.000`).
   - Salah pilih Penalang (Budi -> Citra: Budi balik `unpaid`, Citra jadi `paid` + saldo `+Rp 300.000`).
   - Biaya turun di bawah nominal yang sudah dibayar (`Bill` tetap `paid`, selisih jadi saldo `+Rp 20.000`).
   - Peserta dikeluarkan setelah bayar (`void` + kredit saldo) sekaligus peserta baru masuk (`Bill` baru `unpaid`).
   - Revisi non-nominal (delta `Rp 0`, tanpa baris ledger) & penolakan revisi yang menyebabkan `kas_balance < 0`.
