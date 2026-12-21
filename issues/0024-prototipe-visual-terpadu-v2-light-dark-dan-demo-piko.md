---
id: WF-24
title: Membuat prototipe visual interaktif terpadu (Light/Dark Mode, 4-tab App Shell, dan Demo Piko)
status: closed
labels:
  - wayfinder:prototype
parent: WF-18
assignee: zaycho
blocked_by:
  - WF-20
  - WF-21
  - WF-22
---

## Question

Bangun satu artefak prototipe HTML/CSS/JS ringan (`docs/prototype-petepete-v2.html`) yang menyatukan seluruh keputusan dari [Menetapkan sistem identitas visual Petepete v2, kalibrasi warna WCAG AA, logo PWA, dan peran domain Piko](./0020-sistem-identitas-visual-v2-wcag-logo-dan-peran-piko.md), [Merancang arsitektur navigasi 4-tab, Hero Saldo lintas grup, Bottom Nav mobile, dan kontrak API agregasi](./0021-arsitektur-navigasi-4-tab-hero-saldo-dan-api-agregasi.md), dan [Merancang pengalaman Tanya Piko, Landing Page interaktif, dan penyelarasan tautan publik](./0022-pengalaman-tanya-piko-landing-interaktif-dan-tautan-publik.md) untuk diuji visual & dirasakan langsung oleh pemilik produk sebelum mengubah kode produksi Svelte:

1. Memvalidasi palet **Deep Teal + Oranye Koral + Emas** di **Tema Terang** dan **Tema Gelap (Lapangan Malam)** secara langsung.
2. Memvalidasi kenyamanan **4-tab Desktop + Bottom Navigation Bar Mobile** beserta Hero Saldo lintas grup + laci *Tanya Piko*.
3. Memvalidasi alur **Pengalaman Demo Interaktif Bareng Piko** di Landing Page `/` (desktop & mobile) agar hook, alur, dan tombol CTA terasa meyakinkan.

## Resolution

Prototipe visual interaktif terpadu telah dibuat, ditinjau langsung bersama pemilik produk, dilengkapi ikon navigasi + metrik + aktivitas, dan disahkan:

- **Artefak prototipe:** [docs/prototype-petepete-v2.html](../docs/prototype-petepete-v2.html)
- **Aset bersih & re-centered (`docs/assets/petepete-v2/`):** `logo.webp` (noise alpha tepi dibersihkan), `logo-maskable-preview.png` (skala isi `75%` di atas latar `#FAF9F7`), `piko.webp`, `hitung.webp` (re-center horizontal selesai), dan `sukses.webp`.
- **Hal yang tervalidasi & disahkan dari tinjauan langsung:**
  1. Kalibrasi warna WCAG AA **Coral Deep `#C23F0A` + Deep Teal `#003F40` + Emas `#FFB800`** di tema Terang dan **Lapangan Malam** (`#0E1717`/`#142121`, `#FF7A45`, `#2DD4BF`, `#FFB800`).
  2. **4-tab App Shell** (Desktop Top Nav + Mobile Bottom Nav 390px) wajib menyertakan ikon SVG pada keempat item navigasi (`Beranda`, `Grup Saya`, `Buku Kas`, `Aktivitas`), pill aktif oranye lembut (`#FFF0E6` / `#C23F0A`), ikon mata/dompet/koin pada Hero Saldo, serta ikon lingkaran panah masuk/keluar pada baris Aktivitas.
  3. **Laci *Tanya Piko*** (penjelasan Buku Kas 3-Akun real + kalkulator cepat + slot video lazy-load) dan **Demo Interaktif Bareng Piko** di Landing Page `/` (3 skenario + transisi 3 pose + preview WA) serta sentuhan ringan Piko pada halaman publik (`/bill` Lunas & konfirmasi `/rsvp`).
