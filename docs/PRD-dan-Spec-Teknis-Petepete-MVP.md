# Petepete MVP — PRD Terpadu, Spec Teknis & Backlog Tiket Pengembangan

**Tanggal:** 15 Desember 2026  
**Status:** Siap Eksekusi (Hasil Konsolidasi Wayfinder)  
**Kosakata Kanonis:** [GLOSSARY.md](../GLOSSARY.md)  
**Catatan Keputusan Arsitektur (ADR):** [ADR-0001](./adr/0001-web-only-cloudflare-stack.md) s.d. [ADR-0007](./adr/0007-d1-transaction-seal-and-batch-ledger.md)  
**Arsip Sumber:** [Petepete MVP — Spec Teknis & Tiket Pengembangan (1).md](../Petepete%20MVP%20%E2%80%94%20Spec%20Teknis%20%26%20Tiket%20Pengembangan%20%281%29.md) dan [brainstroming.md](../brainstroming.md)

---

## 1. Ringkasan Produk & Arah MVP

**Petepete** adalah aplikasi web *mobile-first* yang cepat dan transparan untuk mengelola patungan biaya kelompok dan buku kas bersama di Indonesia. Dokumen ini menyatukan tulang punggung **grup rutin + double-entry ledger** dari spesifikasi *Petepete MVP* dengan keunggulan **anggaran acara, biaya kustom, cicilan bertahap, dan arus *Perlu Diganti*** dari *brainstroming.md* ke dalam satu produk yang realistis untuk **solo developer + bantuan AI dalam 10 minggu**.

- **Segmen Peluncuran Pertama (*Beachhead*):** Host grup rutin (olahraga & komunitas seperti Futsal, Badminton, Padel, Mini Soccer) dengan dukungan penuh untuk **acara sekali jalan** (sewa vila, outing, panitia acara) di atas model domain yang sama.
- **Prinsip Pengalaman:**
  - **Host:** Onboarding ≤ 3 langkah, input pos biaya cepat ≤ 3 tap, pratinjau tagihan deterministik, pencatatan cicilan maupun 1-klik *Tandai Lunas*, serta berbagi ringkasan ke WhatsApp.
  - **Peserta:** **100% tanpa login dan tanpa install aplikasi** — cukup membuka tautan publik bebas PII untuk melihat dasbor & buku kas grup (*Share Link*), mengirim RSVP (*RSVP Link*), atau melihat rincian tagihan & instruksi transfer manual (*Bill Link*).

### Keputusan Arsitektur yang Sudah Dikunci

| ADR | Keputusan | Dampak Utama |
| :--- | :--- | :--- |
| [ADR-0001](./adr/0001-web-only-cloudflare-stack.md) | Stack Web-only SPA: **Svelte + TS + Vite + Tailwind (CF Pages)** + **Rust (`workers-rs`/Axum)** + **Cloudflare D1 (SQLite)** | Menggantikan Flutter, Next.js, Elixir/Phoenix, PostgreSQL, dan Fly.io; biaya infra mendekati nol; tanpa rilis Play Store. |
| [ADR-0002](./adr/0002-manual-payment-first-skip-gateway.md) | **Pembayaran manual dulu di MVP** (skip Payment Gateway ke P1) | Memangkas 22 SP jalur kritis & friksi KYC sub-account; mendukung penuh cicilan bertahap. |
| [ADR-0003](./adr/0003-skip-local-whatsapp-otp-for-auth.md) | **Skip WhatsApp OTP lokal & fallback SMS** | Menghilangkan biaya variabel per OTP dan ketergantungan template Meta. |
| [ADR-0004](./adr/0004-group-session-optional-schedule.md) | Hierarki **`Group → Session` dengan `Schedule` opsional** | Memensiunkan kata `Event` yang bentrok; acara sekali jalan langsung hidup sebagai `Session`. |
| [ADR-0005](./adr/0005-three-account-double-entry-ledger.md) | **Double-entry ledger 3-akun (`member:<id>`, `kas`, `holding`)** | Memisahkan saldo pribadi Host dari dana titipan & kas grup; siap evolusi non-destruktif ke P1 Gateway. |
| [ADR-0006](./adr/0006-google-oauth-and-email-otp-same-origin-auth.md) | **Google OAuth + Email OTP 6 digit** (same-origin `__Host-session`), **peserta tanpa login** | Mengatasi blokir Google OAuth di WebView WA (`403 disallowed_useragent`) dan batas PBKDF2/CPU Workers Free. |
| [ADR-0007](./adr/0007-d1-transaction-seal-and-batch-ledger.md) | **Pola *Transaction Seal* + `D1Database::batch()` + `bind_rupiah(i64)`** | Menegakkan `SUM(amount) = 0` & *append-only* di level D1 meski tanpa `BEGIN TRANSACTION` maupun `BigInt`. |

---

## 2. Arsitektur Teknis, Monorepo & Operasional

### 2.1 Tech Stack & Struktur Monorepo

```text
petepete/
├── apps/
│   ├── web/                  # Svelte + TypeScript + Vite + Tailwind CSS (SPA mobile-first)
│   └── api/                  # Rust Cloudflare Worker (worker 0.8.7 + axum 0.8 default-features=false, #[worker::send])
├── crates/
│   └── settlement_core/      # Crate Rust murni (zero Workers deps) — kalkulasi i64/i128, validasi, BalancedLedgerTxn
├── migrations/               # Migrasi SQL berurut untuk Cloudflare D1
├── docs/                     # PRD, Spec Teknis, ADR, laporan riset
└── GLOSSARY.md               # Kosakata domain kanonis
```

- **Topologi Same-Origin:** SPA Svelte di-deploy ke **Cloudflare Pages** dan API Rust dipasang melalui **Workers Route `<domain>/api/*`** pada origin domain yang sama (sehingga cookie `__Host-session` bekerja *first-party* dan *preview deployments* Pages tetap berjalan).
- **Batas Runtime Cloudflare Workers yang Diantisipasi** (lihat [workers-rs-d1-ledger-dan-cron.md](./research/workers-rs-d1-ledger-dan-cron.md)):
  - Bundle size: batas 64 MiB *uncompressed* (tetap kompilasi dengan `opt-level = "s"`, `lto = true` demi batas startup 1 dtk).
  - CPU time Workers Free: **10 ms/invokasi** (I/O D1 tidak dihitung) — tidak menggunakan Argon2id/PBKDF2 berat; verifikasi JWKS OAuth memakai Web Crypto `RSASSA-PKCS1-v1_5` dengan cache, dan Email OTP memakai SHA-256 + salt (< 1 ms).
  - Parameter query D1: batas **100 bound parameters per query** → seluruh batch penulisan memecah `INSERT` maksimal **15 baris/statement**.
  - Nilai integer Rupiah: D1 menolak JS `BigInt` (`workers-rs#1158`) → seluruh binding nominal `i64` wajib memakai helper `bind_rupiah(i64)` (aman hingga $2^{53}-1$ via `i32`/`Real(f64)` → SQLite `INTEGER` affinity); semua timestamp memakai **ISO-8601 UTC `TEXT`**.
- **Penjadwalan & RSVP:**
  - **Cron Triggers (`#[event(scheduled)]`):** 1 jadwal UTC *catch-up* `"5 */6 * * *"` (hemat kuota 5 cron di Free plan; *self-healing* bila 1 tick gagal) memindai `schedules` aktif jatuh tempo `<= lead_days` (default H-3, opsi 1–7 hari) dengan `INSERT ... ON CONFLICT DO NOTHING`.
  - **Update RSVP Web:** Polling ringan **khusus di layar Host** (interval 15 dtk, jeda otomatis via *Page Visibility API*, revalidate saat *focus*) menggunakan `sessions.rsvp_version` / `ETag` (`304 Not Modified` = 1 `rows_read` D1).
- **Operasional & PWA Ringan:**
  - Pemisahan lingkungan `staging` dan `production` (2 database D1 terpisah di `wrangler.toml`).
  - Backup harian D1 via GitHub Actions `wrangler d1 export --remote` + D1 Time Travel bawaan Cloudflare.
  - Pelaporan error ke **Sentry** (Svelte + Workers) dengan **PII scrubbing ketat** (tidak pernah mencatat `email`, `phone`, `token`, atau header `Cookie`).
  - **PWA ringan:** `manifest.webmanifest` + ikon (*Add to Home Screen* di Android), **tanpa Service Worker offline cache** di MVP.

---

## 3. Model Domain, State Machine & Buku Kas 3-Akun

Semua istilah mengikuti [GLOSSARY.md](../GLOSSARY.md).

### 3.1 Entitas Utama
- **`Group` → `Session` (+ `Schedule` opsional):** Sebuah `Group` memegang 1 buku kas, daftar `Member`/`Guest`, `rounding_unit`, `Payment Instructions`, dan `Share Link`. `Schedule` bersifat opsional (`sessions.schedule_id` nullable) untuk melahirkan `Session` rutin beserta `cost_template_json`. Acara sekali jalan (1 hari maupun multi-hari via `ends_at`) berdiri langsung sebagai `Session` di bawah `Group` (onboarding *"Acara Sekali Jalan"* otomatis membuat `Group` + `Session` dalam 1 langkah).
- **6 Preset Template Onboarding:** `Futsal`, `Badminton`, `Padel`, `Mini Soccer`, `Liburan / Outing`, dan `Acara Umum` (mengisi saran kategori pos biaya, tetap bebas mengetik kategori kustom).
- **`Cost Item`:** Jalur cepat ≤ 3 tap (`kategori → nominal → simpan`), default `Payer` = `Host`, `scope` = `all | subset`, rincian opsional/terlipat `quantity × unit_price` dengan **`quantity` dikunci bilangan bulat positif (`≥ 1`, default `1`)** agar `total_amount` eksak `i64`.
- **`Session` Budget:** `target_budget` opsional (`NULL`/0 = tersembunyi untuk sesi rutin; `> 0` = menampilkan kartu Sisa Budget, bilah progres warna, dan rekap kategori).
- **`Participant`:** Menyatukan status `attended` dan `ikut_patungan` menjadi satu flag **`is_billed` (*Ikut Patungan*)**, terisi otomatis dari RSVP `"Ikut"` namun bebas di-toggle Host tanpa wajib RSVP. Mendukung `weight_centi` dan `Custom Share` (`custom_amount` opsional). RSVP Web hanya aktif saat `Session` berstatus `draft`, dan tamu baru selalu melewati tinjauan Host sebelum tagihan diterbitkan.

### 3.2 State Machine `Session` & `Bill`

- **Siklus `Session`:**
  - `draft` → **`billed`** (*Ditagih*) saat `POST /api/sessions/:sid/issue` sukses (jika semua `Bill` langsung `amount_due = 0`, langsung **`settled`**).
  - `billed` ↔ **`settled`** (*Selesai*): otomatis berpindah ke `settled` saat seluruh `Bill` aktif berstatus `paid`; otomatis kembali ke `billed` jika ada `Payment` dibatalkan via *reversal* atau alokasi FIFO ditarik kembali.
  - `billed` → **`draft`** (*Batalkan Tagihan* via `cancel-issue`): **hanya diizinkan bila belum ada `Payment` aktif** di sesi tersebut; secara atomik me-reverse transaksi `session_issue`, mengubah seluruh `Bill` sesi menjadi `void`, dan menarik kembali seluruh alokasi kredit FIFO yang berasal dari sesi ini.
- **Status `Bill`:**
  - `unpaid` (**Menunggu**): `paid_amount + fifo_credit_applied == 0` dan `amount_due > 0`.
  - `partial` (**Cicilan**): `0 < (paid_amount + fifo_credit_applied) < amount_due`.
  - `paid` (**Lunas**): `amount_due == 0` (tertutup kredit/talangan saat terbit) ATAU `paid_amount + fifo_credit_applied >= amount_due`.
  - `void` (**Dibatalkan**): tagihan dibatalkan melalui *Batalkan Tagihan*.
- **Validasi `Payment`:** Satu `Bill` mendukung 1 atau banyak `Payment` manual (`Transfer Bank`, `Tunai`, `E-Wallet / QRIS`, `Lainnya`) dengan batas ketat **`0 < nominal <= sisa tagihan`**, disertai shortcut 1-klik **"Tandai Lunas"**.

### 3.3 Double-Entry Ledger 3-Akun (`SUM(amount) = 0`, *Append-Only*)

Tiga jenis akun per Grup (saldo selalu dihitung dari `SUM(amount)` pada `ledger_entries`, bukan kolom cache):
1. **`member:<id>`** — hak/kewajiban pribadi anggota (termasuk Host): `< 0` masih punya tagihan, `> 0` kredit / **Perlu Diganti**, `0` impas.
2. **`kas`** — saldo kas bersama Grup (`+` surplus pembulatan & surplus `Custom Share`).
3. **`holding`** — *Dana di Bendahara* (di UI ditampilkan sebagai `−saldo(holding)` agar terpisah tegas dari saldo pribadi Host).

| Jenis Transaksi (`kind`) | Entri (Debit `−` / Kredit `+`) | Aturan Validasi & Catatan |
| :--- | :--- | :--- |
| **`session_issue`** | `−share` ke tiap `member:peserta`; `+cost` ke tiap `member:penalang`; `+kas_delta` ke `kas` | Hanya saat `Session = draft`, lolos validasi `settlement_core`, wajib `Idempotency-Key`. Kelebihan talangan sesi (`talangan − share > 0`) otomatis menutup `Bill` lama `unpaid`/`partial` milik penalang secara **FIFO** (dicatat di `bill_credit_allocations`, tanpa entri ledger tambahan). |
| **`bill_payment`** | `+nominal` ke `member:peserta`; `−nominal` ke `holding` | `0 < nominal <= sisa_tagihan_bill`; wajib `Idempotency-Key`. |
| **`reimbursement`** | `−nominal` ke `member:penalang`; `+nominal` ke `holding` | `0 < nominal <= saldo(member:penalang)`; tidak diblokir saldo `holding` (UI menampilkan info ramah jika `Dana di Bendahara` sementara negatif). |
| **`kas_expense`** | `−nominal` ke `kas`; `+nominal` ke `holding` | `0 < nominal <= saldo(kas)`; wajib `reason` & `Idempotency-Key`. |
| **`reversal`** | Kebalikan tanda 100% dari seluruh entri transaksi asal | Wajib `reason`; `UNIQUE(reverses_txn_id)` menjamin maks 1× reverse per transaksi; **tanpa batas keras 24 jam**. |

**Penyatuan Carry-Over vs *Perlu Diganti*:** Keduanya membaca angka yang sama (`saldo(member:<id>) > 0`). Bila Host menekan *"Catat Penggantian"* (acara sekali jalan), saldo berkurang menuju Rp0; bila dibiarkan (grup rutin), saldo positif otomatis memotong `amount_due` sesi berikutnya.  
**Kesiapan Evolusi P1 Payment Gateway:** Webhook gateway kelak cukup menulis baris `payments` (`source = 'gateway'`, `gateway_ref`, + tabel `payment_events` idempoten) yang memposting transaksi `bill_payment` (`+member` / `−holding`) identik tanpa migrasi destruktif.

---

## 4. Aturan Mesin Kalkulasi (`crates/settlement_core`)

Seluruh perhitungan berada pada crate Rust murni `crates/settlement_core` menggunakan integer Rupiah `i64` tanpa floating-point:

1. **Bobot & rasional eksak:** Bobot disimpan sebagai **`weight_centi`** (`1,00× = 100`, `0,50× = 50`, `1,20× = 120`, `2,00× = 200`, minimum `1`). Akumulasi bagian lintas `Cost Item` per peserta non-kustom memakai pecahan rasional eksak `(num: i128, den: i128)` (disederhanakan via `gcd`) lalu dibulatkan **satu kali saja** di akhir agar bebas *double-rounding*.
2. **Interaksi `Custom Share` vs `Cost Item` (`all` / `subset`):**
   - `Custom Share` (`custom_amount`) adalah **Total Final Sesi** peserta tersebut: tidak dibulatkan lagi dan **dikecualikan** dari `Cost Item` bertipe `subset`.
   - `sisa_all = SUM(cost_items where scope = all) − SUM(custom_amount)`.
   - Peserta non-kustom (`is_billed = true`, `custom_amount = None`) menerima bagian dari `sisa_all` proporsional terhadap `weight_centi`, ditambah bagian dari tiap `Cost Item` `subset` yang mencantumkannya.
   - **Penalang tidak wajib `is_billed = true`** (tetap sah dengan `share = 0`, `amount_due = 0`, dan kredit `+talangan`).
3. **Pembulatan (`rounding_unit`) & `kas`:** Pilihan Grup **`rounding_unit ∈ {1, 100, 500, 1000}`** (default `1000`). Setiap peserta non-kustom dibulatkan ke atas: `share = ceil_div(num, den * rounding_unit) * rounding_unit`. Selisih `kas_delta = SUM(share) − total_cost` (selalu `≥ 0`) masuk akun `kas`.
4. **Perhitungan `amount_due` & proyeksi saldo:**
   - `offset_tersedia = max(0, prior_balance) + talangan_sesi_ini`
   - `credit_applied = min(share, offset_tersedia)`
   - `amount_due = share − credit_applied` *(utang lama `prior_balance < 0` tidak digabungkan ke `amount_due` agar tidak ditagih ganda)*
   - `projected_balance = prior_balance + talangan_sesi_ini − share`
5. **Validasi wajib sebelum `issue`:**
   - `total_cost > 0`, minimal 1 peserta `is_billed = true`, setiap `Cost Item` punya minimal 1 penanggung non-kustom `is_billed = true` (`EmptyCostItemScope`), semua non-kustom punya `weight_centi >= 1`.
   - Bila ada peserta non-kustom: wajib `SUM(custom_amount) <= SUM(all_items)` (`CustomShareExceedsCommonPool`).
   - Bila semua peserta `is_billed = true` memakai `custom_amount`: wajib seluruh item bertipe `all` dan `SUM(custom_amount) >= total_cost` (`CustomShareUnderfunded`; surplusnya masuk `kas`).
   - `custom_amount == 0` sah (`share = 0`); `custom_amount < 0` ditolak.

### 5 Contoh Uji Wajib (*Golden Test Cases*)

| Kasus | Input Ringkas | Hasil Wajib |
| :--- | :--- | :--- |
| **GC-1 (Futsal `all` + `subset`)** | 10 peserta (`1,00×`), `rounding = 1.000`; Lapangan Rp350rb (`all`, A1) + Wasit Rp100rb (`all`, A2) + Minum Rp60rb (`subset` A1–A6, A3) | A1–A6 `share = Rp55.000`, A7–A10 `share = Rp45.000`, `kas = Rp0`; A1/A2/A3 `amount_due = Rp0` dengan proyeksi saldo `+Rp295.000` / `+Rp45.000` / `+Rp5.000`. |
| **GC-2 (Anti *double-rounding* & `kas`)** | 3 peserta (`1,00×`), `rounding = 1.000`: (2a) Pos Rp100rb + Rp50rb (`all`); (2b) 1 pos Rp100rb (`all`, P1) | (2a) tepat `Rp50.000`/orang, `kas = Rp0`; (2b) `Rp34.000`/orang, total `Rp102.000`, `kas = +Rp2.000`, `SUM(ledger) = 0`. |
| **GC-3 (Liburan Vila)** | `rounding = 500`; Andi `1,00×`, Budi `2,00×`, Citra `1,00×`, Dedi `Custom Share = Rp150.000`; Vila Rp1.000rb (`all`, Budi), Air `4×Rp25rb` (`all`, Andi), Kopi Rp90rb (`subset` Andi & Citra, Citra) | Dedi `Rp150.000`; Budi `Rp475.000` (`amount_due = Rp0`, proyeksi `+Rp525.000`); Andi `Rp282.500` (`amount_due = Rp182.500`); Citra `Rp282.500` (`amount_due = Rp192.500`); `kas = Rp0`. |
| **GC-4 (Penalang non-billed + kredit/utang lama)** | `rounding = 1.000`; Raka (`is_billed = false`, talangan Rp200rb); 4 pemain (`share = Rp50.000`): Eko `+Rp60rb`, Fajar `+Rp20rb`, Gilang `−Rp30rb`, Hadi `Rp0` | Raka proyeksi `+Rp200.000`; Eko `amount_due = Rp0` (proyeksi `+Rp10rb`); Fajar `amount_due = Rp30rb`; Gilang `amount_due = Rp50rb` (proyeksi `−Rp80rb`, tidak ditagih ganda); Hadi `amount_due = Rp50rb`. |
| **GC-5 (Semua kustom & error)** | (5a) 3 peserta semua kustom (Rp400rb, Rp400rb, Rp250rb) atas biaya Rp1.000rb; (5b) `custom_amount = 0`; (5c) kasus invalid | (5a) surplus `+Rp50.000` masuk `kas`; (5b) sah (`share = Rp0`); (5c) wajib menolak `CustomShareUnderfunded`, `CustomShareExceedsCommonPool`, `EmptyCostItemScope`, `custom_amount < 0`, `weight_centi == 0`. |

---

## 5. Skema Basis Data Cloudflare D1 (16 Tabel Inti)

Semua nominal uang memakai `INTEGER` Rupiah (`bind_rupiah(i64)`), semua timestamp ISO-8601 UTC `TEXT`, dan semua ID memakai ULID/UUID `TEXT`.

| Kelompok | Tabel | Kolom Utama & Constraint Kunci |
| :--- | :--- | :--- |
| **Auth** | `users` | `id`, `email` (UNIQUE, nullable), `google_sub` (UNIQUE, nullable), `display_name`, `created_at`, `anonymized_at` |
| | `auth_sessions` | `id` (SHA-256 `__Host-session`), `user_id` FK, `expires_at`, `created_at`, `revoked_at` |
| | `email_otps` | `id`, `email`, `code_hash`, `salt`, `attempts` (`CHECK(attempts <= 5)`), `expires_at`, `consumed_at`, `created_at` |
| **Domain** | `groups` | `id`, `name`, `template`, `status` (`active\|archived`), `rounding_unit` (`CHECK IN (1,100,500,1000)`), `payment_instructions_json`, `share_token` (UNIQUE ≥128-bit), `plan` (`free\|pro`), `created_at` |
| | `group_members` | `id`, `group_id` FK, `user_id` (nullable FK), `display_name`, `phone` (privat, nullable), `role` (`host\|member\|guest`), `default_weight_centi` (default `100`), `is_active`, `created_at` |
| | `schedules` | `id`, `group_id` FK, `name`, `rrule`, `default_start_time`, `cost_template_json`, `lead_days` (`1..7`, default `3`), `active`, `created_at` |
| | `sessions` | `id`, `group_id` FK, `schedule_id` (nullable FK), `title`, `starts_at`, `ends_at` (nullable), `target_budget` (nullable), `status` (`draft\|billed\|settled`), `rsvp_token` (UNIQUE ≥128-bit), `rsvp_version` (default `1`), `issued_txn_id` (nullable FK), `created_at`. Partial index: `UNIQUE(schedule_id, starts_at) WHERE schedule_id IS NOT NULL` |
| | `cost_items` | `id`, `session_id` FK, `category`, `label`, `quantity` (`>= 1`), `unit_price` (`>= 0`), `total_amount` (`CHECK(total_amount = quantity * unit_price)`), `paid_by_member_id` FK, `scope` (`all\|subset`), `notes`, `created_at` |
| | `cost_item_members` | `(cost_item_id, member_id)` PK |
| | `session_participants` | `(session_id, member_id)` PK, `rsvp` (`none\|yes\|no\|maybe`), `is_billed` (`0\|1`), `weight_centi` (`>= 1`), `custom_amount` (nullable `>= 0`) |
| **Billing & Ledger** | `bills` | `id`, `session_id` FK, `member_id` FK, `share`, `credit_applied`, `amount_due`, `paid_amount` (default `0`), `fifo_credit_applied` (default `0`), `status` (`unpaid\|partial\|paid\|void`), `bill_token` (UNIQUE ≥128-bit), `created_at` |
| | `payments` | `id`, `group_id` FK, `bill_id` FK, `member_id` FK, `amount` (`> 0`), `method` (`bank_transfer\|cash\|ewallet_qris\|other`), `source` (default `'manual'`), `gateway_ref` (nullable, P1), `paid_at`, `notes`, `ledger_txn_id` FK, `reversed_by_txn_id` (nullable FK), `created_at` |
| | `bill_credit_allocations` | `id`, `source_session_id` FK, `target_bill_id` FK, `amount` (`> 0`), `reverted_at` (nullable) |
| | `ledger_seal_guard` | `ok INTEGER PRIMARY KEY CHECK(ok = 1)` — berisi 1 baris `(1)` |
| | `ledger_txns` | `id`, `group_id` FK, `kind` (`session_issue\|bill_payment\|reimbursement\|kas_expense\|reversal`), `ref_type`, `ref_id`, `idempotency_key` (`UNIQUE(group_id, idempotency_key)`), `reverses_txn_id` (`UNIQUE` nullable), `reason`, `created_by_user_id` FK, `sealed` (`0\|1`, `REFERENCES ledger_seal_guard(ok) DEFERRABLE INITIALLY DEFERRED`), `created_at` |
| | `ledger_entries` | `id`, `txn_id` FK, `group_id` FK, `account` (`member:<id>\|kas\|holding`), `amount` (`INTEGER CHECK(amount != 0)`). Index: `(group_id, account)` dan `(txn_id)` |

**Trigger Wajib D1:**
1. *Append-only* pada `ledger_entries`: `BEFORE UPDATE` dan `BEFORE DELETE` selalu `RAISE(ABORT, 'ledger_entries is append-only')`.
2. *Transaction Seal* pada `ledger_txns`: `BEFORE UPDATE` hanya mengizinkan transisi satu kali `OLD.sealed = 0 AND NEW.sealed = 1` (menolak perubahan kolom lain & menolak `unseal`), sambil memverifikasi `COUNT(*) >= 2` dan `SUM(amount) = 0` atas `ledger_entries WHERE txn_id = NEW.id`.
3. `BEFORE DELETE` pada `ledger_txns` selalu `RAISE(ABORT, 'ledger_txns is append-only')`.

---

## 6. Autentikasi, Tautan Publik & Kepatuhan UU PDP

- **Login Host:**
  - **Google OAuth 2.0/OIDC (utama):** PKCE `S256` + `state` + `nonce` pada cookie `HttpOnly` bertanda tangan HMAC (10 menit, 0 tabel D1), verifikasi `id_token` via Web Crypto `RSASSA-PKCS1-v1_5` (cache JWKS), `sub` sebagai pengenal permanen.
  - **Email OTP 6 digit (fallback & WebView WhatsApp):** Resend Free (100/hari, 3.000/bln, butuh custom domain SPF+DKIM) di belakang adapter email tipis (mudah pindah ke Brevo 300/hari). Guardrail: berlaku **10 menit**, hash **SHA-256 + salt per-OTP**, **maks 5 percobaan salah**, cooldown **60 detik**, batas **5 permintaan/email/jam** (+ batas per IP).
  - **WebView Detection & Linking:** Svelte mendeteksi in-app browser WA/IG/TikTok untuk menempatkan Email OTP sebagai opsi utama + panduan *"Buka di Chrome/Safari untuk login Google"*. Email terverifikasi cocok (`email_verified = true`) otomatis ditautkan ke satu `user_id`.
- **Sesi & Otorisasi:** Cookie same-origin **`__Host-session`** (`HttpOnly; Secure; SameSite=Lax; Path=/`) dengan TTL **30 hari *sliding*** di D1 + validasi header `Origin` anti-CSRF. Seluruh endpoint privat/mutasi memverifikasi `user_id` adalah `Host` grup terkait.
- **3 Tautan Publik Tanpa Login (Bebas PII & Aman Crawler WA):**
  - Token berentropi **≥ 128-bit**, dapat di-reset Host, header `Referrer-Policy: no-referrer` + `X-Robots-Tag: noindex, nofollow`, tidak pernah mengembalikan `email`, `google_sub`, maupun nomor HP/WA anggota lain.
  - **`/share/:token` (`Share Link`):** Dasbor grup & sesi read-only + buku kas + drill-down rincian tagihan bebas PII.
  - **`/rsvp/:token` (`RSVP Link`):** Form RSVP (mutasi wajib `POST`, rate-limited, aktif hanya saat `draft`).
  - **`/bill/:token` (`Bill Link`):** Halaman tagihan pribadi + Instruksi Pembayaran manual Host + tombol salin & konfirmasi WA (nomor WA Host bersifat opt-in).
- **UU PDP (UU No. 27 Tahun 2022):** Host dapat mengarsipkan Grup (`status = archived`, menghentikan cron & menonaktifkan tautan publik). Hapus akun mensyaratkan tidak ada sesi berstatus `billed` (atau mengarsipkan grup selesai dalam satu konfirmasi), lalu melakukan **anonimisasi permanen** (`email = NULL`, `google_sub = NULL`, `phone = NULL`, `display_name = "Mantan anggota"`, tanpa tabel pemetaan balik, cabut seluruh sesi) sambil mempertahankan baris angka ledger. Halaman publik Kebijakan Privasi & S&K mencantumkan data yang disimpan, hak hapus akun, penegasan Petepete tidak menampung dana, dan komitmen notifikasi insiden ≤ 3 × 24 jam.

---

## 7. Kontrak REST API (`apps/api` — `workers-rs` + Axum)

Semua endpoint mengembalikan envelope JSON standar `{ "data": ..., "error": { "code", "message", "details?" } }`.

| Kelompok | Endpoint | Catatan Utama |
| :--- | :--- | :--- |
| **Auth** | `GET /api/auth/google/start`, `GET /api/auth/google/callback` | BFF OAuth PKCE + cookie `__Host-session` |
| | `POST /api/auth/email-otp/request`, `POST /api/auth/email-otp/verify` | Rate-limited, SHA-256+salt, auto-link email |
| | `POST /api/auth/logout`, `GET /api/me`, `PATCH /api/me`, `DELETE /api/me` | Profil & hapus akun UU PDP |
| **Grup & Jadwal** | `GET /api/groups`, `POST /api/groups`, `GET /api/groups/:gid`, `PATCH /api/groups/:gid` | `POST` mendukung onboarding 1-langkah acara; `GET /:gid` agregat Beranda Grup |
| | `POST /api/groups/:gid/reset-share-token` | Rotasi `group_share_token` |
| | `POST/PATCH/DELETE /api/groups/:gid/members[/:mid]` | CRUD Anggota & Tamu |
| | `POST/PATCH/DELETE /api/groups/:gid/schedules[/:sid]` | CRUD Jadwal Rutin (`rrule`, `cost_template_json`, `lead_days`) |
| **Sesi & Biaya** | `POST /api/groups/:gid/sessions`, `GET /api/sessions/:sid`, `PATCH /api/sessions/:sid` | `GET /:sid` agregat Ruang Kerja Sesi + `ETag`/`rsvp_version` (polling 15 dtk Host) |
| | `POST /api/sessions/:sid/reset-rsvp-token` | Rotasi `rsvp_token` |
| | `POST/PATCH/DELETE /api/sessions/:sid/costs[/:cid]` | CRUD `Cost Item` (`draft` only) |
| | `PUT /api/sessions/:sid/participants/:mid` | Toggle `is_billed`, `weight_centi`, `custom_amount` (`draft` only) |
| | `GET /api/sessions/:sid/preview` | Kalkulasi live `settlement_core` + pesan validasi |
| | `POST /api/sessions/:sid/issue`, `POST /api/sessions/:sid/cancel-issue` | Wajib `Idempotency-Key`; atomik *Transaction Seal* + FIFO / rollback FIFO |
| **Bayar & Kas** | `POST /api/bills/:bid/payments` | Wajib `Idempotency-Key`; cicilan atau pelunasan penuh (`0 < nominal <= sisa`) |
| | `POST /api/groups/:gid/reimbursements` | Wajib `Idempotency-Key`; ganti talangan (`0 < nominal <= saldo positif`) |
| | `POST /api/groups/:gid/kas-expenses` | Wajib `Idempotency-Key` + `reason`; pengeluaran kas (`0 < nominal <= saldo(kas)`) |
| | `POST /api/groups/:gid/ledger/:txn_id/reverse` | Wajib `reason`; reverse transaksi (`bill_payment`, `reimbursement`, `kas_expense`) |
| | `GET /api/groups/:gid/ledger` | Riwayat kronologis, filter anggota/jenis, pagination cursor |
| **Publik** | `GET /api/public/share/:share_token` | Read-only dasbor grup/sesi, kas, & drill-down tagihan bebas PII |
| | `GET /api/public/rsvp/:rsvp_token`, `POST /api/public/rsvp/:rsvp_token` | Form & kirim RSVP (`draft` only, rate-limited) |
| | `GET /api/public/bills/:bill_token` | Halaman tagihan pribadi + Instruksi Pembayaran & opt-in WA Host |
| **Cron** | `#[event(scheduled)]` `"5 */6 * * *"` | Generate `Session` rutin jatuh tempo `<= lead_days` (`ON CONFLICT DO NOTHING`) |

---

## 8. Arsitektur UI Svelte SPA *Mobile-First* & Berbagi WhatsApp

1. **Login & Onboarding Adaptif (≤ 3 langkah):** Deteksi WebView otomatis; pilihan cepat **"Grup Rutin"** (Futsal/Badminton/Padel/Mini Soccer) atau **"Acara Sekali Jalan"** (Liburan/Outing/Acara Umum → langsung mendarat di Ruang Kerja Sesi).
2. **Beranda Grup (`/g/:gid`):**
   - Header nama grup, pengaturan, dan tombol **Bagikan *Share Link* (WA)**.
   - 3 Kartu Ringkas: `Kas Grup`, `Dana di Bendahara`, dan status tagihan / perlu diganti (+ kartu **"Ingatkan X orang"** bila ada tagihan terbuka > H+1).
   - 2 Tab: **Sesi** (sesi aktif/berikutnya, jadwal rutin, riwayat) dan **Kas & Saldo** (daftar *Perlu Diganti* vs *Belum Lunas* lintas sesi, riwayat ledger kronologis berbahasa santai, aksi *Catat Penggantian* & *Pengeluaran Kas*).
3. **Ruang Kerja Sesi (`/g/:gid/s/:sid`):**
   - Header sticky adaptif: **`+ Pos Biaya` (≤ 3 tap)** & **`Pratinjau & Tagih`** saat `draft`; **`+ Catat Bayar/Cicilan`** & **`Bagikan WA / PNG`** saat `billed`/`settled`.
   - Kartu **Target Budget & Rekap Kategori** otomatis tampil bila `target_budget` diisi (tersembunyi pada sesi rutin tanpa budget).
   - **4 Tab Konten:**
     1. **Ringkasan (*Settlement*):** Grid 2 kolom (*Perlu Diganti / Kredit* vs *Tagihan Patungan* dengan *progress bar* cicilan, tombol 1-klik *Lunas*, *Cicilan*, *Ingatkan WA*; atau pratinjau live saat `draft`).
     2. **Biaya:** Daftar `Cost Item`, filter kategori/penalang, badge `Semua` / `Sebagian (N)`, drawer opsional `qty × harga`.
     3. **Peserta:** Status RSVP (polling 15 dtk saat `draft`), toggle *Ikut Patungan*, bobot (`0,5×`, `1×`, `1,2×`, `2×`, custom), `Custom Share`, `+ Tambah Tamu`.
     4. **Pemasukan:** Log seluruh cicilan & penggantian sesi ini + aksi *Koreksi / Batalkan* beralasan wajib.
4. **Berbagi WA & Kartu Ringkasan PNG (*Client-Side*):**
   - Tombol `wa.me` + *Salin Teks* untuk *Share Link*, *RSVP Link*, pengingat tagihan massal/personal (*Bill Link*).
   - Render kartu ringkasan sesi ke PNG melalui **HTML5 Canvas 2D murni** di browser (`1080 × auto`, bebas PII, tombol *Unduh* + `navigator.share` di Android).
5. **3 Halaman Publik Tanpa Login:** `/share/:token`, `/rsvp/:token`, `/bill/:token` — muat < 2 detik di 4G, format Rupiah titik (`Rp 500.000`), tanggal Indonesia (`15 Des 2026`), status selalu disertai teks + ikon (bukan warna saja).

---

## 9. Konvensi Backlog, Definition of Done & 9 Epic / 32 Tiket MVP (89 SP)

### Konvensi & Kapasitas
- **Total MVP:** **9 Epic, 32 Tiket, 89 Story Point** (Fibonacci `1, 2, 3, 5, 8`; asumsi 1 SP ≈ setengah hari kerja solo dev + AI → **4 sprint bangun + 1 sprint polish & beta = 10 minggu**).
- **Lapisan:** `CORE` (`settlement_core`), `DB` (D1 SQLite), `API` (`workers-rs`/Axum), `CRON` (CF Cron), `WEB` (Svelte SPA), `OPS` (CI/Sentry/Backup/Deploy).
- **Kandidat pertama digeser bila jadwal mepet:** `PP-REL-02` (bagian flag batas paket Gratis/Pro) dan `PP-SHR-03` (render PNG Canvas 2D — teks WA tetap berjalan).

### Definition of Done (Berlaku Semua Tiket)
- [ ] Acceptance criteria terpenuhi dan diuji manual di HP Android kelas menengah bawah pada **Chrome** dan **in-app browser WhatsApp** (untuk alur login & tautan publik).
- [ ] Seluruh logika uang (`settlement_core`, `bind_rupiah`, ledger 3-akun, FIFO, reversal) memiliki unit/integration test; 100% Rupiah integer tanpa float.
- [ ] Otorisasi per grup diuji: Host Grup A tidak dapat membaca/mengubah data Grup B; endpoint publik lolos uji nol PII.
- [ ] Teks UI berbahasa Indonesia santai; semua status disertai teks + ikon (bukan warna saja).
- [ ] Error dilaporkan ke Sentry dengan PII scrubbing aktif (nol `email`, `phone`, `token`, `Cookie` di log).

---

### Epic 1: FND — Fondasi & Integritas D1 (4 tiket, 13 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-FND-01 | Setup monorepo (`apps/web`, `apps/api`, `crates/settlement_core`, `migrations/`), lingkungan staging & prod CF Pages + Workers Route `<domain>/api/*`, CI | Jalan lokal dengan satu perintah (`wrangler dev` + `vite`); push ke `main` menjalankan `cargo test`, typecheck Svelte, dan migrasi D1 ke staging; nol secret di repo | 3 | OPS, WEB, API | — |
| PP-FND-02 | Skema 16 tabel D1 + trigger *append-only* & *Transaction Seal* (`ledger_seal_guard`) + helper `bind_rupiah(i64)` & batch chunking ≤ 15 baris | Migrasi bersih dari nol; transaksi tak seimbang atau lupa seal ditolak di `wrangler d1 --local` **dan** remote staging; `UPDATE`/`DELETE` pada `ledger_entries` ditolak; `bind_rupiah` lolos uji nominal > `i32::MAX` (mis. Rp50 miliar) | 5 | DB, API | FND-01 |
| PP-FND-03 | Middleware otorisasi per grup (`Host` policy + scoped query) & anti-CSRF header `Origin` | Hanya Host grup yang dapat membaca data privat dan menulis mutasi; uji otomatis 2 grup memverifikasi Host A ditolak (`403`/`404`) saat mengakses Grup B | 3 | API | FND-02 |
| PP-FND-04 | Sentry PII-scrubbed (Svelte + Workers) + backup harian `wrangler d1 export` + PWA `manifest.webmanifest` | Error uji muncul di Sentry tanpa `email`/`phone`/`token`/`Cookie`; workflow GitHub Actions backup harian teruji restore 1× ke DB uji; tombol *Add to Home Screen* Android muncul | 2 | OPS, WEB, API | FND-01 |

### Epic 2: AUTH — Autentikasi Zero-Cost & UU PDP (3 tiket, 10 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-AUTH-01 | Google OAuth 2.0/OIDC (PKCE `S256`, `state`/`nonce` di cookie HMAC, verifikasi `id_token` via Web Crypto JWKS) + cookie same-origin `__Host-session` | Login 1-tap sukses di Chrome/Safari Android; cookie `HttpOnly; Secure; SameSite=Lax; Path=/` bekerja di `<domain>/api/*`; sesi bertahan 30 hari *sliding* dan tercabut saat logout | 3 | API, WEB | FND-01, FND-02 |
| PP-AUTH-02 | Email OTP 6 digit (adapter Resend Free 100/hari, siap pindah Brevo) + account linking + deteksi WebView WhatsApp | OTP berlaku 10 mnt, disimpan SHA-256+salt (< 1 ms CPU), maks 5 salah, cooldown 60 dtk, maks 5/email/jam; email cocok otomatis tertaut ke akun Google; saat dibuka di WebView WA, Email OTP tampil utama + panduan buka di Chrome | 5 | API, WEB | AUTH-01 |
| PP-AUTH-03 | Profil Host (Nama Tampilan), Arsip Grup (`status = archived`), & Hapus Akun anonimisasi permanen (UU PDP) | Login Email OTP pertama meminta Nama Tampilan; Arsip Grup menghentikan cron & menonaktifkan tautan publik; Hapus Akun menolak bila ada sesi `billed` (menawarkan arsip grup selesai), lalu mengubah permanen PII menjadi `"Mantan anggota"` tanpa menghapus angka ledger | 2 | API, WEB | FND-02, AUTH-01 |

### Epic 3: GRP — Grup, Anggota & Jadwal Rutin (4 tiket, 10 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-GRP-01 | Onboarding adaptif ≤ 3 langkah (6 template: *Futsal, Badminton, Padel, Mini Soccer, Liburan/Outing, Acara Umum*) | Host memilih alur *"Grup Rutin"* (sampai Beranda Grup ≤ 3 layar) atau *"Acara Sekali Jalan"* (otomatis membuat 1 `Group` + 1 `Session` dan langsung masuk Ruang Kerja Sesi); kategori saran terisi otomatis | 3 | API, WEB | AUTH-01 |
| PP-GRP-02 | Manajemen Anggota & Tamu (`host \| member \| guest`, bobot default `weight_centi`, nomor WA opsional) | Tambah/edit/nonaktifkan Anggota & Tamu (tamu cukup nama); nomor WA tersimpan privat dan tidak pernah bocor di respons publik; tamu tetap dapat dipilih ulang di sesi berikutnya | 2 | API, WEB | GRP-01 |
| PP-GRP-03 | Pengaturan Grup (`rounding_unit`, Instruksi Pembayaran manual + opt-in WA Host, reset *Share Link*) | Host mengatur `rounding_unit ∈ {1, 100, 500, 1000}` (berlaku untuk sesi belum ditagih), daftar rekening/e-wallet manual, opt-in nomor WA Host, dan rotasi `group_share_token` | 2 | API, WEB | GRP-01 |
| PP-GRP-04 | Manajemen `Schedule` (`rrule` ringan WIB→UTC, `cost_template_json`, `lead_days` 1–7 hari) & Cron *catch-up* `"5 */6 * * *"` | Form buat jadwal muat di 1 layar; Cron `#[event(scheduled)]` membuat sesi `draft` jatuh tempo `<= lead_days`, menyalin template biaya & peserta sesi sebelumnya; eksekusi ganda tidak menciptakan duplikat (`UNIQUE(schedule_id, starts_at)`) | 3 | API, CRON, WEB | GRP-01, FND-02 |

### Epic 4: SES — Sesi, Biaya, Budget & RSVP (5 tiket, 13 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-SES-01 | Beranda Grup (`/g/:gid`, 2 tab) & Ruang Kerja Sesi (`/g/:gid/s/:sid`) + kartu Target Budget & Rekap Kategori adaptif | `GET /api/groups/:gid` dan `GET /api/sessions/:sid` dimuat < 2 dtk di 4G; kartu *Target Budget / Sisa Budget* & bilah serapan muncul otomatis hanya bila `target_budget > 0`, selalu menampilkan rekap per kategori | 3 | API, WEB | GRP-01 |
| PP-SES-02 | State machine `Session` (`draft → billed ↔ settled`) & CRUD Sesi sekali jalan (1 hari / multi-hari `ends_at`) | Transisi di luar aturan ditolak API; `Cost Item` dan `Participant` terkunci saat status `billed`/`settled` (hanya bisa diubah lewat *Batalkan Tagihan*) | 2 | API, WEB | FND-02, GRP-01 |
| PP-SES-03 | Tab Biaya: input `Cost Item` ≤ 3 tap + drawer opsional `qty × unit_price` (`qty ≥ 1`) + Penalang + `scope: all \| subset` | Jalur cepat `kategori → nominal → simpan` ≤ 3 tap (default `qty = 1`, penalang = Host); drawer `qty × harga` menghitung `i64` eksak; toggle *"Hanya untuk…"* mengecualikan peserta `Custom Share`; filter kategori & penalang bekerja | 3 | API, WEB | SES-02, GRP-02 |
| PP-SES-04 | Halaman publik RSVP Web (`/rsvp/:token`, `POST` rate-limited) & polling ringan Host (15 dtk + `rsvp_version`/ETag) | Peserta memilih nama atau mengetik nama tamu baru selama sesi `draft` (setelah `billed` tampil baca-saja *"Sesi sudah ditagih"*); `GET` tidak pernah bermutasi (aman crawler WA); layar Host polling 15 dtk otomatis jeda saat tab tidak aktif (`304 Not Modified`) | 3 | API, WEB | SES-02, GRP-02 |
| PP-SES-05 | Tab Peserta Sesi (status RSVP, toggle *Ikut Patungan*, bobot `weight_centi`, `Custom Share`, `+ Tambah Tamu`) | *Ikut Patungan* terisi otomatis dari RSVP `"Ikut"` namun bebas di-toggle Host; preset bobot (`0,5×`, `1×`, `1,2×`, `2×`) + input custom; input `Custom Share` opsional inline; `+ Tambah Tamu` di layar yang sama | 2 | API, WEB | SES-02, SES-04 |

### Epic 5: CALC — Mesin Kalkulasi `settlement_core` & Terbit Tagihan (3 tiket, 12 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-CALC-01 | Crate Rust murni `crates/settlement_core` (`preview`, validasi, generator `BalancedLedgerTxn`) | Nol floating-point (`weight_centi` + rasional `i128`), `Custom Share` = total final sesi, `rounding_unit` selalu `ceil` ke `kas`, `amount_due` memotong kredit lama + talangan sesi ini; ≥ 15 unit test native (`cargo test`) termasuk seluruh 5 *Golden Test Cases* (GC-1 s.d. GC-5) dan kasus error | 5 | CORE | FND-01 |
| PP-CALC-02 | Endpoint `GET /api/sessions/:sid/preview` & Layar Pratinjau Tagihan live | Menampilkan rincian per orang per pos, `Share`, `Credit Applied`, `Amount Due`, proyeksi saldo, dan `"Masuk kas: RpX"`; tombol *Terbitkan Tagihan* terblokir dengan pesan bahasa Indonesia jelas bila validasi gagal | 2 | API, WEB | CALC-01, SES-03, SES-05 |
| PP-CALC-03 | Endpoint `POST /api/sessions/:sid/issue` (atomik + FIFO) & `POST /api/sessions/:sid/cancel-issue` (reverse + rollback FIFO) | Satu `D1Database::batch()` tersegel (*Transaction Seal*) menerbitkan `bills`, `bill_token`, entri ledger, dan rekonsiliasi FIFO ke `Bill` lama `unpaid`/`partial`; idempoten via `Idempotency-Key`; tagihan `amount_due = 0` langsung `paid`; `cancel-issue` ditolak jika ada `Payment` aktif dan menarik kembali alokasi FIFO secara atomik | 5 | API, DB, CORE | CALC-01, FND-02, SES-02 |

### Epic 6: PAY — Pembayaran Manual, Cicilan & Penggantian (4 tiket, 11 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-PAY-01 | Endpoint `POST /api/bills/:bid/payments` (cicilan & pelunasan penuh) + modal cepat & 1-klik *Tandai Lunas* | Validasi ketat `0 < nominal <= sisa tagihan`; metode (`Transfer Bank`, `Tunai`, `E-Wallet / QRIS`, `Lainnya`) + catatan; idempoten; 1 `D1Database::batch()` memposting `+member` / `−holding`, memperbarui `bills.paid_amount` & status (`partial`/`paid`), serta otomatis memindahkan `Session` ke `settled` saat seluruh `Bill` lunas | 3 | API, WEB | CALC-03 |
| PP-PAY-02 | Tab Ringkasan Sesi (*Perlu Diganti* vs *Tagihan*) & Tab Pemasukan (log cicilan) | Grid 2 kolom (*Perlu Diganti / Kredit* vs *Tagihan Patungan* dengan *progress bar* cicilan, 1-klik *Lunas*, *Cicilan*, *Ingatkan WA*); Tab Pemasukan menampilkan seluruh log setoran sesi + tombol *Batalkan / Koreksi* | 3 | WEB | PAY-01 |
| PP-PAY-03 | Endpoint `POST /api/groups/:gid/reimbursements` & modal *Catat Penggantian Penalang* | Validasi `0 < nominal <= saldo positif penalang` (tidak diblokir `holding`); memposting `−member` / `+holding`; menampilkan catatan ramah bila `Dana di Bendahara` sementara negatif | 2 | API, WEB | CALC-03 |
| PP-PAY-04 | Halaman publik Tagihan Pribadi (`/bill/:token`) tanpa login | Dimuat < 2 dtk di 4G; menampilkan rincian `Cost Item` yang ditanggung, `Share`, `Credit Applied`, progres cicilan & sisa tagihan, Instruksi Pembayaran Host + tombol salin nominal/rekening, dan tombol *"Konfirmasi Bayar via WA"* (opt-in nomor WA Host); nol PII anggota lain; `Referrer-Policy: no-referrer` + `noindex` | 3 | API, WEB | CALC-03, GRP-03 |

### Epic 7: LDG — Buku Kas 3-Akun & Tautan Berbagi (3 tiket, 8 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-LDG-01 | Query `Ledger.balances` (hitung langsung 3 akun: `member`, `kas`, `holding`) & `GET /api/groups/:gid/ledger` | Saldo selalu dihitung dari `SUM(amount)` di `ledger_entries` (tanpa cache) dan cocok 100% dengan hitungan manual di test; riwayat mendukung filter per anggota/jenis dan cursor pagination | 2 | API, DB | FND-02, CALC-03 |
| PP-LDG-02 | Tab Kas & Saldo di Beranda Grup + aksi *Pengeluaran Kas* (`kas_expense`) & *Koreksi/Reversal* | Menampilkan `Kas Grup`, `Dana di Bendahara`, ringkasan saldo anggota, dan riwayat kronologis berbahasa santai (*"Andi bayar Rp45.000"*); `kas_expense` memvalidasi `0 < nominal <= saldo(kas)` + alasan wajib; `reversal` menolak reverse ganda (`UNIQUE(reverses_txn_id)`), wajib alasan, dan tanpa batas keras 24 jam | 3 | API, WEB | LDG-01, PAY-01 |
| PP-LDG-03 | Halaman publik *Share Link* Grup (`/share/:token`) read-only + drill-down rincian tagihan bebas PII | Menampilkan dasbor anggaran/kategori sesi, *Perlu Diganti* vs *Tagihan*, dan riwayat buku kas kronologis; peserta dapat mengklik namanya untuk melihat rincian pos biaya + Instruksi Pembayaran + tombol konfirmasi WA; lolos tes nol PII (`email`, `google_sub`, `phone` anggota tidak pernah ada di JSON/HTML) | 3 | API, WEB | LDG-01, PAY-04 |

### Epic 8: SHR — Berbagi WhatsApp, Pengingat & Kartu PNG (3 tiket, 6 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-SHR-01 | Generator pesan & tombol `wa.me` + *Salin Teks* (*Share Link*, *RSVP Link*, tagihan massal, pengingat personal *Bill Link*) | Format pesan berbahasa Indonesia santai rapi di WhatsApp Android/iOS; tombol salin satu ketuk dengan toast konfirmasi; peserta bernomor WA dapat dikirimi personal lewat `wa.me/62...` (hanya dari sisi Host) | 2 | WEB | PAY-04, LDG-03 |
| PP-SHR-02 | Kartu *"Ingatkan X orang"* (H+1) di Beranda Grup & Ruang Kerja Sesi | Otomatis muncul bila ada `Bill` berstatus `unpaid`/`partial` lebih dari 24 jam sejak sesi diterbitkan; membuka daftar cepat tombol pengingat WA per orang atau salin daftar massal | 1 | WEB | SHR-01 |
| PP-SHR-03 | Render Kartu Ringkasan Sesi ke gambar PNG *client-side* (HTML5 Canvas 2D) | Render langsung di browser (`1080 × auto`, 0 dependensi berat, 0 CPU Workers) memuat Nama Grup, Judul & Tanggal Sesi, Total Biaya (+ Sisa Budget bila ada), `Lunas X dari Y`, status ringkas peserta, dan Saldo Kas Grup — bebas PII; tombol *Unduh PNG* + `navigator.share` teruji di Android | 3 | WEB | LDG-03, SHR-01 |

### Epic 9: REL — Privasi, Metrik & Beta Web (3 tiket, 6 SP)

| ID | Tiket | Acceptance Criteria | SP | Lapisan | Dep |
| :--- | :--- | :--- | :--- | :--- | :--- |
| PP-REL-01 | Halaman publik Kebijakan Privasi & Syarat Ketentuan (`/privacy`, `/terms`) | Memuat daftar data pribadi yang disimpan, hak hapus akun & anonimisasi (UU PDP), penegasan Petepete tidak menampung dana, komitmen notifikasi insiden ≤ 3×24 jam; memenuhi syarat verifikasi Google OAuth | 1 | WEB | FND-01 |
| PP-REL-02 | Pelacakan 4 metrik validasi MVP + flag batas paket Gratis/Host Pro manual *(kandidat pertama digeser bila jadwal mepet)* | Mencatat ringan: durasi buat sesi→terbit, jumlah tagihan terbit, median waktu menuju lunas, dan rasio akses tautan publik tanpa login; flag `groups.plan` menerapkan batas Gratis (`1 grup aktif, 1 jadwal rutin, 20 peserta/sesi`) dengan aktivasi Pro manual via admin DB | 2 | API, DB, WEB | CALC-03, PAY-01 |
| PP-REL-03 | Beta tertutup web 5–10 grup di domain produksi Cloudflare | 5–10 grup aktif (campuran olahraga rutin + minimal 2–3 acara sekali jalan) menjalani minimal 2 siklus patungan di HP Android kelas menengah bawah (Chrome & WebView WA); error rate API/frontend < 1%, seluruh data buku kas terverifikasi seimbang | 3 | OPS, WEB, API | Semua P0 |

---

## 10. Rencana Sprint 10 Minggu (5 Sprint × 2 Minggu, 89 SP)

| Sprint | Fokus Utama | Tiket | Total SP |
| :--- | :--- | :--- | :---: |
| **Sprint 1** (M1–M2) | Fondasi monorepo, D1 + *Transaction Seal*, isolasi authz, Google OAuth, UU PDP & Privasi | `PP-FND-01..04`, `PP-AUTH-01`, `PP-AUTH-03`, `PP-REL-01` | **19 SP** |
| **Sprint 2** (M3–M4) | Email OTP + WebView WA, Onboarding 6 template, Grup/Anggota/Jadwal/Cron, & `settlement_core` + 5 *golden tests* | `PP-AUTH-02`, `PP-GRP-01..04`, `PP-CALC-01` | **20 SP** |
| **Sprint 3** (M5–M6) | Ruang Kerja Sesi, Budget/Kategori, `Cost Item`, RSVP Web + polling, Peserta, Pratinjau, & Terbit/Batal Tagihan + FIFO | `PP-SES-01..05`, `PP-CALC-02`, `PP-CALC-03` | **20 SP** |
| **Sprint 4** (M7–M8) | Pembayaran manual & cicilan, Penggantian penalang, halaman publik `/bill/:token` & `/share/:token`, Layar Kas 3-akun & Reversal | `PP-PAY-01..04`, `PP-LDG-01..03` | **19 SP** |
| **Sprint 5** (M9–M10) | Berbagi WA, kartu *"Ingatkan X orang"*, Canvas 2D PNG, metrik/flag plan, & **Beta Tertutup Web 5–10 Grup** (+ cadangan bugfix) | `PP-SHR-01..03`, `PP-REL-02`, `PP-REL-03` | **11 SP** |

**Jalur Kritis:** `PP-FND-01` → `PP-FND-02` (*Transaction Seal* di D1 lokal & remote) → `PP-CALC-01` (`settlement_core`) → `PP-CALC-03` (`issue` + FIFO) → `PP-PAY-01..04` → `PP-REL-03`. Jika akhir Sprint 3 (Minggu 6) meleset, tunda `PP-REL-02` (flag plan) dan/atau `PP-SHR-03` (PNG) terlebih dahulu — jangan memangkas integritas ledger atau halaman tagihan publik.

---

## 11. Out of Scope MVP & Backlog P1 / P2

Dibuka setelah melewati gerbang validasi MVP (**30 grup aktif dengan retensi sesi ke-4 ≥ 60%**):

- **P1 — Otomasi Pembayaran & Kolaborasi:**
  - Payment Gateway (Xendit/Midtrans sub-account, QRIS/VA/e-wallet dinamis, webhook idempoten di atas `payments.source = 'gateway'` + `payment_events`).
  - Unggah foto nota/struk (Cloudflare R2) & scan struk OCR.
  - Multi-admin / co-host & transfer kepemilikan Host.
  - Login Member opsional (klaim `group_members.user_id`), Passkey/WebAuthn, dan Web Push notification.
  - Deposit / top-up saldo anggota & status pembayaran ke vendor (`Lunas / DP / Belum Bayar` pada `Cost Item`).
  - Billing langganan otomatis Host Pro, kartu PNG rekap bulanan, dan ekspor CSV/Excel/PDF.
- **P2 — Utilitas Lanjut & Mobile Native:**
  - Optimasi saran transfer antar-peserta (*who-pays-whom*).
  - Durable Objects + WebSocket Hibernation untuk RSVP *real-time* sub-detik (bila skala melewati kuota polling Free).
  - Service Worker offline cache (PWA penuh) dan/atau aplikasi mobile native (Android/iOS) bila terbukti dibutuhkan pengguna.
