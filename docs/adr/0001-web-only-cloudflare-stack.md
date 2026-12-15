# 0001 — Gunakan Stack Web-only SPA di Cloudflare (Svelte + Rust + D1)

Status: accepted

Menggabungkan dua dokumen awal (`Petepete MVP` dan `brainstroming.md`) di bawah kendala solo developer + AI selama 8–12 minggu membuat pemeliharaan tiga codebase terpisah (Flutter Android + Next.js + Elixir/Phoenix/PostgreSQL di Fly.io) terlalu berat. Kita mengunci stack **Web-only SPA (Svelte + TypeScript + Vite + Tailwind CSS di Cloudflare Pages) + Rust (`workers-rs` / Axum di Cloudflare Workers) + Cloudflare D1 (SQLite)** agar seluruh produk berada di satu ekosistem edge berbiaya minimal dengan akses instan lewat browser HP tanpa perlu install aplikasi atau proses rilis Play Store.

## Considered Options

- **Flutter (Android) + Next.js (Vercel) + Elixir/Phoenix + PostgreSQL + Oban (Fly.io)** — kuat untuk native push, Phoenix Channels, dan `Ecto.Multi`, tetapi terlalu mahal secara waktu pengembangan dan biaya operasional untuk solo dev di tahap validasi awal.
- **Svelte + TS + Tailwind (CF Pages) + Rust (`workers-rs`/Axum) + Cloudflare D1 (SQLite)** *(dipilih)* — satu antarmuka web mobile-first untuk host dan peserta, mesin kalkulasi `settlement_core` murni Rust yang bisa dites ketat, dan biaya infrastruktur mendekati nol.

## Consequences

- Fitur native mobile (FCM push, rilis Play Store, iOS) keluar dari scope MVP; pengingat dan distribusi bertumpu pada Web + WhatsApp link.
- Pola double-entry ledger (yang sebelumnya bergantung pada `Ecto.Multi` dan trigger PostgreSQL) harus diverifikasi dan disesuaikan dengan batasan transaksi SQLite di Cloudflare D1.
