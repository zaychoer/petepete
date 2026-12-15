---
id: WF-6
title: Merancang alur pembayaran manual, cicilan bertahap, dan arus Perlu Diganti di atas double-entry ledger
status: closed
labels:
  - wayfinder:grilling
parent: WF-1
assignee: zaycho
blocked_by:
  - WF-4
  - WF-5
---

## Question

Bergantung pada hasil [Menyatukan model domain Group-Event-Session dan menyeleksi fitur acara dari brainstroming.md](./0004-model-domain-terpadu-dan-adopsi-fitur-acara.md) dan [Merumuskan aturan mesin kalkulasi settlement_core (biaya kustom, subset, bobot, dan pembulatan ke kas)](./0005-aturan-mesin-kalkulasi-settlement-core.md).

Karena Payment Gateway di-skip di MVP ([ADR-0002](../docs/adr/0002-manual-payment-first-skip-gateway.md)), seluruh pelunasan dicatat secara manual oleh host/bendahara. Putuskan desain arus kas, status tagihan, dan entri double-entry ledger-nya:

1. **Pelunasan penuh vs cicilan bertahap (*partial payments*):** Apakah di MVP satu tagihan (`bill`) bisa dibayar lewat banyak catatan `payments` (cicilan tahap 1, 2, dst. dengan metode `Transfer Bank`, `Tunai`, `E-Wallet / QRIS`, `Lainnya`), dan bagaimana status tagihannya (`Menunggu`, `Cicilan`, `Lunas`, `Perlu Diganti`) serta state machine sesi yang menyertainya?
2. **Entri double-entry ledger per kejadian:** Rumuskan pasangan debit (−) dan kredit (+) pada akun `member:<id>` dan `kas` untuk setiap kejadian: (a) tagihan sesi diterbitkan, (b) peserta membayar cicilan atau lunas ke host/bendahara, (c) host mengembalikan uang talangan ke penalang (*reimbursement*), dan (d) koreksi/pembatalan lewat *reverse txn* dengan alasan wajib (beserta batas waktu atau hak pembatalan).
3. **Kredit carry-over vs Arus *Perlu Diganti*:** Di grup rutin, penalang yang saldonya positif bisa membawa kreditnya ke sesi berikutnya; di acara sekali jalan, penalang ingin melihat nominal yang **Perlu Diganti** sekarang juga. Bagaimana menyatukan keduanya di atas saldo ledger yang sama agar tidak terjadi pencatatan ganda — termasuk kasus saat anggota yang masih punya tagihan sesi lama menalangi biaya pada sesi baru?
4. **Pengalaman halaman tagihan peserta tanpa gateway:** Apa yang dilihat peserta saat membuka link tagihan pribadi (rincian pos biaya, sisa tagihan/progres cicilan, informasi rekening/e-wallet/QRIS statis host yang diset di pengaturan grup, tombol salin nominal & konfirmasi via WA)?

## Resolution

Keputusan arus kas manual, cicilan bertahap, dan buku kas dikunci melalui diskusi dua ronde ([ADR-0005](../docs/adr/0005-three-account-double-entry-ledger.md), kosakata diperbarui di [GLOSSARY.md](../GLOSSARY.md)):

1. **Cicilan bertahap (*partial payments*) & status `Bill`:**
   - Satu `Bill` per peserta `billed = true` per `Session` dapat menerima 1 atau banyak `Payment` manual (metode: `Transfer Bank`, `Tunai`, `E-Wallet / QRIS`, `Lainnya`, plus tanggal & catatan opsional).
   - UX menyediakan shortcut 1-klik **"Tandai Lunas"** (membuat 1 `Payment` sebesar sisa tagihan) dan **"Catat Cicilan"** (nominal parsial).
   - 4 status `Bill`: **`Menunggu`** (`unpaid`), **`Cicilan`** (`partial`), **`Lunas`** (`paid` — terbayar penuh atau `amount_due = 0` tertutup kredit/talangan), dan **`Dibatalkan`** (`void`).
   - Validasi ketat: **`0 < nominal <= (amount_due − paid_amount)`** per `Payment` (mencegah salah ketik & konsisten dengan penundaan deposit/top-up ke P1).

2. **Double-entry ledger 3-akun (`member:<id>`, `kas`, `holding`) & 5 jenis transaksi *append-only* (`SUM = 0`):**
   - **`member:<id>`**: saldo hak/kewajiban pribadi anggota (`< 0` punya tagihan, `> 0` kredit / *Perlu Diganti*, `0` impas — termasuk Host).
   - **`kas`**: saldo kas bersama Grup (`+` surplus pembulatan & surplus `Custom Share`).
   - **`holding` (*Dana di Bendahara*)**: dana penampungan yang dipegang Host/Bendahara (di UI ditampilkan sebagai `−saldo(holding)`).
   - 5 jenis transaksi atomik:
     1. **`session_issue`**: `−share` ke tiap `member:peserta`; `+cost` ke tiap `member:penalang`; `+kas_delta` ke `kas`.
     2. **`bill_payment`**: `+nominal` ke `member:peserta`; `−nominal` ke `holding`.
     3. **`reimbursement`**: `−nominal` ke `member:penalang`; `+nominal` ke `holding` — validasi cukup **`0 < nominal <= saldo(member:penalang)`** (tidak diblokir oleh saldo `holding`, dengan catatan ramah di UI bila `Dana di Bendahara` sementara negatif). Transfer langsung peserta→penalang dicatat lewat dua aksi ini (efek bersih ke `holding` = Rp0).
     4. **`kas_expense`**: `−nominal` ke `kas`; `+nominal` ke `holding` — validasi `0 < nominal <= saldo(kas)` + keterangan wajib.
     5. **`reversal`**: transaksi baru bertanda kebalikan 100% dari transaksi asal (`reverses_txn_id` + alasan wajib, maks 1 kali reverse per transaksi).

3. **State machine `Session` & aturan pembatalan:**
   - Siklus `Session`: **`draft`** → **`billed`** (*Ditagih*) ↔ **`settled`** (*Selesai*, otomatis saat seluruh `Bill` `paid`, otomatis kembali ke `billed` bila ada `Payment` dibatalkan).
   - **"Batalkan Tagihan"** (`billed` → `draft` lewat `reversal` `session_issue`) hanya diizinkan jika **belum ada `Payment` aktif** di sesi tersebut, dan **secara atomik menarik kembali seluruh alokasi kredit FIFO** yang pernah dibuat oleh sesi tersebut (mengembalikan status `Bill` & `Session` lama terdampak).
   - Batas keras **24 jam dihapus** untuk pembatalan `Payment`, `Reimbursement`, dan `kas_expense` manual (cukup alasan wajib, tercatat permanen di audit log, maks 1 kali reverse per transaksi).

4. **Penyatuan kredit carry-over, arus *Perlu Diganti* & rekonsiliasi FIFO:**
   - Kredit carry-over (grup rutin) dan kolom **Perlu Diganti / Kredit** (acara sekali jalan) membaca angka yang sama: **`saldo(member:<id>) > 0`**. Tombol **"Catat Penggantian"** bersifat opsional; bila tidak dicairkan, saldo positif otomatis memotong `amount_due` sesi berikutnya.
   - Saat sesi baru diterbitkan dan seorang penalang memiliki kelebihan talangan (`talangan − share > 0`) sementara masih punya `Bill` lama berstatus `unpaid`/`partial` di grup yang sama, kelebihan tersebut **otomatis menutup `Bill` lama secara FIFO** (tanpa entri ledger baru) agar status `Bill` selalu 100% sinkron dengan saldo ledger.

5. **Halaman tagihan peserta & kesiapan evolusi P1 Payment Gateway:**
   - Pengaturan Grup menyediakan **Instruksi Pembayaran** opsional (daftar rekening bank / e-wallet & atas nama). Halaman tagihan web peserta menampilkan rincian `Cost Item`, `Share`, `Credit Applied`, progres cicilan & sisa tagihan, tombol salin nominal/rekening, dan tombol **"Konfirmasi Bayar via WhatsApp"** tanpa menampilkan nomor HP anggota lain.
   - Jalur evolusi P1 non-destruktif: webhook Payment Gateway kelak cukup membuat baris `Payment` (dengan kolom sumber/referensi gateway + tabel `payment_events` idempoten) yang memposting transaksi ledger `+member` / `−holding` yang identik.
