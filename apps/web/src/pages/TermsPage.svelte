<script lang="ts">
  import Icon from '../components/Icon.svelte';

  interface Props {
    onNavigate: (path: string) => void;
  }
  let { onNavigate }: Props = $props();
</script>

<article class="mx-auto flex max-w-[68ch] flex-col gap-4 py-2 text-sm leading-relaxed">
  <div class="flex items-center justify-between gap-2">
    <h1 class="text-2xl font-bold">Syarat &amp; Ketentuan Petepete</h1>
    <button type="button" class="btn btn-sm btn-ghost gap-1.5" onclick={() => onNavigate('/')}>
      <Icon name="arrow-left" size={14} />
      <span>Beranda</span>
    </button>
  </div>
  <p class="text-xs text-base-content/65">Berlaku mulai: 15 Desember 2026</p>

  <div class="card card-border bg-base-100">
    <div class="card-body gap-3">
      <h2 class="card-title text-base">1. Ruang Lingkup Layanan</h2>
      <p>
        Petepete menyediakan perangkat lunak pencatatan patungan biaya, pembagian porsi, pelacakan cicilan manual, dan buku kas untuk grup rutin maupun acara sekali jalan.
      </p>

      <h2 class="card-title mt-2 text-base">2. Bukan Lembaga Keuangan</h2>
      <p>
        Petepete bukan bank, penyelenggara uang elektronik, maupun dompet digital. Angka saldo, kredit, atau keterangan <em>Perlu Diganti</em> merupakan catatan pembukuan antar anggota grup yang dikelola oleh Host grup masing-masing.
      </p>

      <h2 class="card-title mt-2 text-base">3. Tanggung Jawab Host &amp; Pengguna</h2>
      <ul class="list-disc space-y-1 pl-5">
        <li>Host bertanggung jawab atas kebenaran pos biaya, verifikasi pembayaran manual, serta penjagaan tautan grup yang dibagikan.</li>
        <li>Dilarang menggunakan layanan untuk aktivitas ilegal, spam, atau memasukkan data pribadi pihak lain tanpa persetujuan yang sah.</li>
      </ul>

      <h2 class="card-title mt-2 text-base">4. Perubahan &amp; Kontak</h2>
      <p>
        Ketentuan ini dapat diperbarui seiring perkembangan fitur (seperti integrasi metode pembayaran di fase berikutnya). Informasi privasi data pribadi dijelaskan pada halaman
        <button type="button" class="link" onclick={() => onNavigate('/privacy')}>Kebijakan Privasi</button>.
      </p>
    </div>
  </div>
</article>
