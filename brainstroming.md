Saya tidak dapat membuat atau mengunduh file `.md` secara langsung ke perangkat atau Google Drive Anda dari antarmuka ini.

Sebagai alternatif, Anda dapat menyalin seluruh isi **PRD** dalam format **Markdown mentah** di bawah ini (gunakan tombol **Salin / Copy** pada blok kode) lalu simpan sebagai file bernama `PRD.md` di editor teks Anda.

```` markdown
# Product Requirements Document (PRD): Aplikasi Manajemen Patungan & Kas Acara

## 1. Ringkasan Produk & Tujuan

**Nama Produk (Working Title):** PatunganKu / SplitVila  
**Tujuan:** Menyediakan aplikasi web yang cepat, transparan, dan mudah digunakan untuk mengelola anggaran acara/liburan bersama—mulai dari pencatatan pengeluaran (talangan), pembagian biaya fleksibel (sama rata, per porsi/keluarga, maupun nominal kustom), hingga pelacakan cicilan bertahap dan arus penyelesaian kas (*settlement*).

### Masalah yang Diselesaikan
- Pencatatan manual di chat atau spreadsheet sering membingungkan saat ada peserta yang menalangi biaya, peserta yang membawa keluarga (bobot porsi berbeda), serta peserta yang membayar secara dicicil.
- Memudahkan panitia/bendahara membagikan ringkasan tagihan secara *real-time* melalui tautan web tanpa risiko rumus rusak.

---

## 2. Arsitektur Teknis & Tech Stack

| Layer | Teknologi | Peran & Implementasi |
| :--- | :--- | :--- |
| **Frontend** | **Svelte + TypeScript + Vite + Tailwind CSS** | SPA responsif (*mobile-first*) untuk dasbor interaktif, formulir cepat, dan grafik anggaran. |
| **Backend API** | **Rust (`workers-rs` / Axum)** | REST/JSON API yang berjalan di *edge*, menangani validasi, autentikasi ringan, serta mesin kalkulasi patungan (*settlement engine*). |
| **Hosting Frontend** | **Cloudflare Pages** | Hosting aset statis hasil build Vite dengan CDN global dan *preview deployments*. |
| **Compute Backend** | **Cloudflare Workers** | Menjalankan binary Rust (dikompilasi ke WebAssembly/`wasm32-unknown-unknown`) dengan *cold start* mendekati nol. |
| **Database** | **Cloudflare D1 (SQLite)** | Penyimpanan relasional untuk data acara, peserta, pengeluaran, dan riwayat cicilan. |
| **Object Storage** | **Cloudflare R2** *(Opsional/V2)* | Menyimpan foto bukti struk/nota pengeluaran dan bukti transfer cicilan. |

---

## 3. Pengguna & Hak Akses

1. **Admin / Bendahara Acara:** Dapat membuat acara, mengatur target budget, menambah/mengedit/menghapus peserta, mencatat pengeluaran, dan memverifikasi cicilan masuk.
2. **Peserta (View-Only / Shared Link):** Dapat melihat dasbor progres budget, rincian pengeluaran, sisa tagihan pribadi, dan riwayat cicilan melalui tautan khusus acara (*shareable URL* dengan token baca).

---

## 4. Kebutuhan Fungsional (Functional Requirements)

### A. Manajemen Acara & Ringkasan Anggaran
- Membuat dan mengedit profil acara (Nama Acara, Tanggal Mulai–Selesai, Target Budget).
- Menampilkan **Kartu Metrik Utama**:
  - Target Budget
  - Total Pengeluaran
  - Sisa Budget (`Target Budget - Total Pengeluaran`)
  - Jumlah Peserta Aktif & Total Porsi Aktif
  - Patungan per 1 Porsi
  - Total Pemasukan Cicilan
- Menampilkan **Bilah Progres Anggaran** (indikator warna hijau/kuning/merah sesuai persentase serapan budget) dan **Rekapitulasi per Kategori** (`Sewa Vila`, `Transportasi`, `Logistik & Makan`, `Perlengkapan`, `Lainnya`) beserta jumlah item dan persentasenya.

### B. Manajemen Peserta & Pembagian Fleksibel
- CRUD data peserta: Nama Peserta, Kontak/No. WA, Status Keikutsertaan (`Ikut Patungan` toggle), `Porsi / Bobot` (desimal/angka, misal `1` untuk individu, `2` untuk keluarga), dan `Biaya Kustom (Rp)` (opsional).
- Menampilkan nilai terhitung otomatis per peserta:
  - **Total Talangan**
  - **Bagian Patungan**
  - **Total Bayar / Cicilan**
  - **Selisih (Bayar / Terima)**
  - **Status Pelunasan** (`Lunas`, `Cicilan`, `Menunggu`, `Perlu Diganti`)

### C. Pencatatan Pengeluaran (Talangan)
- CRUD item pengeluaran: Tanggal, Kategori, Nama Item, Jumlah (*Qty*), Harga Satuan, Total Biaya (otomatis `Qty * Harga Satuan`), Penanggung Talangan (*Ditalangi Oleh*), Status Pembayaran (`Lunas`, `DP / Sebagian`, `Belum Bayar`), dan Catatan.
- Aksi cepat **"Catat Pengeluaran"** dari header dasbor.
- Filter dan pencarian daftar pengeluaran berdasarkan kategori atau nama penanggung talangan.

### D. Pencatatan Pemasukan / Cicilan Bertahap
- CRUD transaksi cicilan: Tanggal, Nama Peserta, Jumlah Bayar (Rp), Metode Pembayaran (`Transfer Bank`, `Tunai`, `E-Wallet / QRIS`, `Lainnya`), dan Catatan (misal: *"Cicilan tahap 1"*).
- Aksi cepat **"Catat Cicilan"** dari header dasbor atau langsung dari kartu tagihan peserta (otomatis mengisi nama peserta dan sisa tagihan).

### E. Dasbor Arus Penyelesaian (*Settlement View*)
- **Kolom Kiri — Perlu Diganti:** Daftar peserta yang memiliki `Selisih > 0` (uang talangan mereka lebih besar dari kewajiban patungan + setoran).
- **Kolom Kanan — Tagihan Patungan:** Daftar peserta yang memiliki `Selisih < 0` atau status cicilan berjalan, lengkap dengan *progress bar* pembayaran terhadap total bagian patungannya dan tombol salin pengingat tagihan (untuk dikirim via WhatsApp).

---

## 5. Logika Bisnis & Mesin Kalkulasi (Rust Core Logic)

Seluruh perhitungan sebaiknya dienkapsulasi dalam modul murni di Rust (misalnya crate `settlement_core`) agar dapat diuji dengan *unit test* yang ketat dan konsisten antara API dan tampilan:

1. **Total Biaya Item Pengeluaran:**
   $$\text{Total Biaya} = \text{Jumlah} \times \text{Harga Satuan}$$
   *(Catatan: Semua nilai mata uang IDR disimpan dalam tipe integer `i64` untuk menghindari galat floating-point).*

2. **Perhitungan Bagian Patungan per Peserta:**
   - Jika `ikut_patungan == false`: `Bagian Patungan = 0`.
   - Jika `biaya_kustom` diisi (`Some(nominal)`): `Bagian Patungan = nominal`.
   - Untuk peserta aktif tanpa `biaya_kustom`:
     $$\text{Sisa Beban} = \text{Total Pengeluaran} - \sum(\text{Biaya Kustom Peserta Aktif})$$
     $$\text{Patungan per Porsi} = \frac{\text{Sisa Beban}}{\sum(\text{Porsi Peserta Aktif Non-Kustom})}$$
     $$\text{Bagian Patungan}_i = \text{round}(\text{Patungan per Porsi} \times \text{Porsi}_i)$$

3. **Perhitungan Selisih & Status Pelunasan:**
   $$\text{Selisih}_i = \text{Total Talangan}_i + \text{Total Cicilan}_i - \text{Bagian Patungan}_i$$
   - Jika `Selisih > 0`: Status = **`Perlu Diganti`** (kas berhutang ke peserta sebesar `Selisih`).
   - Jika `Selisih == 0` dan `ikut_patungan == true`: Status = **`Lunas`**.
   - Jika `Selisih < 0` dan `Total Cicilan > 0`: Status = **`Cicilan`**.
   - Jika `Selisih < 0` dan `Total Cicilan == 0`: Status = **`Menunggu`**.

---

## 6. Skema Basis Data (Cloudflare D1 / SQLite)

```sql
CREATE TABLE events (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL,
    target_budget INTEGER NOT NULL DEFAULT 0,
    share_token TEXT NOT NULL UNIQUE,
    admin_pin_hash TEXT,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE participants (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    contact_wa TEXT,
    is_active INTEGER NOT NULL DEFAULT 1, -- 1 = true, 0 = false
    weight REAL NOT NULL DEFAULT 1.0,     -- Porsi / Bobot
    custom_amount INTEGER                 -- Nullable: Biaya Kustom (Rp)
);

CREATE TABLE expenses (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    expense_date TEXT NOT NULL,
    category TEXT NOT NULL,               -- Sewa Vila, Transportasi, dll.
    item_name TEXT NOT NULL,
    quantity REAL NOT NULL DEFAULT 1.0,
    unit_price INTEGER NOT NULL,
    total_amount INTEGER NOT NULL,        -- quantity * unit_price
    paid_by_participant_id TEXT REFERENCES participants(id) ON DELETE SET NULL,
    payment_status TEXT NOT NULL,         -- Lunas, DP / Sebagian, Belum Bayar
    notes TEXT,
    receipt_r2_key TEXT
);

CREATE TABLE payments (
    id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    participant_id TEXT NOT NULL REFERENCES participants(id) ON DELETE CASCADE,
    payment_date TEXT NOT NULL,
    amount INTEGER NOT NULL,
    method TEXT NOT NULL,                 -- Transfer Bank, Tunai, E-Wallet / QRIS, Lainnya
    notes TEXT
);
```

---

## 7. Spesifikasi API (Rust on Cloudflare Workers)

Semua endpoint mengembalikan JSON standar dengan format `{ "data": ..., "error": ... }`.

- `GET /api/events/:id` — Mengambil detail acara + hasil kalkulasi penuh (ringkasan, daftar peserta terhitung, pengeluaran, pemasukan, dan rekap kategori) dalam satu kali muat agar responsif.
- `POST /api/events` — Membuat acara baru dan mengembalikan `id` + `share_token`.
- `PATCH /api/events/:id` — Memperbarui nama acara, tanggal, atau target budget.
- `POST /api/events/:id/participants` | `PATCH /api/participants/:pid` | `DELETE /api/participants/:pid` — Mengelola peserta, bobot porsi, dan biaya kustom.
- `POST /api/events/:id/expenses` | `PATCH /api/expenses/:eid` | `DELETE /api/expenses/:eid` — Mengelola pengeluaran dan talangan.
- `POST /api/events/:id/payments` | `DELETE /api/payments/:pay_id` — Mencatat atau membatalkan setoran cicilan peserta.

---

## 8. Desain Antarmuka & Komponen UI (Svelte + Tailwind CSS)

1. **Header Sticky:** Judul acara, rentang tanggal, badge *"Patungan per Porsi"* (atau *"Biaya Kustom"* jika semua memakai nominal kustom), serta dua tombol utama: **+ Catat Cicilan** dan **+ Catat Pengeluaran**.
2. **Bagian Ringkasan Budget:** Kartu progres anggaran dengan *segmented bar* berdasarkan kategori pengeluaran dan legenda warna.
3. **Tab Navigasi Konten:**
   - **Dasbor:** Grid 2 kolom (*Perlu Diganti* vs *Tagihan Patungan*) + ringkasan transaksi terbaru.
   - **Pengeluaran:** Tabel/kartu responsif dengan filter kategori dan tombol edit/hapus.
   - **Peserta:** Tabel manajemen bobot porsi, toggle keikutsertaan, input biaya kustom inline, serta tombol *"Salin Tagihan WA"* (menghasilkan teks ringkas siap tempel ke WhatsApp).
   - **Pemasukan:** Riwayat log seluruh setoran cicilan yang masuk.
4. **Modal Formulir Cepat:** Drawer/modal ringan untuk input pengeluaran dan cicilan dengan pemformatan angka Rupiah otomatis (`Rp 500.000`).

---

## 9. Kebutuhan Non-Fungsional & Roadmap

### Kebutuhan Non-Fungsional
- **Performa:** Waktu muat awal < 1 detik berkat Cloudflare Pages + Workers.
- **Format Lokal:** Pemformatan mata uang `Rp` dengan pemisah ribuan titik (`.`) dan tanggal lokal Indonesia (`12 Des 2026`).
- **Keamanan:** Akses edit dilindungi PIN/Passcode acara (atau Magic Link) agar tautan yang dibagikan ke grup tidak sembarangan diubah oleh peserta.

### Roadmap Implementasi
- **Fase 1 (MVP):** Setup proyek monorepo (`apps/web` Svelte+TS+Vite+Tailwind, `apps/api` Rust+workers-rs+D1), skema D1, mesin kalkulasi Rust, dan 4 tampilan utama (Dasbor, Pengeluaran, Peserta, Pemasukan).
- **Fase 2 (Kolaborasi & Bukti):** Fitur *Share Link* read-only, tombol *"Kirim/Salin Tagihan ke WhatsApp"*, dan integrasi **Cloudflare R2** untuk unggah foto nota/struk belanja.
- **Fase 3 (Ekspor & Utilitas):** Ekspor laporan ke CSV/Excel/PDF dan konversi otomatis saran transfer (*who pays whom* untuk meminimalkan jumlah transaksi transfer antar peserta).

````

