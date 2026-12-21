---
id: WF-25
title: Menyusun spesifikasi terpadu dan backlog implementasi Rebrand Petepete v2 & Video Marketing
status: closed
labels:
  - wayfinder:grilling
parent: WF-18
assignee: zaycho
blocked_by:
  - WF-21
  - WF-22
  - WF-23
  - WF-24
---

## Question

Mengonsolidasikan seluruh keputusan yang telah disahkan menjadi dokumen handoff final (`docs/SPEC-REBRAND-UIUX-PIKO-DAN-VIDEO-MARKETING.md`), pembaruan [DESIGN.md](../DESIGN.md), serta urutan backlog implementasi end-to-end:

1. **Tahapan Rilis Aman (Zero Regression):** Mengurutkan fase implementasi (mis. Fase 1: Token warna + logo/PWA + aset Piko; Fase 2: Backend API agregasi + 4-tab App Shell + Bottom Nav + Tanya Piko; Fase 3: Upgrade Landing Page interaktif + penyelarasan halaman publik; Fase 4: Produksi & render 2 paket Video Marketing 9:16 & 16:9).
2. **Kriteria Terima & Gerbang Verifikasi:** Menetapkan checklist kualitas sebelum rilis produksi (WCAG AA contrast check, unit/E2E tests 100% lulus tanpa regresi fitur lama, uji mobile 375px + desktop 1440px, ukuran aset WebP/MP4 optimal).

## Resolution

Spesifikasi terpadu, pembaruan sistem desain, dan backlog implementasi 4 fase telah diterbitkan dan disahkan:

- **Spesifikasi Handoff & Backlog 8 Tiket (`IMP-1`..`IMP-8`):** [docs/SPEC-REBRAND-UIUX-PIKO-DAN-VIDEO-MARKETING.md](../docs/SPEC-REBRAND-UIUX-PIKO-DAN-VIDEO-MARKETING.md)
- **Sistem Desain v2 Terbarui:** [DESIGN.md](../DESIGN.md)
- **Ringkasan keputusan final:**
  1. **4 Fase Implementasi Tanpa Regresi (nol migrasi D1 destruktif):** Fase 1 (Aset merek/PWA `?v=4`/Piko re-center + Token WCAG AA & wordmark), Fase 2 (Backend `GET /api/dashboard` & `GET /api/activity` -> 4-Tab App Shell + Bottom Nav berikon SVG + Hero Saldo + Lonceng H+1 + *Tanya Piko*), Fase 3 (Landing Demo Interaktif Bareng Piko + penyelarasan halaman publik), Fase 4 (Produksi 2 Video HyperFrames di `marketing/video/` + embed web lazy-load).
  2. **Hosting Video Lazy-Load:** Master bitrate tinggi (`CRF 18`) disimpan di `marketing/video/out/` untuk unggah sosmed; versi web ringan (`< 5 MB`) di `apps/web/public/media/` (Cloudflare Pages CDN, hanya diunduh saat diklik).
  3. **Gerbang Kualitas Wajib:** `cargo test --workspace` + wasm check, `svelte-check` + `test:web` + `build:web`, seluruh E2E lokal (termasuk test baru `dashboard`/`activity`), audit Desktop `1440px` & Mobile `390px` (Light/Dark Mode), `npx hyperframes check --safe-zone tiktok`, serta urutan deploy **API Worker lebih dulu, baru Web Pages**.
