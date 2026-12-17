# Spesifikasi Teknis & Backlog Implementasi: Proses Input Data Bertahap & Revisi Tagihan Petepete

Dokumen ini merangkum seluruh keputusan dari [Peta Proses Input Data Bertahap & Revisi Tagihan Petepete](../issues/0010-peta-proses-input-dan-revisi-tagihan-petepete.md) (`WF-10` hingga `WF-17`), selaras dengan [GLOSSARY.md](../GLOSSARY.md), [ADR-0005](./adr/0005-three-account-double-entry-ledger.md), [ADR-0007](./adr/0007-d1-transaction-seal-and-batch-ledger.md), dan [ADR-0008](./adr/0008-session-revision-over-collecting-phase.md).

## 1. Latar Belakang & Tujuan

Di lapangan (baik acara multi-hari seperti Outing Vila maupun olahraga rutin seperti Mini Soccer / Futsal), Host sering menghadapi dua situasi terkait proses input data:
1. **Input data bertahap:** Biaya awal (mis. sewa vila/lapangan) dicatat dan diterbitkan lebih awal agar peserta mulai menyetor, lalu biaya tambahan atau koreksi masuk di akhir acara.
2. **Kesalahan input awal setelah ada pelunasan/talangan:** Salah nominal, salah pilih Penalang, lupa pos biaya, atau perubahan peserta baru disadari setelah sebagian peserta sudah membayar `Lunas` atau Penalang sudah terpotong otomatis oleh talangannya.

Solusi ini menyatukan **perapian guardrail alur input data di fase Draf** dengan mekanisme **Session Revision (Revisi Tagihan)** berbasis delta di dalam Sesi yang sama, di atas Buku Kas 3-Akun yang tetap **append-only** dan seimbang **Rp 0**.

---

## 2. Model Domain & Siklus Hidup Sesi

- **3 Status Sesi tetap:** `draft -> billed -> settled` (tidak menambah status ke-4 `open / collecting`; lihat [ADR-0008](./adr/0008-session-revision-over-collecting-phase.md)).
- **Session Revision (Revisi Tagihan):** Dapat dijalankan pada Sesi berstatus `billed` maupun `settled` tanpa batas frekuensi selama Grup berstatus `active` (terkunci penuh saat Grup berstatus `Archived Group`).
  - Wajib menyertakan **Alasan Revisi** (1 sampai 200 karakter).
  - Status Sesi otomatis kembali `billed` jika revisi memunculkan sisa tagihan baru, atau menjadi `settled` jika seluruh tagihan aktif memiliki `remaining_due == 0`.
  - Ruang lingkup ubahan dalam 1 revisi: penuh pada **Pos Biaya** (tambah, edit, hapus, ganti Penalang, nominal, jumlah satuan, kategori, catatan, cakupan `all`/`subset`) dan **Peserta Sesi** (tambah/keluarkan dari `is_billed`, ubah `weight_centi`, ubah `custom_amount`).
  - `rounding_unit` tetap terkunci mengikuti nilai saat Sesi diterbitkan; `target_budget` tetap bebas diedit terpisah.
- **Batas peran aksi pasca-terbit:**
  - **`Revisi Tagihan`:** Satu-satunya jalur utama perubahan di Tab Biaya, Tab Peserta, dan Ringkasan Sesi terbit (menggantikan tombol `Biaya di Jalan` di Tab Biaya; Sesi baru yang memang terpisah tetap dibuat dari halaman Grup).
  - **`Batalkan Tagihan` (`cancel-issue`):** Dipertahankan khusus untuk kembali bersih ke `draft` ketika belum ada 1 pun pembayaran aktif (mis. salah klik terbit atau ingin membuka kembali RSVP publik).

---

## 3. Aturan Kalkulasi Delta & Buku Kas 3-Akun (`settlement_core`)

### 3.1 Transaksi `LedgerTxnKind::SessionRevision` (`session_revision`)
- Wajib `reason` tidak kosong, `reverses_txn_id = NULL`, minimal 2 entri non-nol, `SUM(amount) = 0`.
- Untuk setiap anggota `m` (termasuk Penalang non-billed):
  - `old_net(m)` = total kumulatif entri ledger `member:<m>` dari `session_issue` + semua `session_revision` sebelumnya milik Sesi ini.
  - `new_net(m) = new_talangan(m) - new_share(m)`.
  - `delta(m) = new_net(m) - old_net(m)` (dilewati bila `0`).
- Untuk `kas`:
  - `old_kas_delta` = total kumulatif entri ledger `kas` dari `session_issue` + semua `session_revision` sebelumnya milik Sesi ini.
  - `delta_kas = new_kas_delta - old_kas_delta` (dilewati bila `0`).
- **Invarian `SUM = 0`:** Karena `SUM(new_net) + new_kas_delta = 0` dan `SUM(old_net) + old_kas_delta = 0`, maka `SUM(delta) + delta_kas = 0` selalu terpenuhi tanpa menyentuh baris `bill_payment` atau `holding`.
- **Revisi non-nominal (seluruh delta `Rp 0`):** Tetap menulis `session_revisions` (dan `session_revision_member_deltas` jika ada perubahan non-nominal yang relevan) dengan `ledger_txn_id = NULL`, tanpa menulis baris `ledger_txns` kosong.
- **Invarian `Kas Grup >= Rp 0`:** Tolak revisi bila `saldo_kas_grup_saat_ini + delta_kas < 0` dengan pesan instruktif agar Host mengoreksi `kas_expense` terkait terlebih dahulu.

### 3.2 Pembaruan `Bill` di Tempat (Stabilitas `bill_token` & `paid_amount`)
- Baris `bills` peserta lama diperbarui di tempat (mempertahankan `id`, `bill_token`, dan `paid_amount`):
  - `base_prior_credit(m)` = saldo ledger `member:<m>` saat ini **dikurangi** `old_net(m)` **dikurangi** total `bill_payment` aktif milik Sesi ini (agar `paid_amount` sesi ini tidak dihitung ganda sebagai kredit lama).
  - `new_credit_applied = min(new_share, max(0, base_prior_credit) + new_talangan)`.
  - `new_amount_due = new_share - new_credit_applied`.
  - `remaining_due = max(0, new_amount_due - paid_amount - new_fifo_credit_applied)`.
  - Status `Bill`:
    - `remaining_due > 0` dan `paid_amount + new_fifo_credit_applied > 0` -> `partial`
    - `remaining_due > 0` dan `paid_amount + new_fifo_credit_applied == 0` -> `unpaid`
    - `remaining_due == 0` -> `paid` (kelebihan bayar atau talangan susulan otomatis tercermin di saldo buku kas `member:<m> > 0` sebagai `Perlu Diganti`).
- **Peserta keluar & masuk:**
  - Keluar dari `is_billed`: `bills.status = 'void'` (`share = 0`, tidak dihapus; pembayaran aktif yang sudah masuk otomatis menjadi kredit saldo `Perlu Diganti`). Bila dimasukkan lagi di revisi berikutnya, baris `Bill` yang sama diaktifkan kembali.
  - Baru masuk `is_billed`: dibuatkan baris `Bill` baru dengan `bill_token` baru.

### 3.3 Proteksi Reversal & Pembaruan `Batalkan Tagihan` (`cancel-issue`)
- `POST /api/groups/:gid/ledger/:txn_id/reverse` menolak `kind == 'session_revision'` (sama seperti `session_issue`), mengarahkan Host untuk memakai **Revisi Tagihan** atau **Batalkan Tagihan** di Ruang Kerja Sesi.
- `POST /api/sessions/:sid/cancel-issue` (khusus 0 pembayaran aktif) menjumlahkan efek bersih seluruh `session_issue` + semua `session_revision` milik Sesi tersebut, membaliknya penuh dalam 1 batch atomik, mereset `revision_count = 0` & `last_revised_at = NULL`, lalu mengembalikan Sesi ke `draft`.

### 3.4 Interaksi FIFO, `Reimbursement`, & `prior_balance` Sesi Lain
- **Rekonsiliasi FIFO atomik:** Dalam 1 `D1Database::batch()` yang sama saat Revisi:
  1. Tandai `reverted_at = now` pada seluruh `bill_credit_allocations` aktif (`source_session_id = sid`), kurangi `bills.fifo_credit_applied` pada tagihan target non-`void`, dan pulihkan status tagihan/Sesi target (`settled -> billed` bila terbuka lagi).
  2. Hitung ulang & terapkan alokasi FIFO baru dari `session_excess_talangan` hasil revisi ke tagihan terbuka masing-masing Penalang di sesi lain (`ORDER BY created_at ASC`), lalu sinkronkan status `settled`/`billed` seluruh Sesi terdampak.
- **`Reimbursement` & `prior_balance` Sesi lebih baru:** Revisi **tetap diizinkan** (tidak diblokir dan tidak mengubah paksa `bills` Sesi lain). API Pratinjau Revisi mengembalikan peringatan eksplisit (`warnings.over_reimbursed` & `warnings.prior_credit_consumed`) agar Host sadar penuh bila saldo Penalang menjadi negatif di luar tagihan sesi ini.

### 3.5 6 Golden Test Cases Wajib (`settlement_core`)
1. **Outing multi-hari biaya naik:** Awal Rp 2.000.000 (10 org @200k), Andi sudah `paid` 200k -> Revisi Vila 1.800k + Konsumsi 600k -> Andi jadi `partial` sisa 40k, Sesi `settled -> billed`.
2. **Sudah bayar lunas lalu menalangi di akhir:** Citra sudah transfer `paid` 100k -> Revisi tambah Konsumsi 200k ditalangi Citra (porsi naik ke 150k) -> `Bill` tetap `paid`, saldo Citra otomatis `+Rp 150.000` (`Perlu Diganti`).
3. **Salah pilih Penalang:** Awal Budi tercatat nalangi 400k (`paid`, saldo `+300k`), Citra `unpaid` -> Revisi ganti Penalang ke Citra -> Budi jadi `unpaid` 100k, Citra `paid` + saldo `+300k`.
4. **Biaya turun di bawah pembayaran masuk:** Andi sudah `paid` 100k -> Revisi porsi turun ke 80k -> `Bill` tetap `paid`, saldo Andi otomatis `+Rp 20.000` (`Perlu Diganti`).
5. **Peserta keluar setelah bayar + peserta baru masuk:** Andi sudah bayar 100k lalu keluar (`void`, saldo `+100k`), Eka masuk baru (`Bill` baru `unpaid`).
6. **Revisi non-nominal (delta Rp 0) & blokir `Kas Grup < 0`:** Edit label/catatan tanpa baris ledger; penurunan `kas_delta` yang menyebabkan `kas_balance < 0` ditolak.

---

## 4. Skema Migrasi D1 (`migrations/0003_session_revisions.sql`)

1. **Non-destruktif pada `ledger_txns` (tanpa rebuild tabel):** Transaksi ledger revisi disimpan sebagai `kind = 'session_issue'` dengan `ref_type = 'session_revision'` dan `reason` wajib tidak kosong (dijaga trigger `trg_ledger_txns_revision_reason`), ditambah index `idx_ledger_txns_ref ON ledger_txns(ref_type, ref_id, kind)`. API & UI tetap memaparkannya sebagai `kind = "session_revision"`. Strategi ini 100% aman dari konflik FK saat migrasi pada database D1 produksi yang sudah berisi data.
2. **Tabel `session_revisions`:** `id`, `session_id`, `revision_no`, `reason`, `ledger_txn_id` (nullable), `prev_total_cost`, `new_total_cost`, `kas_delta_change`, `idempotency_key`, `created_by_user_id`, `created_at` dengan `UNIQUE(session_id, revision_no)` dan `UNIQUE(session_id, idempotency_key) WHERE idempotency_key IS NOT NULL`.
3. **Tabel `session_revision_member_deltas`:** `id`, `revision_id` (`ON DELETE CASCADE`), `member_id`, `prev_is_billed`, `new_is_billed`, `prev_share`, `new_share`, `prev_talangan`, `new_talangan`, `prev_status`, `new_status` dengan `UNIQUE(revision_id, member_id)`.
4. **Kolom pada `sessions`:** `revision_count INTEGER NOT NULL DEFAULT 0`, `last_revised_at TEXT`.

---

## 5. Kontrak REST API (`apps/api`)

- **`POST /api/sessions/:sid/revise/preview`**
  - Body: `{ cost_items: [...], participants: [...] }` (snapshot penuh usulan dari Mode Revisi Staging).
  - Response: `{ valid, validation_error, kas_negative_blocked, summary: { prev_total_cost, new_total_cost, prev_kas_delta, new_kas_delta, delta_kas, has_ledger_changes }, member_diffs: [...], warnings: { over_reimbursed, prior_credit_consumed, fifo_impacted_sessions } }`.
- **`POST /api/sessions/:sid/revise`**
  - Headers: wajib `Idempotency-Key`.
  - Body: `{ cost_items: [...], participants: [...], reason: string (1..=200), expected_rsvp_version: number }`.
  - Konflik: `409 STALE_SESSION_VERSION` bila `rsvp_version != expected_rsvp_version`; `409 GROUP_ARCHIVED` bila grup diarsipkan; `400 KAS_WOULD_BE_NEGATIVE` bila `kas + delta_kas < 0`.
  - Eksekusi: 1 `D1Database::batch()` atomik (setiap statement <= 12 parameter).
- **Perluasan non-breaking endpoint baca:**
  - `GET /api/sessions/:sid`: tambah `session.revision_count`, `session.last_revised_at`, `revisions`.
  - `GET /api/public/bills/:token`: tambah `revision_count`, `latest_revision`, `revision_history` (khusus pemilik token, bebas PII); tetap `200 OK` untuk `status = 'void'`.
  - `GET /api/public/share/:token`: tambah `revision_count` & `revisions` ringkas bebas PII individu per sesi.
  - `GET /api/groups/:gid/ledger`: dukung `kind = 'session_revision'` (label `"Revisi Tagihan"`, `can_reverse = false`).

---

## 6. Desain UI/UX Host, Tautan Publik, & WhatsApp (`apps/web`)

### 6.1 Guardrail Proses Input Data (`SessionWorkspacePage.svelte`)
- **Urutan tab `Draf`:** `Biaya (N) -> Peserta (M) -> Pratinjau & Terbitkan`; default membuka `Biaya` saat `cost_items.length === 0`. Setelah terbit kembali ke `Ringkasan | Biaya | Peserta | Pemasukan`.
- **Modal konfirmasi `Terbitkan Tagihan`:** Menampilkan ringkasan Penalang eksplisit (nama, nominal talangan, efek langsung `Lunas` + `Perlu Diganti`) + 4 peringatan kontekstual non-blocking (acara belum lewat tanggal, anggota belum RSVP, Penalang tidak ikut patungan, total biaya < 50% `target_budget`).

### 6.2 Mode Revisi Staging (`SessionWorkspacePage.svelte`)
- Tombol `Revisi Tagihan` menjadi aksi utama di banner Tab Biaya (menggantikan `Biaya di Jalan`), banner Tab Peserta, dan header aksi Tab Ringkasan (disembunyikan bila Grup diarsipkan). `Batalkan Tagihan` tetap di disclosure bawah Tab Ringkasan khusus 0-pembayaran.
- Mode Revisi menampilkan banner atas penanda status staging + `Batal Revisi` (dengan konfirmasi bila ada perubahan lokal) + `Tinjau & Terapkan Revisi`.
- Fluid Sheet **Pratinjau Perbandingan (Sebelum vs Sesudah)** merinci perubahan status/nominal per peserta, selisih Kas Grup, peringatan FIFO/`Reimbursement`/`prior_balance`, dan input wajib **Alasan Revisi** (1 sampai 200 karakter).

### 6.3 Transparansi Publik & Template WhatsApp
- **`PublicBillPage.svelte` (`Bill Link`):** Banner revisi terbaru, perbandingan porsi sebelum vs sesudah + selisih, total bayar/kredit yang diakui, badge kelebihan bayar/kredit (`Perlu Diganti`), tampilan ramah (bukan 404) untuk tagihan `void`, serta disclosure `Lihat riwayat revisi (N)` bebas PII.
- **`PublicSharePage.svelte` (`Share Link`):** Lencana `Direvisi ×N` + disclosure `Riwayat Revisi (N)` bebas PII individu.
- **`summaryCardCanvas.ts` (Kartu PNG):** Pill `Revisi #N` di header kartu saat `revision_count > 0` dan mengecualikan tagihan `void`.
- **`whatsapp.ts`:** Shortcut 1-ketuk `Bagikan Pembaruan Revisi ke WA` pasca-revisi, penyesuaian `buildPersonalBillMessage` agar otomatis menyebut konteks revisi & sisa terbaru, serta mengecualikan `void` di rekap grup.

---

## 7. Backlog Tiket Implementasi End-to-End (1 Rilis Terpadu, 5 Tahap)

### Tahap 1: Core Kalkulasi & Migrasi D1
- **IMP-REV-01 (`crates/settlement_core`):** Tambah `LedgerTxnKind::SessionRevision`, fungsi `build_session_revision_ledger_txn` (delta neto + validasi `SUM = 0` + skip saat delta Rp 0), helper pembaruan `Bill` revisi tanpa hitung ganda `paid_amount`, dan 6 golden unit tests (`cargo test --workspace`).
- **IMP-REV-02 (`migrations/0003_session_revisions.sql`):** Implementasi migrasi D1 rebuild `ledger_txns`, tabel `session_revisions`, tabel `session_revision_member_deltas`, kolom `sessions.revision_count`/`last_revised_at`, dan verifikasi di D1 lokal (`db:migrate:local`) terhadap data existing + pengecekan trigger *append-only/seal*.

### Tahap 2: API Cloudflare Workers (`apps/api`)
- **IMP-REV-03 (`apps/api/src/routes/sessions.rs` & `lib.rs`):** Implementasi `POST /api/sessions/:sid/revise/preview` (pratinjau diff + deteksi peringatan `over_reimbursed`, `prior_credit_consumed`, `fifo_impacted_sessions`, `kas_negative_blocked`) dan `POST /api/sessions/:sid/revise` (1 `D1Database::batch()` atomik + rekonsiliasi FIFO + `expected_rsvp_version` + `Idempotency-Key`).
- **IMP-REV-04 (`apps/api/src/routes/sessions.rs`, `ledger.rs`, `public.rs`):** Perbarui `cancel-issue` (balik total bersih `session_issue + semua session_revision` + reset `revision_count`), blokir reverse langsung `session_revision` di `reverse_ledger_txn`, dan perluas payload baca `GET /api/sessions/:sid`, `GET /api/groups/:gid/ledger`, `GET /api/public/bills/:token` (termasuk `200 OK` untuk `void`), dan `GET /api/public/share/:token`.

### Tahap 3: UI Host (`apps/web`)
- **IMP-REV-05 (`SessionWorkspacePage.svelte`):** Tata ulang urutan tab `Draf` (`Biaya -> Peserta -> Pratinjau & Terbitkan`, default `Biaya` saat kosong) dan perkaya modal konfirmasi `Terbitkan Tagihan` dengan ringkasan Penalang eksplisit + 4 peringatan kontekstual non-blocking.
- **IMP-REV-06 (`SessionWorkspacePage.svelte` & `GroupDetailPage.svelte` & `api.ts`):** Implementasi Mode Revisi Staging multi-ubah (gantikan tombol `Biaya di Jalan` di Tab Biaya), Fluid Sheet Pratinjau Perbandingan Sebelum vs Sesudah + Alasan Revisi wajib, penanganan `409 STALE_SESSION_VERSION`, dan badge `Revisi Tagihan` di Tab Buku Kas Grup.

### Tahap 4: Transparansi Publik, PNG, & WhatsApp (`apps/web`)
- **IMP-REV-07 (`PublicBillPage.svelte`, `PublicSharePage.svelte`, `summaryCardCanvas.ts`, `whatsapp.ts`):** Implementasi banner & riwayat revisi bebas PII di `Bill Link` (termasuk status ramah `void`), lencana `Direvisi ×N` + disclosure di `Share Link`, pill `Revisi #N` di Kartu PNG, filter `void`, shortcut `Bagikan Pembaruan Revisi ke WA`, dan konteks revisi di `Ingatkan WA`.

### Tahap 5: Verifikasi E2E & Rilis Produksi
- **IMP-REV-08 (Verifikasi & Deploy):** Tambah skenario tes positif & negatif (6 kasus revisi, `409 STALE_SESSION_VERSION`, `Kas Grup < 0`, idempotency replay, rollback `cancel-issue`), lulus `cargo test --workspace` + `svelte-check` + `test:web` + E2E lokal, jalankan backup `wrangler d1 export --remote`, terapkan `db:migrate:prod`, lalu deploy API Workers terlebih dahulu disusul deploy Web Pages.
