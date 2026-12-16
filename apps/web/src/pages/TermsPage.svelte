<script lang="ts">
  import Icon from '../components/Icon.svelte';

  interface Props {
    onNavigate: (path: string) => void;
  }
  let { onNavigate }: Props = $props();

  function goBack() {
    if (typeof window !== 'undefined' && window.history.length > 1) {
      window.history.back();
    } else {
      onNavigate('/');
    }
  }
</script>

<article class="mx-auto flex w-full min-w-0 max-w-[58ch] flex-col gap-4 py-1 text-[15px] leading-relaxed text-pretty sm:py-3">
  <div class="flex flex-col items-start gap-2">
    <button
      type="button"
      class="btn btn-ghost min-h-11 -ml-2 gap-1.5 rounded-xl px-2.5 text-sm font-medium text-base-content/80"
      onclick={goBack}
    >
      <Icon name="arrow-left" size={16} />
      <span>Kembali</span>
    </button>
    <h1 class="font-display text-2xl font-bold tracking-tight text-base-content sm:text-3xl">
      Syarat &amp; Ketentuan Petepete
    </h1>
    <p class="max-w-[58ch] text-sm text-base-content/75">
      Berlaku mulai 15 Desember 2026 · Layanan pencatatan patungan dan kas grup petepete.zaycho.id.
    </p>
  </div>

  <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
    <section class="flex flex-col gap-2.5 p-5 sm:p-6">
      <h2 class="font-display text-base font-bold leading-snug text-base-content">
        1. Ruang Lingkup Layanan
      </h2>
      <p class="text-base-content/90">
        Petepete menyediakan perangkat lunak pencatatan patungan biaya, pembagian porsi, pelacakan cicilan manual, serta buku kas transparan untuk grup rutin maupun acara sekali jalan.
      </p>
    </section>

    <section class="flex flex-col gap-2.5 p-5 sm:p-6">
      <h2 class="font-display text-base font-bold leading-snug text-base-content">
        2. Bukan Lembaga Keuangan
      </h2>
      <p class="text-base-content/90">
        Petepete bukan bank, penyelenggara uang elektronik, maupun dompet digital. Angka saldo, kredit, atau keterangan <em>Perlu Diganti</em> merupakan catatan pembukuan antar anggota grup yang dikelola langsung oleh Host masing-masing.
      </p>
    </section>

    <section class="flex flex-col gap-2.5 p-5 sm:p-6">
      <h2 class="font-display text-base font-bold leading-snug text-base-content">
        3. Tanggung Jawab Host &amp; Pengguna
      </h2>
      <ul class="list-disc space-y-1.5 pl-5 text-base-content/90">
        <li>
          Host bertanggung jawab atas ketepatan pos biaya, verifikasi pembayaran manual, serta penjagaan tautan grup yang dibagikan.
        </li>
        <li>
          Dilarang menggunakan layanan untuk aktivitas ilegal, pesan sampah, atau memasukkan data pribadi pihak lain tanpa persetujuan yang sah.
        </li>
      </ul>
    </section>

    <section class="flex flex-col gap-3 p-5 sm:p-6">
      <h2 class="font-display text-base font-bold leading-snug text-base-content">
        4. Perubahan &amp; Kontak
      </h2>
      <p class="text-base-content/90">
        Ketentuan ini dapat diperbarui seiring perkembangan fitur, termasuk integrasi metode pembayaran pada tahap berikutnya. Pertanyaan mengenai ketentuan layanan dapat dikirimkan ke alamat email resmi kami:
      </p>
      <div class="flex flex-wrap items-center gap-2 pt-0.5">
        <a
          href="mailto:halo@petepete.zaycho.id"
          class="inline-flex min-h-11 items-center gap-2 rounded-xl border border-base-300 bg-base-200/70 px-4 text-sm font-semibold text-primary hover:bg-base-300/60"
        >
          <Icon name="mail" size={16} />
          <span>halo@petepete.zaycho.id</span>
        </a>
        <button
          type="button"
          class="btn btn-ghost min-h-11 gap-1.5 rounded-xl px-4 text-sm font-semibold text-base-content"
          onclick={() => onNavigate('/privacy')}
        >
          <span>Baca Kebijakan Privasi</span>
          <Icon name="arrow-right" size={15} />
        </button>
      </div>
    </section>
  </div>
</article>
