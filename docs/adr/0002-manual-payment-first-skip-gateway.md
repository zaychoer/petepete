# 0002 — Pembayaran Manual Dulu di MVP (Skip Payment Gateway)

Status: accepted

Integrasi payment gateway dengan sub-account host (Xendit/Midtrans) di spec `Petepete MVP` menyita jalur kritis terbesar (22 SP) sekaligus membawa friksi non-teknis berupa syarat KYC host perorangan dan biaya transaksi. Untuk mempercepat validasi MVP solo developer dan tetap mengakomodasi kebutuhan cicilan bertahap dari `brainstroming.md`, kita memutuskan **melewatkan payment gateway di MVP** dan memproses pencatatan pembayaran secara **manual oleh host/bendahara** terlebih dahulu.

## Considered Options

- **Payment Gateway sejak MVP (Xendit/Midtrans sub-account)** — rekonsiliasi lunas otomatis lewat webhook, tetapi memblokir jalur kritis dan menambah beban onboarding KYC host.
- **Pembayaran manual dulu, Payment Gateway di P1** *(dipilih)* — memangkas 22 SP dari jalur kritis MVP, membuka dukungan alami untuk cicilan bertahap dan berbagai metode transfer/tunai/QRIS statis, sambil tetap menjaga integritas pencatatan lewat double-entry ledger.

## Consequences

- Status lunas tidak lagi dikunci khusus pada webhook gateway; perlu aturan verifikasi, pencatatan pembayaran sebagian/penuh, dan pembatalan/koreksi (*reverse txn*) yang aman oleh host.
- Desain tabel `bills` dan `ledger` tetap perlu rapi agar integrasi gateway di P1 bisa ditambahkan tanpa merombak ulang fondasi buku kas.
