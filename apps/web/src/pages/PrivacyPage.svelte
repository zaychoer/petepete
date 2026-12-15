<script lang="ts">
  import Icon from '../components/Icon.svelte';

  interface Props {
    onNavigate: (path: string) => void;
  }
  let { onNavigate }: Props = $props();
</script>

<article class="mx-auto flex max-w-[68ch] flex-col gap-4 py-2 text-sm leading-relaxed">
  <div class="flex items-center justify-between gap-2">
    <h1 class="text-2xl font-bold">Kebijakan Privasi Petepete</h1>
    <button type="button" class="btn btn-sm btn-ghost gap-1.5" onclick={() => onNavigate('/')}>
      <Icon name="arrow-left" size={14} />
      <span>Beranda</span>
    </button>
  </div>
  <p class="text-xs text-base-content/65">Berlaku mulai: 15 Desember 2026 · Mengacu pada UU No. 27 Tahun 2022 tentang Pelindungan Data Pribadi (UU PDP)</p>

  <div class="card card-border bg-base-100">
    <div class="card-body gap-3">
      <h2 class="card-title text-base">1. Data Pribadi yang Kami Simpan</h2>
      <ul class="list-disc space-y-1 pl-5">
        <li><strong>Akun Host:</strong> alamat email, pengenal unik Google (<code>sub</code> jika masuk via Google), dan nama tampilan.</li>
        <li><strong>Anggota &amp; Tamu Grup:</strong> nama tampilan serta nomor WhatsApp (opsional dan bersifat privat, hanya terlihat oleh Host grup).</li>
        <li><strong>Catatan Patungan &amp; Buku Kas:</strong> daftar sesi, pos biaya, pembagian tagihan, catatan pembayaran manual, dan saldo kas grup.</li>
      </ul>

      <h2 class="card-title mt-2 text-base">2. Petepete Tidak Menampung Dana</h2>
      <p>
        Petepete adalah alat pencatatan patungan dan buku kas transparan. <strong>Saldo pada Petepete bukan dana tersimpan, bukan uang elektronik, dan bukan rekening penampungan.</strong> Seluruh transfer atau pembayaran tunai dilakukan langsung antar peserta dan Host di luar sistem Petepete.
      </p>

      <h2 class="card-title mt-2 text-base">3. Privasi Tautan Publik (<em>Share Link</em>, <em>RSVP Link</em>, <em>Bill Link</em>)</h2>
      <p>
        Tautan publik yang dibagikan Host ke grup WhatsApp hanya menampilkan nama tampilan dan angka patungan. Kami <strong>tidak pernah menampilkan alamat email maupun nomor HP/WA anggota lain</strong> pada tautan publik, dan setiap tautan dapat diputar ulang (<em>reset</em>) oleh Host kapan saja.
      </p>

      <h2 class="card-title mt-2 text-base">4. Hak Hapus Akun &amp; Anonimisasi Permanen</h2>
      <p>
        Sesuai Pasal 8, 43, dan 44 UU PDP, Anda berhak menghapus akun kapan saja melalui menu <strong>Akun &amp; Privasi</strong>. Saat akun dihapus, email, pengenal Google, dan nomor HP Anda dihapus permanen (tanpa tabel pemetaan balik), semua sesi login dicabut, dan nama Anda pada riwayat buku kas grup diubah menjadi <strong>"Mantan anggota"</strong> agar keutuhan angka buku kas tetap terjaga. Salinan cadangan otomatis (seperti D1 Time Travel / backup harian) akan terhapus bergulir sesuai jendela retensi maksimal 14–30 hari.
      </p>

      <h2 class="card-title mt-2 text-base">5. Keamanan &amp; Pemberitahuan Insiden</h2>
      <p>
        Kami menerapkan isolasi otorisasi per grup, cookie sesi terenkripsi <code>HttpOnly</code>, serta pembersihan PII pada seluruh log error. Apabila terjadi kegagalan pelindungan data pribadi, kami berkomitmen menyampaikan pemberitahuan tertulis maksimal <strong>3 × 24 jam</strong> sesuai Pasal 46 UU PDP.
      </p>
    </div>
  </div>
</article>
