# 0003 — Skip WhatsApp OTP Lokal untuk Autentikasi MVP

Status: accepted

Spec `Petepete MVP` awalnya merancang autentikasi host menggunakan OTP WhatsApp lewat penyedia lokal Indonesia beserta kemungkinan fallback SMS. Untuk memangkas biaya variabel bulanan sejak awal pada produk Web-only SPA yang dikerjakan solo, kita memutuskan **tidak menggunakan WhatsApp OTP lokal (maupun SMS OTP)** di MVP dan akan memilih mekanisme autentikasi web berbiaya nol/minimal (seperti Google OAuth, Email Magic Link, Passkey, atau akses berbasis PIN/Magic URL).

## Considered Options

- **WhatsApp OTP lokal + fallback SMS** — familiar bagi pengguna Indonesia dan langsung memverifikasi nomor WA, tetapi menimbulkan biaya per pengiriman OTP serta ketergantungan pada approval template Meta/vendor.
- **Autentikasi web zero/low-cost tanpa WA OTP** *(dipilih)* — biaya operasional mendekati nol dan bebas dari integrasi vendor OTP berbayar.

## Consequences

- Identitas utama akun host tidak lagi otomatis terikat pada nomor HP terverifikasi; nomor WA peserta/host (jika dibutuhkan untuk tombol `wa.me`) bersifat opsional atau terpisah dari mekanisme login.
- Pemilihan metode autentikasi pengganti beserta dampaknya ke UX onboarding dan UU PDP akan diputuskan setelah riset opsi autentikasi zero/low-cost di Cloudflare Workers.
