---
id: WF-10
title: Peta Proses Input Data Bertahap & Revisi Tagihan Petepete
status: closed
labels:
  - wayfinder:map
parent: null
assignee: null
---

## Destination

Menghasilkan **spesifikasi desain lengkap (model domain, aturan Buku Kas 3-akun append-only & seimbang Rp 0, kontrak API/D1, dan alur UI/UX) beserta daftar tiket implementasi end-to-end** untuk menangani proses input data bertahap serta revisi/koreksi setelah ada peserta yang sudah `Lunas` (baik karena pembayaran maupun terpotong otomatis oleh talangan), berlaku mulus untuk acara multi-hari maupun olahraga rutin.

## Notes

- **Domain & Kosakata:** Manajemen patungan biaya kelompok & kas bersama Petepete (`Group -> Session` dengan `Schedule` opsional). Kosakata kanonis ada di [GLOSSARY.md](../GLOSSARY.md); perbarui secara inline saat istilah baru (seperti *Revisi Tagihan / Amendment*) disepakati.
- **Batas Arsitektur yang Tetap Dipertahankan:**
  - Tech stack: Svelte + TypeScript (Cloudflare Pages), Rust `workers-rs`/Axum (Cloudflare Workers), Cloudflare D1 ([ADR-0001](../docs/adr/0001-web-only-cloudflare-stack.md)).
  - Pembayaran manual tanpa Payment Gateway ([ADR-0002](../docs/adr/0002-manual-payment-first-skip-gateway.md)).
  - Buku Kas 3-Akun (`member:<id>`, `kas`, `holding`) wajib **append-only** dan seimbang **Rp 0** melalui pola *Transaction Seal* + `D1Database::batch()` ([ADR-0005](../docs/adr/0005-three-account-double-entry-ledger.md), [ADR-0007](../docs/adr/0007-d1-transaction-seal-and-batch-ledger.md)).
- **Kesepakatan Awal (Ronde 1 & 2):**
  - Fondasi utama memakai **Revisi Tagihan (Amend) di Sesi yang sama** (menghitung selisih/delta terhadap pembayaran & talangan yang sudah masuk) ditambah perbaikan guardrail alur input data; evaluasi apakah fase DP/setoran awal terpisah masih dibutuhkan dilakukan di tiket awal.
  - Skenario uji wajib mencakup **Outing / Vila multi-hari** (input bertahap & koreksi akhir) dan **Olahraga rutin** (salah nominal, salah pilih Penalang, atau kurang pos biaya setelah terbit).
  - Interaksi Revisi dengan alokasi **FIFO** & **Penggantian Talangan**, perbaikan **UX proses input data**, serta **transparansi riwayat revisi** di tautan publik peserta (`Bill Link` & `Share Link`) seluruhnya masuk cakupan peta ini.
- **Konvensi tracker:** Local-markdown tracker di folder `issues/`. Tiket anak menyimpan `parent: WF-10` dan `blocked_by` pada frontmatter YAML.
- **Skills wajib per sesi:** Konsultasikan `grilling` dan `domain-modeling` untuk setiap tiket `wayfinder:grilling`. Tambah ADR di `docs/adr/` hanya jika keputusan sulit dibalik, mengejutkan tanpa konteks, dan merupakan hasil trade-off nyata.

## Decisions so far

<!-- the index: one line per closed ticket, enough to judge relevance, then zoom the link for the detail the ticket holds -->

- [Menentukan model siklus hidup Sesi, Revisi Tagihan, dan evaluasi fase DP awal](./0011-model-siklus-hidup-sesi-revisi-tagihan-dan-evaluasi-dp.md): Tetap 3 status Sesi (`draft -> billed -> settled`) tanpa fase DP terpisah, ditambah **Session Revision (Revisi Tagihan)** berulang (alasan wajib 1 sampai 200 karakter, aktif selama Grup tidak diarsipkan) yang menggantikan tombol `Biaya di Jalan` di Tab Biaya, mengubah penuh Pos Biaya & Peserta Sesi dengan `rounding_unit` terkunci, sementara `Batalkan Tagihan` tetap dipakai untuk rollback 0-pembayaran ([GLOSSARY.md](../GLOSSARY.md), [ADR-0008](../docs/adr/0008-session-revision-over-collecting-phase.md)).
- [Merumuskan aturan kalkulasi delta dan pembukuan append-only 3-akun saat Revisi Tagihan](./0012-aturan-kalkulasi-delta-dan-ledger-revisi-tagihan.md): Tambah `LedgerTxnKind::SessionRevision` berbasis delta neto (`SUM = 0`, wajib `reason`, skip ledger bila delta Rp 0); `Bill` diperbarui di tempat (jaga `bill_token` & `paid_amount`, tanpa hitung ganda `paid_amount` ke `credit_applied`), kelebihan bayar/talangan susulan otomatis jadi saldo `Perlu Diganti`, peserta keluar jadi `void` (bisa reaktivasi), blokir jika `Kas Grup < 0`, larang reverse langsung `session_revision` (dan `cancel-issue` membalik total bersih `issue + semua revision`), disertai 6 golden test cases.
- [Menetapkan interaksi Revisi Tagihan dengan alokasi FIFO dan Penggantian Talangan](./0013-interaksi-revisi-tagihan-dengan-fifo-dan-penggantian-talangan.md): Setiap Revisi menarik balik lalu menghitung ulang alokasi FIFO (`bill_credit_allocations`) secara atomik dalam 1 batch (termasuk sinkronisasi status `settled`/`billed` Sesi terdampak); Revisi tetap diizinkan walau ada `Reimbursement` atau `prior_balance` Sesi lebih baru yang sudah memakai kredit Penalang, dengan peringatan eksplisit di Pratinjau Revisi dan tanpa mengubah paksa `bills` Sesi lain.
- [Merancang alur UX proses input data, guardrail penerbitan, dan pengalaman mode Revisi](./0014-alur-ux-proses-input-data-guardrail-dan-mode-revisi.md): Tab fase `Draf` diurutkan `Biaya -> Peserta -> Pratinjau & Terbitkan` (default buka `Biaya` saat kosong); modal `Terbitkan Tagihan` menampilkan ringkasan Penalang eksplisit + 4 peringatan kontekstual non-blocking; `Revisi Tagihan` memakai Mode Staging multi-ubah + Fluid Sheet Pratinjau Sebelum vs Sesudah & Alasan Revisi wajib; `Revisi Tagihan` menjadi aksi utama di Tab Biaya/Peserta/Ringkasan menggantikan `Biaya di Jalan`, sementara `Batalkan Tagihan` tetap di disclosure bawah Ringkasan khusus 0-pembayaran.
- [Menentukan transparansi riwayat revisi pada Tautan Tagihan, Tautan Berbagi, dan pesan WhatsApp](./0015-transparansi-riwayat-revisi-tautan-publik-dan-wa.md): `Bill Link` menampilkan banner revisi terbaru, delta porsi sebelum vs sesudah, penanda kelebihan bayar/kredit, status ramah untuk `void` (bukan 404), dan disclosure riwayat revisi bebas PII; `Share Link` menampilkan lencana `Direvisi ×N` + disclosure total biaya sebelum vs sesudah; Kartu PNG menambah pill `Revisi #N` & menyaring `void`; WA menambah shortcut `Bagikan Pembaruan Revisi ke WA` serta konteks revisi otomatis pada `Ingatkan WA`.
- [Merancang skema migrasi D1, kontrak REST API, dan transaksi batch untuk Revisi Tagihan](./0016-skema-d1-kontrak-api-dan-batch-revisi-tagihan.md): Migrasi `0003_session_revisions.sql` merebuild `ledger_txns` (tambah `'session_revision'` wajib `reason`), menambah `session_revisions` (idempoten termasuk delta Rp 0) & `session_revision_member_deltas` + kolom `revision_count`/`last_revised_at` pada `sessions`; endpoint `POST /revise/preview` & `POST /revise` memakai snapshot penuh + `expected_rsvp_version` + `Idempotency-Key` dalam 1 `D1Database::batch()` atomik; payload baca diperluas non-breaking dan `cancel-issue` membalik total bersih `session_issue + semua session_revision`.
- [Menyusun spesifikasi teknis terpadu dan backlog tiket implementasi Proses Input & Revisi Tagihan](./0017-spesifikasi-teknis-dan-backlog-implementasi-revisi-tagihan.md): Spesifikasi teknis terpadu & backlog 8 tiket implementasi (1 rilis terpadu 5 tahap dengan 4 gerbang keamanan migrasi D1 produksi) diterbitkan di [SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md](../docs/SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md).

## Not yet specified

<!-- in-scope fog you can't ticket yet; graduates as the frontier advances -->

*(Kosong. Seluruh kabut menuju destinasi telah terselesaikan.)*

## Out of scope

<!-- work ruled beyond the destination; closed, never graduates -->

- **Menghapus atau menimpa histori `Payment` / `ledger_entries` secara destruktif (non-append-only):** Bertentangan dengan prinsip audit Buku Kas 3-Akun seimbang Rp 0 ([ADR-0005](../docs/adr/0005-three-account-double-entry-ledger.md)).
- **Pengembalian dana (refund) otomatis lewat Payment Gateway:** Payment Gateway tetap berada di luar cakupan saat ini ([ADR-0002](../docs/adr/0002-manual-payment-first-skip-gateway.md)); kelebihan bayar dikelola lewat saldo kredit / pencatatan `Penggantian Talangan` manual.
- **Otomasi OCR struk belanja atau sinkronisasi mutasi bank:** Tidak menjadi bagian dari perbaikan alur proses input data & revisi tagihan ini.
