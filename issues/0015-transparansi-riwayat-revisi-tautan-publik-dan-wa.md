---
id: WF-15
title: Menentukan transparansi riwayat revisi pada Tautan Tagihan, Tautan Berbagi, dan pesan WhatsApp
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by:
  - WF-12
  - WF-14
---

## Question

Menjaga kepercayaan peserta (yang mengakses tanpa login) ketika tagihan atau status mereka berubah akibat **Revisi Tagihan** (mengacu pada semantik delta & saldo dari [Merumuskan aturan kalkulasi delta dan pembukuan append-only 3-akun saat Revisi Tagihan](./0012-aturan-kalkulasi-delta-dan-ledger-revisi-tagihan.md) serta alur alasan revisi dari [Merancang alur UX proses input data, guardrail penerbitan, dan pengalaman mode Revisi](./0014-alur-ux-proses-input-data-guardrail-dan-mode-revisi.md)), termasuk kasus peserta yang sebelumnya melihat status `Lunas` lalu berubah menjadi `Cicilan`, atau memperoleh kelebihan bayar / kredit:

1. **Tampilan di Tautan Tagihan Pribadi (`Bill Link`):** Informasi apa yang wajib tampil bila tagihan peserta pernah direvisi (mis. banner/kartu *"Tagihan diperbarui pada 17 Des · Alasan: Tambah biaya konsumsi & koreksi penalang"*, perbandingan porsi lama vs baru, total yang sudah dibayar, dan sisa baru atau kredit lebih bayar)?
2. **Tampilan di Tautan Berbagi Grup (`Share Link`) & Kartu Ringkasan PNG:** Sejauh mana riwayat revisi ditampilkan di halaman berbagi grup publik (cukup lencana `"Direvisi ×1"` + catatan ringkas alasan & tanggal tanpa membocorkan PII) dan apakah Kartu Ringkasan PNG perlu menandai versi revisi (`Revisi #1`)?
3. **Template pesan WhatsApp pasca-revisi:** Apakah Host perlu mendapat shortcut satu ketuk **"Bagikan Pembaruan Revisi ke WA"** (teks sopan khusus untuk grup WA & personal WA bagi peserta yang sisa tagihannya bertambah atau yang baru mendapat kredit `Perlu Diganti`) agar Host tidak canggung menjelaskan perubahan nominal di grup?

## Resolution

Keputusan disahkan dalam satu ronde:

1. **Tautan Tagihan Pribadi (`Bill Link`):** Jika Sesi pernah direvisi minimal 1 kali, halaman `Bill Link` menampilkan:
   - Banner ringkas revisi terbaru di bawah kartu status (*"Diperbarui · Revisi #N (tanggal) · Alasan: ..."*).
   - Rincian dampak khusus peserta tersebut: perbandingan porsi sebelum vs sesudah (dengan selisih `+Rp ...` / `-Rp ...`), total pembayaran & kredit yang sudah diakui tetap terlihat jelas, serta penanda khusus bila muncul kelebihan bayar/talangan (*"Kelebihan Rp ... otomatis masuk Saldo Kredit / Perlu Diganti"*).
   - Status ramah (bukan 404) untuk peserta `void` (dikeluarkan saat revisi): menampilkan keterangan *"Tidak ikut patungan pada Revisi #N"* beserta catatan bila sudah sempat menyetor (*"Setoran Rp ... Anda tetap tercatat sebagai Saldo Kredit / Perlu Diganti"*).
   - Disclosure `Lihat riwayat revisi (N)` bila Sesi direvisi lebih dari 1 kali (kronologis: nomor revisi, tanggal, alasan, dan perubahan porsi peserta, 100% bebas PII).
2. **Tautan Berbagi Grup (`Share Link`) & Kartu Ringkasan PNG:**
   - Pada `Share Link`, Sesi yang pernah direvisi menampilkan lencana **`Direvisi ×N`** + disclosure opsional `Riwayat Revisi (N)` (nomor revisi, tanggal, alasan, dan total biaya sesi sebelum vs sesudah, bebas PII individu).
   - Pada Kartu Ringkasan PNG (`summaryCardCanvas.ts`), header kartu menambahkan pill **`Revisi #N`** bila `revision_count > 0` agar versi gambar terbaru di grup WA mudah dibedakan dari gambar lama.
   - Tagihan berstatus `void` dikecualikan dari daftar tagihan aktif pada Kartu PNG maupun rekap teks WA.
3. **Template WhatsApp pasca-revisi (`whatsapp.ts`):**
   - Menambahkan shortcut 1-ketuk **`Bagikan Pembaruan Revisi ke WA`** yang langsung muncul setelah revisi diterapkan (berisi judul sesi + `Revisi #N`, alasan revisi, total biaya baru, ringkasan status terbaru termasuk `Perlu Diganti`, dan tautan `Share Link`).
   - Pesan personal `Ingatkan WA` (`buildPersonalBillMessage`) otomatis menyertakan 1 kalimat konteks revisi (*"Ada pembaruan tagihan (Revisi #N: <alasan>). Sudah dibayar Rp X, sisa terbaru: *Rp Y*."*) apabila Sesi pernah direvisi.
