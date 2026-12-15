# 0005 — Gunakan Model Double-Entry Ledger 3-Akun (`member`, `kas`, `holding`)

Status: accepted

Model buku kas 2-akun pada `Petepete MVP` (`member:<id>` dan `kas`) mencampurkan saldo pribadi Host dengan uang kas pembulatan serta dana titipan setoran peserta (sehingga Host terlihat bersaldo negatif saat memegang uang kas dan tidak dapat mencatat pembayaran bagian patungannya sendiri ketika orang lain menjadi penalang). Kita menetapkan model **ledger double-entry 3-akun per Grup**—**`member:<id>`**, **`kas`**, dan **`holding`** (*Dana di Bendahara*)—dengan lima jenis transaksi *append-only* (`session_issue`, `bill_payment`, `reimbursement`, `kas_expense`, dan `reversal`) yang selalu berjumlah nol.

## Considered Options

- **2 akun (`member:<id>` + `kas`) seperti `Petepete MVP`** — sederhana saat seluruh dana dicairkan otomatis lewat gateway ke Host yang sama dengan penalang, tetapi rusak pada pembayaran manual dengan cicilan, penalang non-Host, dan pemakaian kas grup.
- **3 akun (`member:<id>` + `kas` + `holding`)** *(dipilih)* — memisahkan tegas kewajiban pribadi Host dari dana penampungan grup, menyatukan kredit carry-over dan arus *Perlu Diganti* pada satu pembacaan `saldo(member) > 0`, dan tetap kompatibel penuh dengan integrasi Payment Gateway di P1.

## Consequences

- Semua saldo anggota (termasuk Host) akurat secara pribadi (`< 0` punya tagihan, `> 0` kredit / *Perlu Diganti*, `0` impas); di UI nilai `−saldo(holding)` ditampilkan sebagai *Dana di Bendahara*.
- Evolusi ke Payment Gateway (P1) bersifat non-destruktif: webhook gateway cukup menambahkan `Payment` (beserta `gateway_ref` & tabel `payment_events` idempoten) yang memposting transaksi ledger identik (`+nominal` ke `member:<id>`, `−nominal` ke `holding`).
- Pengeluaran dari `kas` grup tercatat bersih lewat `kas_expense` (`kas −nominal`, `holding +nominal`), dan seluruh pembatalan memakai transaksi `reversal` baru tanpa pernah mengubah atau menghapus baris `ledger_entries`.
