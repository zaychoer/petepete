---
id: WF-17
title: Menyusun spesifikasi teknis terpadu dan backlog tiket implementasi Proses Input & Revisi Tagihan
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by: []
---

## Question

Merangkum seluruh keputusan dari [Peta Proses Input Data Bertahap & Revisi Tagihan Petepete](./0010-peta-proses-input-dan-revisi-tagihan-petepete.md) menjadi satu dokumen **Spesifikasi Teknis & Backlog Tiket Implementasi end-to-end** yang siap dieksekusi:

1. **Prioritas & urutan rilis implementasi:** Apakah seluruh paket (Rust `settlement_core` + migrasi D1 `0003` + API `workers-rs` + UI Draf Guardrails & Mode Revisi + Transparansi Publik `Bill Link`/`Share Link`/PNG/WA) dieksekusi dalam 1 rilis berurutan per lapisan (*Core & D1 -> API -> UI Host -> Publik & WA -> Uji E2E & Deploy*), atau dipecah menjadi 2 tahap rilis (Tahap 1: Guardrail Draf + Mode Revisi inti; Tahap 2: Transparansi publik & template WA)?
2. **Strategi pengujian & pengamanan migrasi produksi D1:** Apa daftar wajib tes sebelum deploy produksi (6 golden unit tests `settlement_core`, uji migrasi `0003_session_revisions.sql` di D1 lokal dengan data existing, uji E2E positif & negatif untuk 6 skenario revisi + rollback `cancel-issue`, serta backup `wrangler d1 export` sebelum migrasi produksi)?
3. **Pengesahan dokumen akhir:** Menentukan lokasi dokumen spesifikasi terpadu (mis. `docs/SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md`) dan menyepakati daftar tiket implementasi siap eksekusi agar peta Wayfinder ini dapat ditutup tuntas.

## Resolution

Keputusan disahkan dalam satu ronde dan dokumen akhir diterbitkan:

1. **Rilis terpadu 5 tahap (8 tiket implementasi):** Seluruh fitur dieksekusi berurutan per lapisan (*Core & D1 -> API Workers -> UI Host -> Transparansi Publik & WA -> Uji E2E & Rilis Produksi*) dalam 1 rilis terpadu agar pengalaman Host dan transparansi peserta di `Bill Link`/`Share Link` rilis serentak.
2. **4 gerbang keamanan migrasi produksi:** Lulus 100% `cargo test --workspace` (termasuk 6 golden tests Revisi Tagihan) + `svelte-check` + `npm run test:web`; uji migrasi `0003_session_revisions.sql` di D1 lokal pada data existing beserta verifikasi trigger; lulus suite E2E positif & negatif; serta backup penuh D1 produksi (`wrangler d1 export --remote`) sebelum `db:migrate:prod` dengan urutan deploy API Workers lebih dulu baru Web Pages.
3. **Dokumen spesifikasi & backlog akhir:** Diterbitkan lengkap di [docs/SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md](../docs/SPEC-REVISI-TAGIHAN-DAN-PROSES-INPUT.md). Seluruh tiket pada peta telah tuntas dan siap hand-off ke implementasi.
