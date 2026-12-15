# Riset Teknis: `workers-rs` + Cloudflare D1 untuk Double-Entry Ledger, Cron Triggers, dan RSVP Web

- **Tiket terkait:** [WF-2](../../issues/0002-riset-workers-rs-d1-ledger-dan-cron.md) (induk: [WF-1](../../issues/0001-peta-penggabungan-prd-dan-tiket-petepete.md))
- **Konteks arsitektur:** [ADR-0001 — Stack Web-only SPA di Cloudflare (Svelte + Rust + D1)](../adr/0001-web-only-cloudflare-stack.md)
- **Sumber:** Verifikasi primer terhadap dokumentasi resmi Cloudflare (`developers.cloudflare.com`), SQLite (`sqlite.org`), dan repositori/dokumentasi crate `worker` (`github.com/cloudflare/workers-rs`, `docs.rs/worker`).

---

## Ringkasan Eksekutif

Stack **Rust (`workers-rs` + Axum) di Cloudflare Workers + Cloudflare D1 (SQLite)** **layak penuh** untuk tulang punggung double-entry ledger, penjadwalan sesi rutin, dan RSVP web `Petepete MVP` — dengan **lima penyesuaian arsitektural wajib** dibanding desain awal Elixir/PostgreSQL/Oban/Phoenix Channels:

1. **Transaksi & invarian ledger di D1:** D1 **menolak** statement SQL `BEGIN TRANSACTION` / `COMMIT` / `SAVEPOINT`. Semua penulisan atomik harus menggunakan **`D1Database::batch()`**. Karena SQLite tidak memiliki `DEFERRABLE` constraint trigger seperti PostgreSQL, penegakan `SUM(amount) = 0` di level database diterapkan lewat **pola *Transaction Seal* (`BEFORE UPDATE` pada `ledger_txns` saat transisi `sealed: 0 -> 1`)** + **deferred foreign key `ledger_seal_guard`** + trigger `BEFORE UPDATE`/`BEFORE DELETE` untuk proteksi *append-only*.
2. **Jebakan tipe integer `i64` di batas D1 ↔ `workers-rs`:** D1 menolak JS `BigInt`, dan `D1Type::Integer` pada `workers-rs` saat ini bertipe `i32` (issue `#1158`). Domain murni Rust (`settlement_core`) tetap memakai `i64` untuk Rupiah, tetapi lapisan adapter D1 wajib memakai helper binding aman (maksimal `Number.MAX_SAFE_INTEGER` = $2^{53} - 1$ lewat `D1Type::Integer(i32)` atau `D1Type::Real(f64)` yang dikonversi ke `INTEGER` oleh SQLite *type affinity*) dan menyimpan timestamp sebagai teks **ISO-8601 UTC**.
3. **Bundle size & `axum` di WASM:** Cloudflare telah **menghapus batas ukuran bundle terkompresi (3 MiB/10 MiB)** dan menggantinya dengan **64 MiB *uncompressed*** untuk Free maupun Paid plan (per pembaruan September 2026). Risiko ukuran WASM dari `axum` teratasi, namun `axum` wajib dikompilasi dengan `default-features = false`, handler async memakai `#[worker::send]`, dan **CPU time Free plan hanya 10 ms/invokasi** (Paid $5/bln hingga 30 detik–5 menit).
4. **Cron Triggers (`#[event(scheduled)]`):** Berjalan mulus di `workers-rs`, selalu dalam zona waktu **UTC** (`00:05 WIB` = `"5 17 * * *"`), **tidak memiliki *auto-retry*** bila gagal, dan tetap dapat mengalami eksekusi duplikat langka. Pola wajib: jadwalkan berkala (mis. tiap 6 jam / beberapa kali sehari) dengan logika *catch-up* idempoten + `UNIQUE(event_id, starts_at)` + `INSERT OR IGNORE` di D1.
5. **Update RSVP web:** Untuk MVP solo developer, **polling ringan ke D1** (hanya di layar host, interval 15 detik, jeda otomatis via *Page Visibility API*, dan cek `rsvp_version`/`ETag`) jauh lebih sederhana dan memadai dibanding **Durable Objects + WebSocket Hibernation** — meski SQLite-backed Durable Objects kini sudah tersedia di Free plan.

---

## 1. Transaksi Atomik & Penegakan Invarian Double-Entry Ledger di Cloudflare D1

### 1.1 Perilaku Transaksi di Cloudflare D1 (`D1Database::batch()` vs `BEGIN` / `SAVEPOINT`)

- **Explicit SQL transaction control ditolak:** Cloudflare D1 mengelola transaksi secara otomatis dan secara eksplisit **menolak** perintah transaksi SQL (`BEGIN`, `BEGIN TRANSACTION`, `COMMIT`, `END`, `ROLLBACK`, `SAVEPOINT`, `RELEASE`, `ROLLBACK TO`) saat dieksekusi melalui Worker binding (`prepare`, `exec`, `batch`) maupun D1 REST API ([D1 Worker API — `D1Database`](https://developers.cloudflare.com/d1/worker-api/d1-database/)).
- **Transaksi atomik via `D1Database::batch()`:** Untuk menjalankan beberapa statement secara atomik (*all-or-nothing*), aplikasi mengirimkan daftar `D1PreparedStatement` ke `db.batch(vec![...])`. D1 mengeksekusi seluruh statement secara berurutan dalam **satu transaksi SQLite** dan **satu *network round-trip***. Jika ada satu saja statement yang gagal (termasuk error constraint atau `RAISE(ABORT, ...)` dari trigger), D1 **otomatis me-rollback seluruh batch** ([D1 Worker API — `D1Database`](https://developers.cloudflare.com/d1/worker-api/d1-database/)).
- **Bersifat statis (non-interaktif):** Berbeda dari `Ecto.Multi` atau koneksi PostgreSQL interaktif, `D1Database::batch()` tidak mengizinkan kode Rust membaca hasil `SELECT` di tengah transaksi lalu bercabang secara kondisional sebelum commit. Oleh karena itu, seluruh guard kondisi (seperti mencegah double-issue sesi atau double-confirm pembayaran) harus dikodekan langsung di dalam SQL — misalnya `UPDATE ... WHERE status = 'draft'` disertai constraint `UNIQUE` / idempotency key atau trigger guard yang menggagalkan seluruh batch bila prasyarat tidak terpenuhi ([D1 Worker API — `D1Database`](https://developers.cloudflare.com/d1/worker-api/d1-database/)).
- **`exec()` bukan untuk query operasional:** `D1Database::exec()` mengeksekusi SQL mentah tanpa parameter binding (rentan SQL injection), tetap menolak `BEGIN`/`COMMIT`, dan ditujukan hanya untuk skrip migrasi/pemeliharaan ([D1 Worker API — `D1Database`](https://developers.cloudflare.com/d1/worker-api/d1-database/)).

### 1.2 Dukungan & Batasan SQLite `TRIGGER`, `CHECK`, dan `FOREIGN KEY` di D1

Verifikasi terhadap dokumentasi resmi SQLite dan D1 menunjukkan perbedaan mendasar dibanding PostgreSQL:

| Fitur | PostgreSQL (PRD Awal) | SQLite / Cloudflare D1 | Dampak ke Desain Ledger |
| --- | --- | --- | --- |
| `BEFORE UPDATE` / `BEFORE DELETE` + `RAISE(ABORT, msg)` | Didukung | **Didukung penuh** ([SQLite `CREATE TRIGGER`](https://www.sqlite.org/lang_createtrigger.html)) | Proteksi **append-only** pada `ledger_entries` dan `ledger_txns` dapat ditegakkan 100% di level DB. |
| `CREATE CONSTRAINT TRIGGER ... DEFERRABLE INITIALLY DEFERRED` | Didukung | **Tidak ada di SQLite** ([SQLite `CREATE TRIGGER`](https://www.sqlite.org/lang_createtrigger.html)) | Tidak bisa membuat trigger `AFTER INSERT` yang ditunda hingga `COMMIT`. |
| `FOR EACH STATEMENT` trigger | Didukung | **Tidak ada di SQLite** (hanya `FOR EACH ROW`) ([SQLite `CREATE TRIGGER`](https://www.sqlite.org/lang_createtrigger.html)) | Trigger `AFTER INSERT ON ledger_entries` akan selalu terpicu tepat setelah baris pertama (`SUM != 0`) dan langsung gagal. |
| Subquery di dalam `CHECK (...)` | Terbatas | **Dilarang di SQLite** ([SQLite `CREATE TABLE`](https://www.sqlite.org/lang_createtable.html)) | `CHECK ((SELECT SUM(amount) ...) = 0)` tidak valid secara sintaksis. |
| `DEFERRABLE INITIALLY DEFERRED` | Untuk FK, UNIQUE, PK, Constraint Trigger | **Hanya untuk `FOREIGN KEY`** ([SQLite Foreign Keys](https://www.sqlite.org/foreignkeys.html)); D1 mengaktifkan `PRAGMA foreign_keys = ON` secara default ([D1 Foreign Keys](https://developers.cloudflare.com/d1/sql-api/foreign-keys/)) | Bisa dimanfaatkan untuk memaksa sebuah `ledger_txn` wajib disegel sebelum `COMMIT`! |

> **Catatan `RAISE(ABORT)` di dalam `D1Database::batch()`:** Di SQLite murni, `RAISE(ABORT, msg)` membatalkan statement saat ini dengan kode error `SQLITE_CONSTRAINT` ([SQLite `CREATE TRIGGER`](https://www.sqlite.org/lang_createtrigger.html)). Ketika statement tersebut berjalan di dalam `D1Database::batch()`, kegagalan satu statement membuat D1 **me-rollback seluruh transaksi batch secara otomatis** ([D1 Worker API — `D1Database`](https://developers.cloudflare.com/d1/worker-api/d1-database/)).

### 1.3 Pola yang Direkomendasikan untuk Menegakkan `SUM(amount) = 0` & Append-Only secara Atomik

Perbandingan tiga pola untuk D1:

1. **Pola A — *Transaction Seal Gate* + *Deferred FK Guard* di dalam `D1Database::batch()` *(Direkomendasikan)***
   - Mempertahankan skema *compound journal entry* persis seperti PRD awal (`1 ledger_txns` ↔ `N ledger_entries`, mis. 1 entri `kas` + 12 entri `member:<id>`).
   - **Cara kerja (terverifikasi pada engine SQLite 3):**
     1. Buat tabel penjaga 1 baris `ledger_seal_guard(ok INTEGER PRIMARY KEY CHECK (ok = 1))` berisi tepat satu baris `(1)` (dilindungi trigger no-insert/no-update/no-delete).
     2. Tabel `ledger_txns` memiliki kolom:
        ```sql
        sealed INTEGER NOT NULL DEFAULT 0
          CHECK (sealed IN (0, 1))
          REFERENCES ledger_seal_guard(ok) DEFERRABLE INITIALLY DEFERRED
        ```
     3. Trigger **append-only** pada `ledger_entries`:
        - `BEFORE UPDATE` → `RAISE(ABORT, 'ledger_entries is append-only')`.
        - `BEFORE DELETE` → `RAISE(ABORT, 'ledger_entries is append-only')`.
        - `BEFORE INSERT` → tolak jika `(SELECT sealed FROM ledger_txns WHERE id = NEW.txn_id) != 0` (mencegah penyisipan entri ke transaksi yang sudah disegel).
     4. Trigger **seal & immutability** pada `ledger_txns`:
        - `BEFORE DELETE` → `RAISE(ABORT, 'ledger_txns is append-only')`.
        - `BEFORE UPDATE` → hanya mengizinkan satu transisi sekali seumur hidup `OLD.sealed = 0` → `NEW.sealed = 1` tanpa mengubah kolom lain; **pada saat penyegelan**, trigger memverifikasi:
          - `(SELECT COUNT(*) FROM ledger_entries WHERE txn_id = NEW.id) >= 2`, dan
          - `(SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE txn_id = NEW.id) = 0`.
          Bila melanggar → `RAISE(ABORT, ...)` → seluruh `D1Database::batch()` di-rollback!
     5. Alur penulisan dalam satu `D1Database::batch([...])`:
        - Statement 1: `INSERT INTO ledger_txns (..., sealed) VALUES (..., 0)` (diizinkan sementara di tengah transaksi karena FK `DEFERRABLE INITIALLY DEFERRED`).
        - Statement 2..k: `INSERT INTO ledger_entries (...) VALUES (...)`.
        - Statement terakhir: `UPDATE ledger_txns SET sealed = 1 WHERE id = ?1`.
     6. **Jaminan anti-lupa (*fail-closed*):** Jika ada bug aplikasi atau skrip yang lupa menjalankan statement `UPDATE ... SET sealed = 1`, maka saat batch melakukan `COMMIT`, SQLite mengevaluasi deferred FK `sealed = 0 REFERENCES ledger_seal_guard(ok)` → gagal dengan `FOREIGN KEY constraint failed` → seluruh batch di-rollback!
   - **Verifikasi implementasi yang wajib dicatat untuk tiket skema (`WF-8` / `PP-FND-02`):** Pastikan tes integrasi dijalankan di `wrangler d1 --local` **dan** remote D1 staging untuk memverifikasi perilaku `DEFERRABLE INITIALLY DEFERRED` di dalam `batch()`. Jika suatu saat dibutuhkan fallback tanpa deferred FK, inti pola *seal* (`BEFORE UPDATE` trigger `0 -> 1` + `WHERE t.sealed = 1` pada query pembacaan + tipe `BalancedLedgerTxn` di `settlement_core`) tetap berfungsi penuh — atau tambahkan `PRAGMA defer_foreign_keys = ON` di awal batch ([D1 Foreign Keys](https://developers.cloudflare.com/d1/sql-api/foreign-keys/)).

2. **Pola B — *Paired Transfer Single-Row* (`from_account`, `to_account`, `amount > 0`)**
   - Setiap baris secara otomatis berjumlah nol tanpa trigger `SUM = 0`.
   - **Kelemahan:** Harus melakukan `UNION ALL` untuk menghitung saldo per akun, dan memaksa transaksi majemuk (seperti *billing* satu sesi untuk N peserta atau koreksi multi-akun) dipecah menjadi banyak baris terpisah. Kurang cocok jika ingin mempertahankan semantik entri bertanda (`ledger_entries.amount`) dari PRD awal.

3. **Pola C — Validasi aplikasi saja + trigger append-only**
   - `settlement_core` menjamin `SUM == 0`, namun database sendiri tidak melindungi diri dari bug migrasi atau kode baru yang salah menulis ke `ledger_entries`. Tidak memenuhi kriteria penerimaan PRD (`txn tidak seimbang ditolak` di level skema DB).

**Kesimpulan Bagian 1:** Gunakan **Pola A** ditambah validasi domain *compile-time/constructor* `BalancedLedgerTxn` di `settlement_core` sebagai pertahanan berlapis (*defense-in-depth*).

### 1.4 Batasan Operasional D1 yang Berdampak Langsung pada Ledger

Berdasarkan [D1 Limits](https://developers.cloudflare.com/d1/platform/limits/) dan [D1 Worker API](https://developers.cloudflare.com/d1/worker-api/d1-database/):

| Batasan D1 | Nilai Resmi | Implikasi untuk `Petepete MVP` |
| --- | --- | --- |
| **Maks. bound parameters per query** | **100** | Saat `Billing.issue` menulis entri untuk 20+ peserta (`21 × 5 kolom = 105` param), **jangan** gabung ke 1 multi-row `INSERT` besar. Kirim sebagai statement `INSERT` terpisah (atau *chunk* ≤ 15 baris) di dalam satu `D1Database::batch()`. |
| **Maks. panjang SQL statement** | **100 KB** (100.000 byte) | Aman untuk statement per baris atau chunk kecil. |
| **Queries per Worker invocation** | **50** (Free) / **1.000** (Paid) | **Keunggulan besar:** Satu panggilan `db.batch([...])` dihitung sebagai **1 query** saja (mis. 60 statement di dalam 1 batch = 1 query terhadap batas 50 di Free plan!). |
| **Maks. durasi query SQL** | **30 detik** | Batch ledger tipikal (10–100 baris) selesai dalam hitungan milidetik. |
| **Maks. ukuran DB** | **500 MB** (Free) / **10 GB** (Paid) | Sangat lega untuk ratusan ribu transaksi teks/integer ledger. |
| **Maks. baris/row size** | **2 MB** per baris/string/BLOB | Aman (tidak ada binary/gambar disimpan di D1). |
| **Dukungan `BigInt` di D1 Binding API** | **Tidak didukung** (safe integer JS hingga $2^{53} - 1$) | **Wajib perhatikan konversi `i64` di `workers-rs`!** (Lihat Bagian 2.2). |

---

## 2. `workers-rs` + Axum di `wasm32-unknown-unknown`

### 2.1 Versi Crate, Fitur Wajib, dan Kompatibilitas Axum

- **Crate `worker` (`cloudflare/workers-rs`):** Versi terdokumentasi terbaru di docs.rs adalah **`0.8.7`** ([`docs.rs/crate/worker`](https://docs.rs/crate/worker/latest)).
- **Feature flags wajib di `Cargo.toml`:**
  - `worker = { version = "0.8", features = ["http", "d1"] }`
    - Fitur `"http"` mengubah `#[event(fetch)]` agar memakai tipe standar crate `http` (`HttpRequest` = `http::Request<worker::Body>` dan `http::Response`) sehingga `axum::Router` dapat dipanggil langsung lewat `tower_service::Service::call` ([`docs.rs/worker`](https://docs.rs/worker/latest/worker/), [`workers-rs` examples/axum](https://github.com/cloudflare/workers-rs/tree/main/examples/axum)).
    - Fitur `"d1"` mengaktifkan modul `worker::d1` (`D1Database`, `D1PreparedStatement`, `D1Type`, `D1Result`) ([`docs.rs/worker/d1`](https://docs.rs/worker/latest/worker/d1/index.html)).
  - `axum = { version = "0.8", default-features = false, features = ["json", "query", "matched-path", "original-uri"] }`
    - **Wajib `default-features = false`**: fitur bawaan Axum menarik komponen networking host (`tokio` TCP/hyper server/mio) yang tidak dapat dikompilasi ke target `wasm32-unknown-unknown` ([`workers-rs` examples/axum](https://github.com/cloudflare/workers-rs/tree/main/examples/axum)).
- **Jebakan `!Send` pada handler Axum di WASM:**
  - Axum & Tower mensyaratkan `Future` handler bersifat `Send`, padahal Cloudflare Workers berjalan pada *event loop* V8 *single-threaded* dan seluruh binding JS/WASM (`Env`, `D1Database`, `D1PreparedStatement`) membungkus `JsValue` yang **`!Send`**.
  - `workers-rs` menyediakan macro **`#[worker::send]`** untuk membungkus handler async Axum yang melakukan `.await` pada binding Cloudflare (`env.d1("DB")`, `batch().await`, dll.) agar memenuhi trait bound `Send` dengan aman di lingkungan single-threaded WASM ([`workers-rs`](https://github.com/cloudflare/workers-rs)).
  - Jika tidak ingin membayar kompleksitas `#[worker::send]` atau *type erasure* Axum, alternatif bawaan `worker::Router` (dengan fitur bawaan `workers-rs`) juga tersedia; namun **Axum tetap unggul** untuk ekosistem extractor (`Json`, `Path`, `Query`, `State`), middleware Tower, serta pemisahan handler yang rapi.

### 2.2 Jebakan Kritis: Binding Rupiah `i64` di `workers-rs` + D1 (`D1Type::Integer(i32)` & Penolakan `BigInt`)

Temuan primer penting yang berdampak langsung pada tiket kalkulasi (`WF-5`) dan skema/API (`WF-8`):

1. Secara internal, SQLite di D1 mendukung 64-bit signed `INTEGER`, **tetapi D1 Workers Binding API saat ini tidak mendukung JavaScript `BigInt`**; angka dari JS/WASM melewati tipe `Number` (IEEE 754 `f64`) dengan presisi integer penuh hingga `Number.MAX_SAFE_INTEGER` = $\pm(2^{53} - 1) = \pm 9.007.199.254.740.991$ (±Rp 9 kuadriliun) ([D1 Worker API / Prepared Statements](https://developers.cloudflare.com/d1/worker-api/prepared-statements/)).
2. Di sisi Rust (`workers-rs`), enum **`D1Type::Integer`** saat ini hanya membungkus **`i32`** (`D1Type::Integer(i32)` — rentang ±2.147.483.647, sekitar ±Rp 2,14 miliar) ([`docs.rs/worker/d1/enum.D1Type`](https://docs.rs/worker/latest/worker/d1/enum.D1Type.html); lihat juga isu terbuka [`cloudflare/workers-rs#1158`](https://github.com/cloudflare/workers-rs/issues/1158)).
3. Jika kode Rust memanggil `JsValue::from(val_i64)` untuk binding parameter D1, `wasm-bindgen` mengonversi `i64` menjadi JS `BigInt` — yang **akan ditolak oleh D1 saat runtime**.
4. **Solusi bersih yang direkomendasikan:**
   - Di `settlement_core`, semua nominal uang tetap bertipe **`i64`** (Rupiah murni tanpa float).
   - Di lapisan repository D1 (`apps/worker`), buat fungsi helper tunggal `bind_rupiah(amount: i64) -> Result<D1Type<'static>>` yang:
     - Memvalidasi `amount.abs() <= MAX_D1_SAFE_INT` (`9_007_199_254_740_991_i64`),
     - Jika muat di `i32`, kembalikan `D1Type::Integer(amount as i32)`; jika melebihi `i32` (tetapi ≤ $2^{53}-1$), kembalikan `D1Type::Real(amount as f64)` — sesuai spesifikasi resmi SQLite, kolom berafinitas `INTEGER` secara otomatis menyimpan nilai floating-point tanpa pecahan sebagai storage class `INTEGER` eksak ([SQLite Datatypes — Type Affinity](https://www.sqlite.org/datatype3.html)).
   - Untuk kolom waktu (`starts_at`, `created_at`, `processed_at`), **gunakan teks ISO-8601 UTC (`TEXT`, mis. `2026-04-20T12:00:00Z`)** — dapat diurutkan secara leksikografis, kompatibel penuh dengan fungsi `datetime()` SQLite, tidak terkena limit `i32` tahun 2038, dan tidak pernah terbentur isu `Date.now()` `i64` (`#1158`).

### 2.3 Batasan Ukuran Bundle, CPU Time, Memori, dan Startup Time di Cloudflare Workers

Berdasarkan [Workers Limits](https://developers.cloudflare.com/workers/platform/limits/), [Workers Pricing](https://developers.cloudflare.com/workers/platform/pricing/), dan [Cloudflare Changelog — 64 MiB Worker Size Limit (4 Sept 2026)](https://developers.cloudflare.com/changelog/):

| Metrik | Workers Free ($0/bln) | Workers Paid ($5/bln) | Catatan untuk `workers-rs` + Axum |
| --- | --- | --- | --- |
| **Ukuran Worker bundle** | **64 MiB *uncompressed*** *(batas 3 MiB gzip lama telah dihapus)* | **64 MiB *uncompressed*** *(batas 10 MiB gzip lama telah dihapus)* | Bundle WASM `workers-rs` + `axum` biasanya 0,5–3 MiB *uncompressed* — jauh di bawah batas 64 MiB! |
| **Startup time** | **1 detik** | **1 detik** | Tetap aktifkan `[profile.release]` (`opt-level = "s"`, `lto = true`, `strip = true`, `codegen-units = 1`) agar inisialisasi modul WASM tetap < 50 ms. |
| **CPU time (HTTP `fetch`)** | **10 ms** / invokasi | Default **30 detik** (dapat dikonfigurasi hingga **5 menit** via `limits.cpu_ms`) | **Perhatian:** Waktu tunggu I/O jaringan (query D1) **tidak** dihitung ke CPU time. Namun 10 ms di Free plan cukup ketat untuk hashing kripto berat (seperti Argon2/bcrypt) atau serialisasi JSON sangat besar — penting diperhatikan juga untuk desain auth (`WF-3`/`WF-7`)! |
| **CPU time (Cron Trigger)** | **10 ms** / invokasi | **30 detik** (jadwal < 1 jam) atau **15 menit** (jadwal ≥ 1 jam) | Lihat Bagian 3 untuk implikasi batch cron sesi rutin. |
| **Memori (RAM)** | **128 MB** / isolate | **128 MB** / isolate | Sangat cukup untuk API JSON + kalkulasi `settlement_core`. |
| **Kuota request** | **100.000 / hari** (reset 00:00 UTC) | **10 juta / bln** (+$0,30 / juta) | Krusial saat menghitung biaya polling RSVP (Bagian 4). |

### 2.4 Struktur Cargo Workspace (`settlement_core` Murni Rust + `worker-build`)

Untuk memisahkan logika bisnis & mesin kalkulasi uang dari runtime Cloudflare Workers agar unit test (`cargo test`) berjalan native secara instan tanpa `wasm32` atau `workerd`:

```text
petepete/
├── Cargo.toml                 # [workspace] members = ["crates/settlement_core", "apps/api-worker"], resolver = "2"
├── crates/
│   └── settlement_core/       # Pure Rust library (TANPA dep worker/wasm-bindgen/js-sys)
│       ├── Cargo.toml         # Hanya serde (opsional) & crate murni Rust
│       └── src/               # Split engine, integer Rupiah, pembulatan sisa, BalancedLedgerTxn, state machine
├── apps/
│   ├── api-worker/            # Cloudflare Worker (crate-type = ["cdylib"])
│   │   ├── Cargo.toml         # worker (http, d1), axum (default-features = false), settlement_core
│   │   ├── wrangler.toml      # [build] command = "cargo install -q worker-build && worker-build --release"
│   │   └── src/               # Axum router, #[event(fetch)], #[event(scheduled)], D1 repo adapter
│   └── web/                   # Svelte + TS + Vite + Tailwind (Cloudflare Pages)
└── migrations/                # SQLite DDL migrasi D1 (0001_init.sql, dst.)
```

**Keuntungan struktural:**
- `cargo test -p settlement_core` (dan *property-based testing* seperti `proptest` untuk membuktikan `sum(tagihan) == total_biaya` & `sum(ledger_entries) == 0` untuk ribuan kombinasi acak) berjalan **native di host** dalam hitungan detik.
- `apps/api-worker` tetap tipis sebagai lapisan *routing*, validasi HTTP, otorisasi, dan adaptor D1 (`worker-build` dijalankan dari direktori `apps/api-worker` melalui `wrangler.toml`) ([`workers-rs` `worker-build`](https://github.com/cloudflare/workers-rs)).
- Untuk pengujian integrasi SQLite trigger ledger tanpa mem-boot Cloudflare remote, test SQLite lokal (mis. crate `rusqlite` sebagai `dev-dependency` khusus test integrasi atau `wrangler d1 execute --local`) bisa mengeksekusi file `migrations/*.sql` secara langsung.

---

## 3. Cloudflare Cron Triggers di `workers-rs` (`#[event(scheduled)]`)

### 3.1 Konfigurasi di `wrangler.toml` dan Handler Rust

Cloudflare Cron Triggers menggantikan Oban Cron secara native di Worker yang sama tanpa layanan worker/queue terpisah ([Cloudflare Cron Triggers](https://developers.cloudflare.com/workers/configuration/cron-triggers/)):

```toml
# apps/api-worker/wrangler.toml
[triggers]
# Seluruh ekspresi cron Cloudflare selalu dievaluasi dalam UTC!
# 00:05 WIB (UTC+7) = 17:05 UTC hari sebelumnya.
# Disarankan jalan beberapa kali sehari (mis. tiap 6 jam) untuk self-healing jika 1 tick gagal.
crons = ["5 17 * * *", "5 23 * * *", "5 5 * * *", "5 11 * * *"]
```

Di Rust (`workers-rs`), handler didefinisikan dengan macro `#[event(scheduled)]` ([`docs.rs/worker` — `ScheduledEvent` & `ScheduleContext`](https://docs.rs/worker/latest/worker/struct.ScheduledEvent.html)):

```rust
use worker::*;

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    // event.cron() -> ekspresi cron pemicu (String)
    // event.schedule() -> timestamp jadwal (f64 ms)
    if let Err(err) = generate_due_recurring_sessions(&env, event.schedule()).await {
        console_error!("scheduled session generation failed: {err:?}");
    }
}
```

**Pengujian lokal:** Jalankan `npx wrangler dev --test-scheduled`, lalu picu secara manual via HTTP ke `http://localhost:8787/cdn-cgi/local/scheduled?cron=5+17+*+*+*` ([Cloudflare Cron Triggers — Test locally](https://developers.cloudflare.com/workers/configuration/cron-triggers/)).

### 3.2 Batasan & Jaminan Eksekusi (*Execution Guarantees*)

Fakta penting dari dokumentasi resmi Cloudflare ([Cron Triggers](https://developers.cloudflare.com/workers/configuration/cron-triggers/), [Workers Limits](https://developers.cloudflare.com/workers/platform/limits/)):

1. **Zona waktu selalu UTC:** Tidak ada opsi timezone pada ekspresi cron; konversi ke WIB (`UTC+7`) harus dilakukan eksplisit (contoh: `00:05 WIB` = `17:05 UTC`).
2. **Batas jumlah Cron Trigger per akun:** **5** pada Workers Free plan; **1.000** pada Workers Paid plan. Menggunakan 1 ekspresi berkala (mis. `"5 */6 * * *"` = setiap 6 jam pada menit ke-05, yaitu 00:05, 06:05, 12:05, 18:05 WIB) **hanya memakai 1 slot cron** dari kuota 5 di Free plan!
3. **Tidak ada *auto-retry* otomatis:** Jika handler `scheduled()` gagal (exception/timeout/error D1 sementara), Cloudflare **tidak otomatis mencoba ulang** tick tersebut — ia menunggu jadwal berikutnya.
4. **Potensi eksekusi duplikat/overlap langka:** Meskipun normalnya terpanggil sekali per slot waktu, insiden infrastruktur atau perpindahan scheduler tetap dapat memicu eksekusi ganda pada slot yang sama (sehingga handler wajib dirancang **idempoten** seperti model *at-least-once*).
5. **CPU time pada Free plan hanya 10 ms:** Jangan memproses ribuan grup dalam satu loop berat di Free plan; gunakan query D1 terindeks yang hanya mengambil `events` yang benar-benar jatuh tempo dan proses per *chunk* kecil dalam `batch()`.

### 3.3 Pola Idempotensi & *Self-Healing* untuk Generate Sesi Rutin di D1

Menggantikan keunikan job Oban (`Oban unique`) dan ketiadaan *auto-retry* Cron Triggers secara bersih di D1:

1. **Kunci unik deterministik di skema D1:**
   Tambahkan constraint `UNIQUE(event_id, starts_at)` (atau kolom `occurrence_key TEXT UNIQUE` berisi `"{event_id}:{YYYY-MM-DDTHH:MMZ}"`) pada tabel `sessions`.
2. **Query *catch-up* berbasis jendela waktu (bukan tanggal eksak `== H-3`):**
   - Alih-alih hanya mengecek "event yang tepat H-3 hari ini", setiap tick cron (`"5 */6 * * *"`) menghitung semua jadwal sesi rutin yang jatuh tempo dalam jendela `now <= starts_at <= now + 3 hari` dan belum ada di tabel `sessions`.
   - **Dampak:** Jika tick 00:05 WIB gagal karena gangguan sesaat, tick 06:05 WIB otomatis menangkap dan membuat sesi yang terlewat (*self-healing*).
3. **Penulisan idempoten dalam satu `D1Database::batch()`:**
   - Gunakan `INSERT INTO sessions (...) VALUES (...) ON CONFLICT(event_id, starts_at) DO NOTHING` (atau `INSERT OR IGNORE`).
   - Untuk menyalin template pos biaya (`cost_items`) dan peserta dari sesi sebelumnya tanpa menduplikasi saat cron berjalan dua kali bersamaan: beri constraint `UNIQUE(session_id, template_item_id)` pada pos biaya sesi dan `UNIQUE(session_id, member_id)` pada `session_participants`, lalu gunakan `INSERT OR IGNORE` di dalam batch yang sama (atau jalankan penyalinan hanya untuk `session_id` yang benar-benar baru disisipkan lewat `INSERT ... ON CONFLICT DO NOTHING RETURNING id` — satu query klaim awal, diikuti satu `batch()` penyalinan pos biaya + peserta).

---

## 4. Update RSVP Web: Polling Ringan ke D1 vs Durable Objects + WebSockets

Di PRD awal, halaman web RSVP menyiarkan perubahan secara *real-time* ke aplikasi host via Phoenix Channels. Di stack Cloudflare, terdapat dua kandidat utama:

### 4.1 Perbandingan Biaya & Kuota (Verifikasi Dokumentasi Resmi)

| Dimensi | Opsi 1: Polling Ringan ke D1 *(Direkomendasikan untuk MVP)* | Opsi 2: Durable Objects + WebSocket Hibernation |
| --- | --- | --- |
| **Ketersediaan di Free Plan** | Ya: D1 **5 juta rows read / hari**, **100 ribu rows written / hari**, **500 MB** storage; Workers **100 ribu req / hari** ([D1 Pricing](https://developers.cloudflare.com/d1/platform/pricing/), [Workers Pricing](https://developers.cloudflare.com/workers/platform/pricing/)) | Ya (SQLite-backed DO kini tersedia di Free plan): **100 ribu DO req / hari**, **13.000 GB-s / hari** ([Durable Objects Pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/)) |
| **Biaya di Paid Plan ($5/bln)** | D1: **25 miliar rows read/bln** (+$0,001/juta), **50 juta rows written/bln** (+$1/juta), **5 GB** storage; Workers: **10 juta req/bln** (+$0,30/juta) | DO: **1 juta DO req/bln** (+$0,15/juta), **400.000 GB-s/bln** (+$12,50/juta GB-s). Dengan Hibernation API: **idle tidak ditagih durasi**, pesan WS masuk dihitung **20:1** (20 pesan = 1 req), pesan keluar & protocol ping **gratis** ([DO Pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/), [DO WebSockets](https://developers.cloudflare.com/durable-objects/best-practices/websockets/)) |
| **Latensi update** | 10–15 detik (atau instan saat tab fokus / selesai submit) | Sub-detik (< 200 ms) |
| **Kompleksitas di `workers-rs` + Svelte** | **Sangat rendah:** 1 endpoint `GET` + `setInterval` & `visibilitychange` di Svelte. Satu sumber kebenaran (D1). | **Menengah–tinggi:** Tambah kelas `#[durable_object]`, migrasi `new_sqlite_classes` di `wrangler.toml`, sinkronisasi dual-state (tulis D1 → fan-out ke DO stub), `serializeAttachment` untuk hibernasi, reconnect WebSocket di browser HP (saat pindah app WhatsApp/ganti jaringan). |

### 4.2 Simulasi Kuota Polling untuk Beban MVP

Perhatikan bahwa **bottleneck pertama di Workers Free Plan bukan hanya D1 `rows_read`, melainkan juga batas 100.000 Workers requests/hari** (yang dipakai bersama seluruh endpoint API).

- **Skenario padat MVP:** 100 sesi aktif dalam sehari, masing-masing dipantau host selama 45 menit menjelang jadwal main (check-in / memantau RSVP), dengan interval polling **15 detik** hanya saat tab terlihat (`document.visibilityState === 'visible'`):
  - **Workers requests:** `100 sesi × (2.700 dtk / 15 dtk) = 18.000 request/hari` (**18%** dari kuota Free 100 ribu/hari; **0,54%** dari kuota Paid 10 juta/bulan).
  - **D1 `rows_read` (tanpa ETag, dengan index `session_id` dan ~20 peserta/sesi):** `18.000 × 21 = 378.000 rows_read/hari` (**7,5%** dari kuota Free 5 juta/hari; **0,045%** dari kuota Paid 25 miliar/bulan).
  - **D1 `rows_read` (dengan kolom `sessions.rsvp_version` + header `If-None-Match` / `304 Not Modified`):** Query cek versi membaca **1 baris** lewat Primary Key (`SELECT rsvp_version FROM sessions WHERE id = ?1`) → hanya **`18.000 rows_read/hari`** (**0,36%** dari kuota Free) saat tidak ada perubahan!
- **Aturan disiplin agar tidak boros kuota:**
  1. **Halaman publik peserta (`/r/:token`):** Cukup *fetch* saat halaman dibuka, saat tab kembali aktif (`visibilitychange` / `focus`), dan tepat setelah peserta menekan tombol RSVP — **tidak perlu polling periodik terus-menerus**.
  2. **Halaman host (daftar RSVP / layar check-in):** Polling ringan tiap **15 detik**, otomatis berhenti saat tab di-*background* (`document.visibilityState !== 'visible'`), otomatis *refresh* saat kembali aktif, ditambah tombol *Refresh* manual.
  3. **Wajib indeks SQLite:** Pastikan `session_participants(session_id)` terindeks (`CREATE INDEX` atau komposit `PRIMARY KEY (session_id, member_id)`). Di D1, `rows_read` dihitung berdasarkan **baris yang dipindai (*scanned*)**, bukan baris yang dikembalikan — *full table scan* tanpa index akan melipatgandakan `rows_read` ([D1 Use Indexes](https://developers.cloudflare.com/d1/best-practices/use-indexes/)).

### 4.3 Keputusan & Jalur Evolusi

- **MVP (P0):** Gunakan **polling ringan ke D1** dengan `rsvp_version` / `ETag` + *Page Visibility API*. Nol komponen baru, nol risiko desinkronisasi D1↔DO, dan hemat beberapa hari kerja solo developer.
- **P1 (jika kelak diperlukan):** Karena `workers-rs` mendukung `#[durable_object]` + WebSocket Hibernation (`websocket_message`, `accept_web_socket`) dan SQLite-backed DO tersedia di Free/Paid, fitur push real-time dapat ditambahkan secara inkremental sebagai *broadcast notifier* setelah commit D1 tanpa mengubah skema database.

---

## 5. Checklist Batasan Penting untuk Tiket Hilir

Daftar temuan yang wajib diadopsi oleh tiket spesifikasi berikutnya:

- **Untuk `WF-5` (Mesin kalkulasi `settlement_core`):**
  - Simpan seluruh logika kalkulasi dan konstruktor `BalancedLedgerTxn` (memverifikasi `entries.len() >= 2` dan `sum == 0`) di crate pure Rust `crates/settlement_core` tanpa dependensi `worker`/`wasm-bindgen`.
  - Nominal uang tetap `i64` Rupiah integer, dengan batas aman domain `|amount| <= 2^53 - 1` (aman untuk D1 JS binding).
- **Untuk `WF-7` (Autentikasi & privasi):**
  - Ingat batas **CPU time 10 ms di Workers Free Plan** — hindari algoritma password hashing CPU-berat (Argon2/scrypt/bcrypt cost tinggi) di Free plan; gunakan mekanisme ringan kriptografis (mis. WebCrypto HMAC/PBKDF2 atau magic link / OAuth / token signed) atau rencanakan Workers Paid ($5/bln).
- **Untuk `WF-8` (Skema D1, kontrak API, UI SPA):**
  - Terapkan **Pola A (*Transaction Seal* + `ledger_seal_guard` deferred FK + append-only triggers)** di `migrations/0001_init.sql`.
  - Seluruh kolom tanggal/waktu memakai **ISO-8601 UTC `TEXT`** (menghindari `i64` epoch ms vs `D1Type::Integer(i32)`).
  - Buat adapter `bind_rupiah(i64)` yang tidak pernah mengirim JS `BigInt` ke D1.
  - Pecah *bulk insert* di dalam `D1Database::batch()` agar tidak ada satu statement pun melebihi **100 bound parameters**.
  - Tambahkan kolom `rsvp_version INTEGER NOT NULL DEFAULT 0` pada `sessions` (di-increment tiap RSVP masuk) untuk mendukung polling `304 Not Modified` berbiaya 1 `rows_read`.
  - Tambahkan `UNIQUE(event_id, starts_at)` pada `sessions` untuk menjamin idempotensi Cron Trigger (`"5 */6 * * *"` UTC).
  - Pastikan semua query hot-path (`ledger_entries` per `group_id`/`txn_id`, `session_participants` per `session_id`, `sessions` per `rsvp_token`/`event_id`) memakai indeks dan diverifikasi dengan `EXPLAIN QUERY PLAN`.

---

## Daftar Sumber Primer

1. Cloudflare D1 — Worker Binding API (`D1Database`, `batch`, `exec`, `prepare`): <https://developers.cloudflare.com/d1/worker-api/d1-database/>
2. Cloudflare D1 — Prepared Statements & Type Conversion (`BigInt` / `Number.MAX_SAFE_INTEGER`): <https://developers.cloudflare.com/d1/worker-api/prepared-statements/>
3. Cloudflare D1 — Foreign Keys (`PRAGMA foreign_keys`, `PRAGMA defer_foreign_keys`): <https://developers.cloudflare.com/d1/sql-api/foreign-keys/>
4. Cloudflare D1 — Platform Limits (100 params/query, 50/1.000 queries/invocation, `batch()` = 1 query, 500 MB / 10 GB): <https://developers.cloudflare.com/d1/platform/limits/>
5. Cloudflare D1 — Pricing (rows read/written Free vs Paid): <https://developers.cloudflare.com/d1/platform/pricing/>
6. Cloudflare D1 — Best Practices: Use Indexes (`rows_read` & `EXPLAIN QUERY PLAN`): <https://developers.cloudflare.com/d1/best-practices/use-indexes/>
7. SQLite Official Documentation — `CREATE TRIGGER` (`FOR EACH ROW`, `RAISE(ABORT)`): <https://www.sqlite.org/lang_createtrigger.html>
8. SQLite Official Documentation — `CREATE TABLE` (`CHECK` tidak boleh subquery, `DEFERRABLE` hanya pada FK): <https://www.sqlite.org/lang_createtable.html>
9. SQLite Official Documentation — Foreign Key Support (`DEFERRABLE INITIALLY DEFERRED`, `PRAGMA defer_foreign_keys`): <https://www.sqlite.org/foreignkeys.html>
10. SQLite Official Documentation — Datatypes In SQLite (`INTEGER` affinity untuk bilangan bulat `f64`): <https://www.sqlite.org/datatype3.html>
11. Cloudflare Workers — Platform Limits (64 MiB uncompressed size, 1s startup, 128 MB RAM, 10 ms / 30s–5m CPU): <https://developers.cloudflare.com/workers/platform/limits/>
12. Cloudflare Workers — Pricing ($0 Free 100k req/hari; $5/bln Paid 10M req/bln): <https://developers.cloudflare.com/workers/platform/pricing/>
13. Cloudflare Changelog — *Deploy larger Workers — up to 64 MiB for both free and paid plans* (4 Sept 2026): <https://developers.cloudflare.com/changelog/>
14. Cloudflare Workers — Cron Triggers (UTC, `wrangler.toml`, `--test-scheduled`, limits): <https://developers.cloudflare.com/workers/configuration/cron-triggers/>
15. Cloudflare Durable Objects — Pricing (Free vs Paid, SQLite-backed DO, WebSocket Hibernation billing): <https://developers.cloudflare.com/durable-objects/platform/pricing/>
16. Cloudflare Durable Objects — Best Practices: WebSockets & Hibernation API: <https://developers.cloudflare.com/durable-objects/best-practices/websockets/>
17. `cloudflare/workers-rs` Repository & Axum Example (`http` feature, `#[worker::send]`, `worker-build`): <https://github.com/cloudflare/workers-rs> & <https://github.com/cloudflare/workers-rs/tree/main/examples/axum>
18. `cloudflare/workers-rs` Issue #1158 (`D1Type::Integer(i32)` vs 64-bit integers): <https://github.com/cloudflare/workers-rs/issues/1158>
19. `docs.rs/worker` (`0.8.7` — `D1Database`, `D1Type`, `ScheduledEvent`, `ScheduleContext`, `DurableObject`): <https://docs.rs/worker/latest/worker/>
