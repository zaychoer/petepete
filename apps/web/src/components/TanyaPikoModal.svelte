<script lang="ts">
  import { applyRupiahInput, formatRupiah, parseRupiahInput } from '../lib/api';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  interface ShortcutItem {
    label: string;
    icon: 'plus' | 'wallet' | 'calendar' | 'users' | 'receipt';
    onClick: () => void;
  }

  interface Props {
    open: boolean;
    onClose: () => void;
    contextLabel?: string;
    kasBalance: number;
    treasuryBalance: number;
    totalToReimburse: number;
    totalOpenBills?: number;
    shortcuts?: ShortcutItem[];
  }

  let {
    open,
    onClose,
    contextLabel = 'Semua Grup Aktif',
    kasBalance,
    treasuryBalance,
    totalToReimburse,
    totalOpenBills = 0,
    shortcuts = [],
  }: Props = $props();

  type PikoTab = 'saldo' | 'calc' | 'video';
  let activeTab = $state<PikoTab>('saldo');

  // Kalkulator cepat (deterministik, tidak mengubah Buku Kas)
  let calcMode = $state<'equal' | 'flat'>('equal');
  let calcCost = $state('650.000');
  let calcPlayers = $state(14);
  let calcRounding = $state(1000);
  let calcFlatFee = $state('50.000');

  // Lazy-load video explainer: hanya render <video> saat pengguna klik tombol putar
  let videoLoaded = $state(false);
  let videoError = $state(false);

  const calcResult = $derived.by(() => {
    const cost = Math.max(0, parseRupiahInput(calcCost) ?? 0);
    const players = Math.max(1, Math.min(200, Math.trunc(calcPlayers || 1)));
    if (calcMode === 'flat') {
      const fee = Math.max(0, parseRupiahInput(calcFlatFee) ?? 0);
      const collected = fee * players;
      return {
        cost,
        players,
        perPerson: fee,
        collected,
        kasDelta: collected - cost,
      };
    }
    const unit = Math.max(1, calcRounding);
    const perPerson = cost > 0 ? Math.ceil(cost / players / unit) * unit : 0;
    const collected = perPerson * players;
    return {
      cost,
      players,
      perPerson,
      collected,
      kasDelta: collected - cost,
    };
  });

  const pikoImg = $derived(
    activeTab === 'calc'
      ? '/brand/hitung.webp'
      : activeTab === 'video' && videoLoaded
        ? '/brand/sukses.webp'
        : '/brand/piko.webp',
  );

  const pikoBubble = $derived.by(() => {
    if (activeTab === 'calc') {
      return 'Mau simulasi patungan sebelum bikin sesi? Ubah nominal di bawah, aku hitungin tanpa mengubah Buku Kas.';
    }
    if (activeTab === 'video') {
      return 'Lihat contoh alur main Mini Soccer dari RSVP sampai Buku Kas rapi cuma dalam 1 menit!';
    }
    return `Hai! Ini ringkasan 3 akun di ${contextLabel}. Semua angka dihitung langsung dari catatan transaksi yang sah.`;
  });

  function handleClose() {
    videoLoaded = false;
    videoError = false;
    onClose();
  }
</script>

<Modal {open} label="Tanya Piko" onClose={handleClose}>
  <div class="flex flex-col gap-4">
    <!-- Banner Piko -->
    <div class="pt-piko-banner flex items-center gap-3.5 p-3.5">
      <img
        src={pikoImg}
        alt="Piko"
        width="64"
        height="64"
        class="h-16 w-16 shrink-0 object-contain"
        decoding="async"
      />
      <div class="min-w-0">
        <p class="font-display text-sm font-bold text-secondary">Piko · Asisten Patungan</p>
        <p class="mt-0.5 text-xs leading-relaxed text-base-content/85">{pikoBubble}</p>
      </div>
    </div>

    <!-- Switcher 3 Modul -->
    <div role="tablist" aria-label="Pilih bantuan Piko" class="pt-segmented w-full">
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'saldo'}
        class="pt-seg-btn flex-1 text-xs"
        onclick={() => (activeTab = 'saldo')}
      >
        Posisi 3 Akun
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'calc'}
        class="pt-seg-btn flex-1 text-xs"
        onclick={() => (activeTab = 'calc')}
      >
        Hitung Cepat
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'video'}
        class="pt-seg-btn flex-1 text-xs"
        onclick={() => (activeTab = 'video')}
      >
        Video 1 Menit
      </button>
    </div>

    {#if activeTab === 'saldo'}
      <div class="flex flex-col gap-2.5">
        <div class="rounded-xl border border-base-300/80 bg-base-200/50 p-3.5">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-bold text-base-content">1. Kas Grup</span>
            <strong class="num text-sm font-bold {kasBalance < 0 ? 'text-error' : 'text-success'}">
              {formatRupiah(kasBalance)}
            </strong>
          </div>
          <p class="mt-1 text-xs leading-relaxed text-base-content/75">
            Uang milik bersama grup dari saldo awal, iuran kas, atau selisih pembulatan patungan.
          </p>
        </div>

        <div class="rounded-xl border border-base-300/80 bg-base-200/50 p-3.5">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-bold text-base-content">2. Dana di Bendahara</span>
            <strong class="num text-sm font-bold text-base-content">
              {formatRupiah(treasuryBalance)}
            </strong>
          </div>
          <p class="mt-1 text-xs leading-relaxed text-base-content/75">
            Total uang fisik atau saldo rekening yang sedang dipegang bendahara (termasuk titipan untuk mengganti penalang).
          </p>
        </div>

        <div class="rounded-xl border border-base-300/80 bg-base-200/50 p-3.5">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-bold text-base-content">3. Perlu Diganti (Hak Penalang)</span>
            <strong class="num text-sm font-bold {totalToReimburse > 0 ? 'text-primary' : 'text-base-content'}">
              {formatRupiah(totalToReimburse)}
            </strong>
          </div>
          <p class="mt-1 text-xs leading-relaxed text-base-content/75">
            Hak anggota yang menalangi biaya atau kelebihan bayar. Lunasi balik dari Dana di Bendahara.
            {#if totalOpenBills > 0}
              Saat ini masih ada <strong class="num text-base-content">{formatRupiah(totalOpenBills)}</strong> tagihan terbuka dari peserta.
            {/if}
          </p>
        </div>

        {#if shortcuts.length > 0}
          <div class="flex flex-col gap-2 pt-1">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/65">
              Pintasan Cepat
            </span>
            <div class="flex flex-wrap gap-2">
              {#each shortcuts as s}
                <button
                  type="button"
                  class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                  onclick={() => {
                    handleClose();
                    s.onClick();
                  }}
                >
                  <Icon name={s.icon} size={14} />
                  <span>{s.label}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {:else if activeTab === 'calc'}
      <div class="flex flex-col gap-3.5">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-semibold text-base-content/80">Mode Hitung</span>
          <div role="group" aria-label="Mode kalkulator cepat" class="pt-segmented">
            <button
              type="button"
              aria-pressed={calcMode === 'equal'}
              class="pt-seg-btn text-xs"
              onclick={() => (calcMode = 'equal')}
            >
              Bagi Rata
            </button>
            <button
              type="button"
              aria-pressed={calcMode === 'flat'}
              class="pt-seg-btn text-xs"
              onclick={() => (calcMode = 'flat')}
            >
              Tarif Tetap
            </button>
          </div>
        </div>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-semibold text-base-content/80">Total Biaya (Rp)</span>
            <input
              type="text"
              inputmode="numeric"
              class="input num min-h-11 w-full rounded-xl"
              value={calcCost}
              oninput={(e) => (calcCost = applyRupiahInput(e.currentTarget))}
            />
          </label>
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-semibold text-base-content/80">Jumlah Peserta</span>
            <div class="flex items-center gap-2">
              <button
                type="button"
                class="btn btn-outline h-11 min-h-11 w-11 min-w-11 rounded-xl p-0"
                aria-label="Kurangi peserta simulasi"
                onclick={() => (calcPlayers = Math.max(2, calcPlayers - 1))}
              >
                <Icon name="minus" size={14} />
              </button>
              <input
                type="number"
                min="1"
                max="200"
                class="input num min-h-11 w-full rounded-xl text-center"
                bind:value={calcPlayers}
              />
              <button
                type="button"
                class="btn btn-outline h-11 min-h-11 w-11 min-w-11 rounded-xl p-0"
                aria-label="Tambah peserta simulasi"
                onclick={() => (calcPlayers = Math.min(200, calcPlayers + 1))}
              >
                <Icon name="plus" size={14} />
              </button>
            </div>
          </label>
        </div>

        {#if calcMode === 'equal'}
          <div class="flex flex-wrap items-center justify-between gap-2">
            <span class="text-xs font-semibold text-base-content/80">Pembulatan ke atas</span>
            <div class="flex items-center gap-1.5">
              {#each [1000, 500, 1] as unit}
                <button
                  type="button"
                  class={calcRounding === unit
                    ? 'btn btn-primary btn-sm min-h-9 rounded-lg px-3 text-xs'
                    : 'btn btn-outline btn-sm min-h-9 rounded-lg px-3 text-xs'}
                  onclick={() => (calcRounding = unit)}
                >
                  {unit === 1 ? 'Eksak Rp 1' : `Rp ${unit.toLocaleString('id-ID')}`}
                </button>
              {/each}
            </div>
          </div>
        {:else}
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-semibold text-base-content/80">Tarif Per Orang (Rp)</span>
            <input
              type="text"
              inputmode="numeric"
              class="input num min-h-11 w-full rounded-xl"
              value={calcFlatFee}
              oninput={(e) => (calcFlatFee = applyRupiahInput(e.currentTarget))}
            />
          </label>
        {/if}

        <div class="pt-specimen-strip rounded-xl border border-base-300/80 overflow-hidden" aria-live="polite">
          <div class="pt-specimen-cell">
            <span class="text-[11px] font-medium text-base-content/70">Per Orang</span>
            <strong class="num text-sm font-bold text-primary sm:text-base">
              {formatRupiah(calcResult.perPerson)}
            </strong>
          </div>
          <div class="pt-specimen-cell">
            <span class="text-[11px] font-medium text-base-content/70">Terkumpul</span>
            <strong class="num text-sm font-bold text-base-content sm:text-base">
              {formatRupiah(calcResult.collected)}
            </strong>
          </div>
          <div class="pt-specimen-cell">
            <span class="text-[11px] font-medium text-base-content/70">Selisih Kas</span>
            <strong
              class="num text-sm font-bold sm:text-base {calcResult.kasDelta < 0
                ? 'text-error'
                : 'text-success'}"
            >
              {calcResult.kasDelta > 0 ? '+' : ''}{formatRupiah(calcResult.kasDelta)}
            </strong>
          </div>
        </div>

        <p class="text-[11px] text-base-content/70">
          {calcResult.kasDelta < 0
            ? `Kekurangan ${formatRupiah(Math.abs(calcResult.kasDelta))} akan ditutup dari saldo Kas Grup.`
            : calcResult.kasDelta > 0
              ? `Kelebihan ${formatRupiah(calcResult.kasDelta)} otomatis masuk ke saldo Kas Grup.`
              : 'Pas! Total terkumpul sama persis dengan total biaya.'}
        </p>
      </div>
    {:else}
      <div class="flex flex-col gap-3">
        {#if !videoLoaded}
          <div class="flex flex-col items-center gap-3 rounded-2xl border border-base-300/80 bg-base-200/60 p-4 text-center">
            <img
              src="/media/explainer-minisoccer-v2-poster.webp"
              alt="Pratinjau Video Tutorial Mini Soccer v2"
              width="480"
              height="270"
              loading="lazy"
              decoding="async"
              class="aspect-video w-full rounded-xl border border-base-300/80 object-cover"
            />
            <div>
              <p class="font-display text-sm font-bold text-base-content">
                Tutorial Mini Soccer v2: RSVP sampai Buku Kas (1 Menit)
              </p>
              <p class="mt-1 text-xs text-base-content/70">
                Video dimuat hanya saat kamu klik tombol putar agar halaman tetap ringan.
              </p>
            </div>
            <button
              type="button"
              class="btn btn-primary min-h-11 rounded-full px-5 text-xs font-bold gap-2"
              onclick={() => {
                videoError = false;
                videoLoaded = true;
              }}
            >
              <Icon name="arrow-right" size={14} />
              <span>Putar Video Tutorial v2</span>
            </button>
          </div>
        {:else}
          <div class="overflow-hidden rounded-2xl border border-base-300 bg-neutral">
            <!-- svelte-ignore a11y_media_has_caption -->
            <video
              src="/media/explainer-minisoccer-v2.mp4?v=2"
              poster="/media/explainer-minisoccer-v2-poster.webp"
              controls
              autoplay
              playsinline
              preload="metadata"
              class="max-h-[380px] w-full object-contain bg-black"
              onerror={() => (videoError = true)}
            ></video>
          </div>
          {#if videoError}
            <p class="text-xs text-warning">
              Video sedang disiapkan atau koneksi terganggu. Coba lagi beberapa saat lagi.
            </p>
          {/if}
        {/if}
      </div>
    {/if}

    <div class="modal-action mt-1">
      <button type="button" class="btn btn-ghost min-h-11 rounded-xl px-4 text-xs font-semibold" onclick={handleClose}>
        Tutup
      </button>
    </div>
  </div>
</Modal>
