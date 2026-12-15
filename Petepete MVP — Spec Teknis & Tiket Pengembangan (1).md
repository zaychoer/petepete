# Petepete MVP — Spec Teknis & Tiket Pengembangan

Oct 1, 2026 · @Zayyana Choir

## Ringkasan & konvensi

MVP Petepete dipecah menjadi 11 epic dan 42 tiket, total 120 story point (≈ 60 hari kerja solo), untuk 10 minggu pengembangan setelah 2 minggu validasi desain. Kapasitasnya ketat, jadi tiket REL-04 dan NTF-03 menjadi kandidat pertama untuk digeser bila terlambat. Semua tiket diturunkan dari fitur P0 di PRD Petepete; fitur P1/P2 hanya dicatat sebagai backlog.

**Keputusan yang sudah dikunci di PRD**

- Aplikasi host: Flutter, rilis Android dulu, iOS setelah validasi.
- Halaman bayar peserta: Next.js di Vercel, tanpa login.
- Backend: Elixir/Phoenix (JSON API) + Ecto + PostgreSQL, Oban untuk job terjadwal, ledger diposting dalam satu Ecto.Multi; hosting Fly.io region Singapura. Keputusan ini menggantikan Supabase di PRD.
- Pembayaran: gateway dengan sub-account (Xendit atau Midtrans, belum dipilih). Petepete tidak menampung dana.
- Tamu cukup nama; nomor WA opsional.

**Konvensi tiket**

| Field | Aturan |
| --- | --- |
| ID | `PP-<epic>-<nomor>`, misal PP-PAY-03 |
| Prioritas | P0 = wajib MVP, P1 = setelah gerbang 30 grup aktif, P2 = nanti |
| Estimasi | Story point Fibonacci (1, 2, 3, 5, 8); 1 SP ≈ setengah hari kerja solo |
| Lapisan | APP (Flutter), WEB (Next.js), API (Phoenix context + controller), JOB (Oban), DB (Postgres/Ecto), OPS |
| Dependensi | ID tiket yang harus selesai lebih dulu |

**Definition of Done (berlaku semua tiket)**

- [ ] Acceptance criteria terpenuhi dan diuji manual di HP Android kelas menengah bawah.
- [ ] Fungsi uang (hitung, ledger, webhook) punya unit test; semua angka dalam rupiah integer, tanpa float.
- [ ] Otorisasi per grup diuji: anggota grup lain tidak bisa membaca data.
- [ ] Teks UI berbahasa Indonesia santai, status selalu disertai teks (bukan warna saja).
- [ ] Error dikirim ke Sentry; tidak ada nomor HP di log.

## Diagram flow

Host hanya melakukan 3 aksi per sesi; status lunas tidak pernah diubah oleh host atau peserta, hanya oleh webhook gateway, tandai cash, atau kredit saldo.

&#91;embedded content: alur tagih & bayar satu sesi · host, Petepete, peserta, gateway\]

Tiap kotak memuat ID tiket, fungsi context, atau endpoint yang mengerjakannya. Tandai cash (PAY-05) memotong alur setelah tagihan terbit: host langsung memanggil `Billing.mark_paid_cash/2`, tanpa gateway.

&#91;embedded content: state machine sesi & tagihan\]

Transisi di luar diagram ditolak oleh context Sessions dan Billing. Webhook dengan nominal berbeda tidak mengubah status, hanya diberi flag `needs_review` untuk dicek host; pembatalan cash dalam 24 jam mengembalikan tagihan ke Belum bayar lewat reverse txn.

## Model data & aturan hitung

Semua uang disimpan sebagai rupiah integer (`bigint`) dan setiap perubahan saldo lewat satu transaksi ledger double-entry yang jumlahnya nol. Tabel di bawah adalah skema minimum untuk P0.

| Tabel | Kolom utama | Catatan |
| --- | --- | --- |
| `groups` | id, name, template, rounding\_unit (500/1000), fee\_bearer (host/peserta/bagi), payout\_account\_id, plan | Satu grup = satu buku kas |
| `group_members` | id, group\_id, user\_id (nullable), display\_name, phone (nullable), role (host/member/guest), default\_weight | Tamu tidak punya user\_id |
| `events` | id, group\_id, name, type (recurring/one\_off), rrule, cost\_template (jsonb), split\_rule, active | rrule mis. `FREQ=WEEKLY;BYDAY=TH` |
| `sessions` | id, event\_id, group\_id, starts\_at, status, rsvp\_token, issued\_txn\_id | Status lihat state machine |
| `cost_items` | id, session\_id, category, label, amount, paid\_by\_member\_id, scope (all/subset) | Penalang = paid\_by |
| `cost_item_members` | cost\_item\_id, member\_id | Hanya untuk scope = subset |
| `session_participants` | session\_id, member\_id, rsvp (yes/no/maybe), attended, weight | Yang dihitung hanya attended = true |
| `bills` | id, session\_id, member\_id, share, credit\_applied, amount\_due, status, pay\_token, gateway\_ref, expires\_at, idempotency\_key | Satu per peserta per sesi |
| `ledger_txns` | id, group\_id, kind, ref\_type, ref\_id, created\_by, reverses\_txn\_id, reason | Append-only |
| `ledger_entries` | id, txn\_id, group\_id, account, amount | amount bertanda; jumlah per txn = 0 (constraint trigger) |
| `payment_events` | id, provider, provider\_event\_id (unique), payload, processed\_at | Penangkal webhook ganda |

**Akun ledger per grup.** `member:<id>` untuk tiap anggota/tamu dan `kas` untuk kas grup. Saldo anggota = jumlah entri; negatif berarti masih utang ke grup, positif berarti punya kredit.

| Kejadian | Entri (debit = −, kredit = +) |
| --- | --- |
| Tagihan sesi diterbitkan | −bagian ke tiap `member:peserta`; +biaya pos ke `member:penalang`; +selisih pembulatan ke `kas` |
| Peserta bayar via gateway | +nominal ke `member:peserta`; −nominal ke `member:pemilik rekening pencairan` (host menerima uang) |
| Tandai lunas cash | +nominal ke `member:peserta`; −nominal ke `member:penerima cash` |
| Koreksi | Txn baru dengan entri kebalikan, `reverses_txn_id` terisi, alasan wajib |

**Aturan hitung (`Billing.preview/1`)**

1. Ambil peserta dengan attended = true dan bobotnya.
2. Untuk tiap pos biaya k, bagi nominal ke peserta yang menanggungnya (semua hadir, atau subset) sesuai bobot.
3. Bagian mentah tiap orang = jumlah semua pos; dibulatkan **ke atas** ke `rounding_unit`. Selisih total masuk `kas`.
4. `amount_due` = max(0, bagian − kredit yang tersedia); kredit yang dipakai dicatat di `credit_applied`.
5. Validasi: tiap pos minimal punya 1 penanggung, bobot > 0, total biaya > 0. Gagal validasi = tagihan tidak bisa dikirim.

Contoh uji wajib: 10 hadir, lapangan Rp350.000 + wasit Rp100.000 + minum Rp60.000 untuk 6 orang, pembulatan Rp1.000. Bagian non-minum Rp45.000; peminum Rp55.000; total ditagih Rp510.000, selisih Rp0.

## Spesifikasi API & webhook

Aplikasi host dan halaman bayar memanggil JSON API Phoenix. Logika ada di context Elixir (`Groups`, `Sessions`, `Billing`, `Ledger`, `Payments`); setiap request dicek keanggotaan grupnya sebelum query, menggantikan peran RLS.

| Nama | Endpoint / fungsi | Input | Output | Pemanggil |
| --- | --- | --- | --- | --- |
| Login OTP | POST /auth/otp, POST /auth/verify | phone; phone + code | access + refresh token | APP |
| Buat grup | POST /groups | name, template | group\_id, invite\_url | APP |
| Gabung grup | POST /invites/:token/join | display\_name | member\_id | APP / WEB |
| Tambah tamu | POST /groups/:id/guests | name, phone? | member\_id | APP |
| Buat event | POST /groups/:id/events | type, rrule?, cost\_template, split\_rule | event\_id | APP |
| Generate sesi | Oban Cron harian 00:05 WIB (`SessionScheduler`) | — | sesi baru (status draft) | JOB |
| Pos biaya | PUT /sessions/:id/costs/:cid | category, amount, paid\_by, scope, members? | cost\_item | APP |
| Kehadiran | PUT /sessions/:id/attendance | member\_id, attended, weight? | ok | APP |
| RSVP | POST /r/:rsvp\_token | member\_id / nama tamu, jawaban | ok + broadcast Phoenix Channel | WEB |
| Pratinjau | GET /sessions/:id/preview → `Billing.preview/1` | — | bagian per orang, selisih ke kas | APP |
| Kirim tagihan | POST /sessions/:id/issue → `Billing.issue/2` | header Idempotency-Key | bills\[\], txn\_id | APP |
| Halaman bayar | GET /pay/:token | — | nama grup, tanggal sesi, rincian bagian, status | WEB |
| Buat pembayaran | POST /pay/:token/payment | metode (qris/va/ewallet) | qr\_string / va\_number / redirect\_url, expires\_at | WEB |
| Webhook | POST /webhooks/:provider | payload gateway | 200 / 4xx | Gateway |
| Tandai cash | POST /bills/:id/cash → `Billing.mark_paid_cash/2` | — | txn\_id | APP |
| Koreksi | POST /txns/:id/reverse → `Ledger.reverse/2` | reason | txn\_id baru | APP (admin) |
| Saldo | GET /groups/:id/balances → `Ledger.balances/1` | — | saldo kas + saldo per anggota | APP |

**Alur webhook (harus idempoten)**

1. Verifikasi keaslian: token callback (Xendit) atau signature key (Midtrans) di plug khusus webhook. Gagal → 401, catat ke Sentry.
2. Insert ke `payment_events` dengan `provider_event_id` unik. Konflik → kembalikan 200 tanpa proses ulang.
3. Cari tagihan dari `gateway_ref` / external\_id. Cocokkan nominal; beda nominal → tandai `needs_review`, jangan posting.
4. Dalam satu `Ecto.Multi`: posting ledger pembayaran, ubah status tagihan ke `paid`, isi `processed_at`.
5. Enqueue job Oban untuk push ke host (kegagalan push tidak membatalkan posting).

**Aturan `Billing.issue/2`.** Hanya untuk sesi berstatus draft dan lolos validasi; satu `Idempotency-Key` hanya menghasilkan satu txn. Tagihan dengan `amount_due` = 0 langsung berstatus `paid` (tertutup kredit).

## Epic & tiket

Epic dengan story point terbesar adalah Pembayaran (22 SP) dan Kalkulasi (15 SP); keduanya jalur kritis karena semua metrik MVP bergantung pada tagihan yang benar dan lunas otomatis.

### FND — Fondasi (4 tiket, 13 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-FND-01 | Setup proyek: monorepo (app/, web/, api/), Phoenix + Postgres staging & prod di Fly.io region Singapura, skeleton Flutter & Next.js, CI | Jalan lokal dengan satu perintah; push ke main menjalankan test + migrasi ke staging; tidak ada secret di repo | 3 | — | Belum mulai |
| PP-FND-02 | Skema DB inti sesuai bagian Model data + trigger jumlah ledger = 0 | Migrasi bersih dari nol; txn tidak seimbang ditolak; `ledger_entries` tidak bisa di-UPDATE/DELETE | 5 | FND-01 | Belum mulai |
| PP-FND-03 | Otorisasi per grup (scope query + policy module) | Anggota hanya bisa membaca data grupnya; hanya host yang menulis sesi, biaya, tagihan; test otomatis dengan 2 grup | 3 | FND-02 | Belum mulai |
| PP-FND-04 | Sentry di APP/WEB/API + backup harian | Error uji muncul dengan tag lapisan; nomor HP dimasking; restore backup diuji sekali | 2 | FND-01 | Belum mulai |

### AUTH — Login (3 tiket, 9 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-AUTH-01 | OTP WhatsApp ke penyedia WA lokal + token sesi (access & refresh token) | OTP tiba < 10 detik; 6 digit berlaku 5 menit; maks 5 permintaan per nomor per jam | 5 | FND-01 | Belum mulai |
| PP-AUTH-02 | Layar login & isi nama | Nomor dinormalisasi ke 62…; login pertama minta nama tampilan; sesi bertahan setelah app ditutup | 2 | AUTH-01 | Belum mulai |
| PP-AUTH-03 | Hapus akun (UU PDP) | Nama & nomor dianonimkan, entri ledger tetap dengan label "Mantan anggota"; ditolak jika masih host grup aktif | 2 | FND-02 | Belum mulai |

### GRP — Grup & anggota (4 tiket, 10 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-GRP-01 | Onboarding: nomor HP → nama grup → pilih template (Futsal, Badminton, Padel, Mini Soccer, Acara Umum) | Host baru sampai beranda grup dalam ≤ 3 layar; template mengisi pos biaya default | 3 | AUTH-02 | Belum mulai |
| PP-GRP-02 | Undang via link WA & gabung | Tombol Undang membuka WA dengan teks + link; link membuka web gabung tanpa install, atau app jika terpasang; host bisa reset token | 3 | GRP-01 | Belum mulai |
| PP-GRP-03 | Tambah tamu | Cukup nama, nomor WA opsional; tamu bisa dipilih lagi di sesi berikutnya | 1 | GRP-01 | Belum mulai |
| PP-GRP-04 | Pengaturan grup | Atur pembulatan (Rp500/Rp1.000), aturan bagi default, penanggung biaya gateway, rekening pencairan; berlaku hanya untuk sesi yang belum ditagih | 3 | GRP-01, PAY-01 | Belum mulai |

### EVT — Event & sesi (4 tiket, 11 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-EVT-01 | Buat event rutin & sekali jalan | Rutin: hari + jam (rrule) + template biaya; sekali jalan: satu tanggal; form muat di 1 layar | 3 | GRP-01 | Belum mulai |
| PP-EVT-02 | Generate sesi rutin (Oban Cron) | Sesi draft dibuat H-3; salin pos biaya dari template dan peserta dari sesi sebelumnya; job jalan dua kali tidak membuat duplikat (Oban unique) | 3 | EVT-01 | Belum mulai |
| PP-EVT-03 | Beranda grup | Kartu sesi berikutnya, saldo kas, daftar belum bayar; dimuat < 2 detik di 4G | 3 | EVT-02, LDG-01 | Belum mulai |
| PP-EVT-04 | State machine sesi | Transisi hanya sesuai diagram; biaya sesi yang sudah ditagih hanya bisa diubah lewat "Batalkan tagihan" (reverse txn) | 2 | FND-02 | Belum mulai |

### COST — Pos biaya (3 tiket, 7 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-COST-01 | Input pos biaya | ≤ 3 tap: chip kategori → nominal → simpan; total dan bagian per orang di header ter-update langsung | 3 | EVT-04 | Belum mulai |
| PP-COST-02 | Penalang per pos | Default host; bisa diganti ke anggota mana pun; tampil di rincian tagihan | 2 | COST-01 | Belum mulai |
| PP-COST-03 | Pos untuk sebagian peserta | Toggle "Hanya untuk…" lalu centang peserta; pos tanpa penanggung memblokir kirim tagihan | 2 | COST-01, ATT-02 | Belum mulai |

### ATT — Absensi (3 tiket, 6 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-ATT-01 | RSVP lewat link web | Peserta pilih nama atau ketik nama tamu, jawab Ikut/Tidak; hasil muncul real-time di app host lewat Phoenix Channels | 3 | GRP-02, EVT-02 | Belum mulai |
| PP-ATT-02 | Check-in hadir oleh host | Toggle hadir, terisi otomatis dari RSVP "Ikut"; tombol tambah tamu di layar yang sama | 2 | EVT-04 | Belum mulai |
| PP-ATT-03 | Bobot per peserta | Default dari data anggota (mis. tamu 1,2×, anak 0,5×); bisa diubah per sesi; bobot 0 ditolak | 1 | ATT-02 | Belum mulai |

### CALC — Kalkulasi & tagih (4 tiket, 15 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-CALC-01 | Fungsi `Billing.preview/1` | Mengikuti aturan hitung; ≥ 15 unit test termasuk contoh uji wajib, pos subset, bobot, kredit; hasil deterministik | 5 | FND-02 | Belum mulai |
| PP-CALC-02 | Pembulatan & selisih ke kas | Bulat ke atas per orang; selisih masuk akun kas dan tampil "Masuk kas: RpX" | 2 | CALC-01 | Belum mulai |
| PP-CALC-03 | Layar pratinjau tagihan | Rincian per orang per pos, total ditagih vs total biaya, kredit terpakai; tombol Kirim tagihan | 3 | CALC-02, COST-01, ATT-02 | Belum mulai |
| PP-CALC-04 | Fungsi `Billing.issue/2` | Atomik: ledger + tagihan + pay\_token; idempoten; tagihan Rp0 langsung lunas; sesi pindah ke Ditagih | 5 | CALC-01, EVT-04 | Belum mulai |

### PAY — Pembayaran (6 tiket, 22 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-PAY-01 | Pilih gateway, integrasi sandbox & sub-account host | Keputusan Xendit vs Midtrans tercatat; host mendaftarkan rekening pencairan; sub-account terbentuk di sandbox | 5 | FND-01 | Belum mulai |
| PP-PAY-02 | Endpoint `POST /pay/:token/payment` | QRIS/VA/e-wallet sesuai pilihan; external\_id = bill id; permintaan ulang dengan metode sama mengembalikan pembayaran yang masih aktif | 3 | PAY-01, CALC-04 | Belum mulai |
| PP-PAY-03 | Endpoint `POST /webhooks/:provider` | Mengikuti alur webhook; tes: webhook ganda tidak posting dua kali, signature salah ditolak, nominal beda masuk needs\_review | 5 | PAY-02 | Belum mulai |
| PP-PAY-04 | Halaman bayar web (Next.js) | Dimuat < 2 detik di 4G; nama grup, tanggal, rincian, total; QRIS default; berubah ke Lunas otomatis (polling 5 detik); tanpa nomor HP siapa pun | 5 | PAY-02 | Belum mulai |
| PP-PAY-05 | Tandai lunas cash & batalkan | Host tandai cash dari Status sesi; bisa dibatalkan dalam 24 jam lewat reverse txn | 2 | CALC-04 | Belum mulai |
| PP-PAY-06 | Kedaluwarsa link bayar | pay\_token aktif sampai lunas atau maks 30 hari (asumsi); QRIS kedaluwarsa dibuat ulang otomatis saat halaman dibuka | 2 | PAY-02 | Belum mulai |

### NTF — Notifikasi (3 tiket, 7 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-NTF-01 | Bagikan ke WA | Tagihan, pengingat, ringkasan membuka wa.me dengan teks + link siap kirim; peserta bernomor bisa dikirimi personal | 2 | CALC-04 | Belum mulai |
| PP-NTF-02 | Push notification (FCM) | Host dapat push saat ada yang bayar dan saat sesi baru dibuat; peserta yang install dapat push tagihan | 3 | PAY-03 | Belum mulai |
| PP-NTF-03 | Pengingat terjadwal | H+1 pukul 19.00 WIB: push ke peserta ber-app + kartu "Ingatkan X orang" di app host; bisa dimatikan per grup | 2 | NTF-02 | Belum mulai |

### LDG — Kas & laporan (4 tiket, 11 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-LDG-01 | Fungsi `Ledger.balances/1` | Dihitung dari jumlah entri, bukan kolom cache; cocok dengan hitungan manual di test | 3 | FND-02 | Belum mulai |
| PP-LDG-02 | Layar Kas & riwayat | Ledger kronologis berbahasa santai ("Andi bayar Rp45.000"); filter per anggota; terlihat semua anggota | 3 | LDG-01 | Belum mulai |
| PP-LDG-03 | Ringkasan sesi & bulanan sebagai gambar | Kartu ringkasan (total biaya, lunas x dari y, saldo kas) dirender ke PNG dan dibagikan ke WA | 3 | LDG-02, NTF-01 | Belum mulai |
| PP-LDG-04 | Koreksi & audit log | Admin membalik txn dengan alasan wajib; riwayat menampilkan entri asli + pembalik; semua aksi admin tercatat | 2 | LDG-01 | Belum mulai |

### REL — Rilis (4 tiket, 9 SP)

| ID | Tiket | Acceptance criteria | SP | Dep | Status |
| --- | --- | --- | --- | --- | --- |
| PP-REL-01 | Kebijakan privasi & S&K | Halaman publik; menyebut data yang disimpan, hak hapus akun, saldo bukan dana tersimpan | 1 | — | Belum mulai |
| PP-REL-02 | Pelacakan metrik MVP | Event: durasi buat sesi, tagihan dikirim, jam sampai lunas, bayar tanpa install; dashboard sederhana | 2 | CALC-04, PAY-03 | Belum mulai |
| PP-REL-03 | Beta tertutup & rilis Play Store | 5–10 grup di internal testing; listing Play Store siap; crash-free ≥ 99% selama beta | 3 | Semua P0 | Belum mulai |
| PP-REL-04 | Batas paket Gratis & aktivasi Host Pro | Gratis: 1 grup, 1 event rutin, 20 peserta/sesi, riwayat 3 bulan; flag `plan` di grup; aktivasi Pro manual dulu bila billing belum siap | 3 | GRP-01 | Belum mulai |

**Backlog P1 (belum ditiket):** multi-admin/co-host, deposit/top-up, scan struk (OCR), pencairan otomatis ke rekening host, ekspor Excel/PDF. Dibuka setelah gerbang 30 grup aktif dengan retensi sesi ke-4 ≥ 60%.

## Rencana sprint 12 minggu

Enam sprint dua mingguan, rata-rata 24 SP per sprint pengembangan; sprint 5 sengaja lebih ringan (17 SP) sebagai cadangan perbaikan dari beta.

&#91;embedded content: rencana sprint · 6 sprint × 2 minggu, 120 SP\]

Urutan mengikuti kolom Dep di tabel tiket: fondasi dan gateway lebih dulu, lalu hitung, lalu bayar. Jika gerbang minggu 8 meleset, beta mundur, bukan cakupan bayar yang dipangkas.

## Pertanyaan terbuka & asumsi

Satu keputusan memblokir jalur kritis: pilihan gateway harus dikunci sebelum minggu ke-3, karena PAY-01 menjadi dependensi tiket pembayaran dan pengaturan grup.

- [ ] Xendit atau Midtrans? Bandingkan dukungan sub-account, biaya QRIS, dan syarat KYC host perorangan (memblokir PAY-01).
- [ ] Penyedia WhatsApp OTP mana yang dipakai, dan apakah perlu fallback SMS? (memblokir AUTH-01)
- [ ] Masa berlaku link bayar: asumsi maks 30 hari — perlu dikonfirmasi ke aturan gateway (PAY-06).
- [ ] Sesi rutin dibuat H-3: cukup, atau host perlu mengatur sendiri? (EVT-02)
- [ ] Apakah billing langganan Host Pro dibangun di MVP, atau aktivasi manual dulu? (REL-04)
- [ ] Asumsi: 1 SP ≈ setengah hari kerja solo dengan bantuan AI; kalibrasi ulang setelah sprint 1.
