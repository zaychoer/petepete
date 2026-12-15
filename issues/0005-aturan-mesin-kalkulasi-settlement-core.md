---
id: WF-5
title: Merumuskan aturan mesin kalkulasi settlement_core (biaya kustom, subset, bobot, dan pembulatan ke kas)
status: closed
labels:
  - wayfinder:grilling
parent: WF-1
assignee: zaycho
blocked_by:
  - WF-4
---

## Question

Bergantung pada hasil [Menyatukan model domain Group-Event-Session dan menyeleksi fitur acara dari brainstroming.md](./0004-model-domain-terpadu-dan-adopsi-fitur-acara.md).

Merumuskan aturan matematika yang deterministik untuk crate murni Rust `settlement_core` (semua nominal uang dalam integer Rupiah `i64`, tanpa floating-point) agar menggabungkan secara konsisten aturan hitung `Petepete MVP` (`Billing.preview/1`) dan `brainstroming.md`:

1. **Interaksi `Custom Share` (`custom_amount`) vs `Cost Item` `subset`:** Karena `Custom Share` sudah dipastikan masuk MVP, bagaimana perilakunya ketika ada `Cost Item` khusus sebagian peserta (`scope = subset`, mis. minum untuk 6 dari 10 orang)? Apakah `custom_amount` meng-override total bagian seluruh `Session`, atau hanya pos umum (`all`), atau saling eksklusif?
2. **Urutan operasi & pembulatan ke kas:** Bagaimana urutan pasti antara menghitung beban per pos/bobot, menerapkan `custom_amount`, membulatkan ke atas ke `rounding_unit` (Rp500/Rp1.000/nonaktif) sehingga selisihnya masuk akun `kas`, dan memotong kredit saldo peserta sebelumnya (`credit_applied`)?
3. **Validasi & kasus tepi:** Bagaimana menangani total `custom_amount` yang melebihi total biaya `Session`, total bobot non-kustom = 0 padahal masih ada sisa beban, peserta dengan `custom_amount = 0` vs tidak *Ikut Patungan*, dan pembagian yang menyisakan Rp1–Rp999 saat pembulatan dimatikan? *(Catatan: `quantity` pada `Cost Item` sudah dikunci integer `≥ 1`, jadi `qty × unit_price` selalu eksak `i64`.)*
4. **Contoh uji wajib (*golden test cases*):** Menyepakati minimal 3–5 skenario angka konkret (termasuk contoh uji wajib Petepete Rp350rb+Rp100rb+Rp60rb dan skenario acara vila dengan keluarga bobot 2× + biaya kustom) yang harus lulus unit test `settlement_core`.

## Resolution

Aturan deterministik untuk crate Rust murni `crates/settlement_core` (100% integer Rupiah `i64` tanpa floating-point; istilah kanonis diperbarui di [GLOSSARY.md](../GLOSSARY.md)):

1. **Representasi & aritmetika bebas float:**
   - Bobot porsi disimpan sebagai integer berskala perseratus **`weight_centi`** (`1,00× = 100`, `0,50× = 50`, `1,20× = 120`, `2,00× = 200`, minimum `1`).
   - Nominal setiap `Cost Item` adalah `total_amount = quantity * unit_price` dengan `quantity: i64 >= 1` (eksak, batas aman D1 `|amount| <= 2^53 - 1`).
   - Bagian mentah tiap peserta non-kustom lintas seluruh `Cost Item` diakumulasi sebagai **pecahan rasional eksak `(num: i128, den: i128)`** (disederhanakan via `gcd`), lalu dibulatkan **satu kali saja** di akhir per peserta untuk mencegah *double-rounding*.

2. **Interaksi `Custom Share` vs `Cost Item` (`all` / `subset`):**
   - **`Custom Share` (`custom_amount`) = Total Final Sesi** (Opsi A): peserta berkustom membayar tepat `custom_amount`, tidak dibulatkan lagi, dan **dikecualikan** dari `Cost Item` bertipe `subset`.
   - Pool umum: `sisa_all = SUM(cost_items where scope = all) − SUM(custom_amount)`.
   - Peserta non-kustom (`billed = true`, `custom_amount = None`) menerima bagian dari `sisa_all` proporsional terhadap `weight_centi`, ditambah bagian dari tiap `Cost Item` `subset` yang mencantumkannya (proporsional terhadap `weight_centi` para penanggung pos `subset` tersebut).
   - **Penalang (`Payer`) tidak wajib `billed = true`**: anggota/tamu yang menalangi biaya namun tidak ikut patungan tetap sah dengan `share = 0`, `amount_due = 0`, dan kredit penuh `+talangan` di ledger.

3. **Pembulatan (`rounding_unit`) & akun `kas`:**
   - Pilihan di pengaturan Grup: **`rounding_unit ∈ {1, 100, 500, 1000}`** (default `1000`).
   - Setiap peserta non-kustom dibulatkan **ke atas (`ceil`)** ke `rounding_unit`: `share = ceil_div(num, den * rounding_unit) * rounding_unit`.
   - Seluruh selisih `kas_delta = SUM(share) − total_cost` (selalu `≥ 0`) masuk ke akun **`kas`**.

4. **Perhitungan `amount_due` & proyeksi saldo:**
   - `offset_tersedia = max(0, saldo_ledger_sebelum_sesi) + total_talangan_sesi_ini`
   - `credit_applied = min(share, offset_tersedia)`
   - `amount_due = share − credit_applied` *(selalu `≥ 0`; saldo negatif / utang sesi lama tidak ditambahkan ke `amount_due` sesi baru agar tidak terjadi penagihan ganda)*.
   - `projected_balance = saldo_ledger_sebelum_sesi + total_talangan_sesi_ini − share`.

5. **Validasi wajib sebelum `Billing.issue` (gagal → blokir terbit):**
   - `total_cost > 0`, minimal 1 peserta `billed = true`, setiap `Cost Item` punya minimal 1 penanggung non-kustom `billed = true` (`EmptyCostItemScope`), dan setiap peserta non-kustom punya `weight_centi >= 1`.
   - Jika ada peserta non-kustom: wajib `SUM(custom_amount) <= SUM(all_items)` (gagal → `CustomShareExceedsCommonPool`).
   - Jika semua peserta `billed = true` memakai `custom_amount` (0 non-kustom): wajib seluruh `Cost Item` bertipe `all` dan `SUM(custom_amount) >= total_cost` (kurang → `CustomShareUnderfunded`; lebih → surplus masuk `kas` dan ditampilkan eksplisit `"Masuk kas: RpX"`).
   - `custom_amount == 0` diperbolehkan (`share = 0`); `custom_amount < 0` ditolak.

6. **5 Contoh Uji Wajib (*Golden Test Cases*):**
   - **GC-1 (Futsal `all` + `subset`, `rounding = 1.000`):** 10 peserta `1,00×`; Lapangan Rp350rb (`all`, A1) + Wasit Rp100rb (`all`, A2) + Minum Rp60rb (`subset` A1–A6, A3). Hasil: A1–A6 `share = Rp55.000`, A7–A10 `share = Rp45.000`, `kas = Rp0`; A1/A2/A3 `amount_due = Rp0` dengan proyeksi saldo `+Rp295.000` / `+Rp45.000` / `+Rp5.000`.
   - **GC-2 (Anti *double-rounding* & `kas`, `rounding = 1.000`, 3 peserta `1,00×`):** (2a) Rp100rb + Rp50rb (`all`) → `Rp50.000`/orang, `kas = Rp0`; (2b) Rp100rb (`all`, P1) → `Rp34.000`/orang, `kas = +Rp2.000`, `SUM(ledger) = 0`.
   - **GC-3 (Liburan Vila `weight 2,00×` + `Custom Share` + `subset` + `qty × unit_price`, `rounding = 500`):** Andi `1,00×`, Budi `2,00×`, Citra `1,00×`, Dedi `Custom Share = Rp150.000`; Vila Rp1.000rb (`all`, Budi), Air `4×Rp25rb` (`all`, Andi), Kopi Rp90rb (`subset` Andi & Citra, Citra). Hasil: Dedi Rp150.000; Budi Rp475.000 (`amount_due = Rp0`, proyeksi `+Rp525.000`); Andi Rp282.500 (`amount_due = Rp182.500`); Citra Rp282.500 (`amount_due = Rp192.500`); `kas = Rp0`.
   - **GC-4 (Penalang non-billed + kredit lama + utang lama, `rounding = 1.000`):** Raka (`billed = false`, talangan Rp200rb) + 4 pemain (`share = Rp50.000`): Eko (`+Rp60rb` → `amount_due = Rp0`, proyeksi `+Rp10rb`), Fajar (`+Rp20rb` → `amount_due = Rp30rb`), Gilang (`−Rp30rb` → `amount_due = Rp50rb`, proyeksi `−Rp80rb`), Hadi (`Rp0` → `amount_due = Rp50rb`); Raka proyeksi `+Rp200.000`.
   - **GC-5 (Semua kustom & validasi error):** 3 peserta semua kustom (Rp400rb, Rp400rb, Rp250rb) atas biaya Rp1.000rb → surplus `+Rp50.000` masuk `kas`; `custom_amount = 0` sah (`share = Rp0`); error `CustomShareUnderfunded`, `CustomShareExceedsCommonPool`, `EmptyCostItemScope`, dan `custom_amount < 0` / `weight_centi == 0` wajib ditolak.
