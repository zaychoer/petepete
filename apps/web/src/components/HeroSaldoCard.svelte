<script lang="ts">
  import { privacyStore } from '../lib/privacy.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    title?: string;
    subtitle?: string;
    kasBalance: number;
    treasuryBalance: number;
    totalToReimburse: number;
    onAskPiko: () => void;
    onClickKas?: () => void;
    onClickTreasury?: () => void;
    onClickReimburse?: () => void;
  }

  let {
    title = 'Total Saldo Kas Grup',
    subtitle = '',
    kasBalance,
    treasuryBalance,
    totalToReimburse,
    onAskPiko,
    onClickKas,
    onClickTreasury,
    onClickReimburse,
  }: Props = $props();
</script>

<section class="pt-hero-saldo p-5 sm:p-6" aria-label={title}>
  <div class="grid grid-cols-1 items-center gap-5 md:grid-cols-12">
    <div class="flex min-w-0 flex-col gap-4 md:col-span-8">
      <div class="flex items-start justify-between gap-3">
        <div class="min-w-0">
          <div class="flex items-center gap-2">
            <span class="text-xs font-semibold uppercase tracking-wide text-base-content/75">
              {title}
            </span>
            <button
              type="button"
              class="inline-flex h-9 w-9 items-center justify-center rounded-full bg-base-100/70 text-base-content/80 transition-colors hover:bg-base-100 hover:text-base-content"
              aria-label={privacyStore.hideAmounts ? 'Tampilkan nominal saldo' : 'Sembunyikan nominal saldo'}
              aria-pressed={privacyStore.hideAmounts}
              onclick={() => privacyStore.toggle()}
            >
              <Icon name={privacyStore.hideAmounts ? 'eye-off' : 'eye'} size={16} />
            </button>
          </div>

          {#if onClickKas}
            <button
              type="button"
              class="mt-1 text-left transition-opacity hover:opacity-80"
              onclick={onClickKas}
            >
              <p
                class="font-display num text-3xl font-extrabold tracking-tight sm:text-4xl {kasBalance < 0
                  ? 'text-error'
                  : 'text-base-content'}"
              >
                {privacyStore.format(kasBalance)}
              </p>
            </button>
          {:else}
            <p
              class="font-display num mt-1 text-3xl font-extrabold tracking-tight sm:text-4xl {kasBalance < 0
                ? 'text-error'
                : 'text-base-content'}"
            >
              {privacyStore.format(kasBalance)}
            </p>
          {/if}

          {#if subtitle}
            <p class="mt-1 text-xs text-base-content/75">{subtitle}</p>
          {/if}
        </div>
      </div>

      <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
        {#if onClickTreasury}
          <button
            type="button"
            class="pt-hero-sub flex items-center gap-3 px-3.5 py-3 text-left transition-colors hover:bg-base-100/90"
            onclick={onClickTreasury}
          >
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-secondary/12 text-secondary">
              <Icon name="wallet" size={18} />
            </span>
            <div class="min-w-0">
              <span class="block text-[11px] font-semibold text-base-content/70">Dana di Bendahara</span>
              <strong class="num block truncate text-base font-bold text-base-content">
                {privacyStore.format(treasuryBalance)}
              </strong>
            </div>
          </button>
        {:else}
          <div class="pt-hero-sub flex items-center gap-3 px-3.5 py-3">
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-secondary/12 text-secondary">
              <Icon name="wallet" size={18} />
            </span>
            <div class="min-w-0">
              <span class="block text-[11px] font-semibold text-base-content/70">Dana di Bendahara</span>
              <strong class="num block truncate text-base font-bold text-base-content">
                {privacyStore.format(treasuryBalance)}
              </strong>
            </div>
          </div>
        {/if}

        {#if onClickReimburse}
          <button
            type="button"
            class="pt-hero-sub flex items-center gap-3 px-3.5 py-3 text-left transition-colors hover:bg-base-100/90"
            onclick={onClickReimburse}
          >
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-warning/20 text-warning">
              <Icon name="coin" size={18} />
            </span>
            <div class="min-w-0">
              <span class="block text-[11px] font-semibold text-base-content/70">Perlu Diganti</span>
              <strong
                class="num block truncate text-base font-bold {totalToReimburse > 0
                  ? 'text-primary'
                  : 'text-base-content'}"
              >
                {privacyStore.format(totalToReimburse)}
              </strong>
            </div>
          </button>
        {:else}
          <div class="pt-hero-sub flex items-center gap-3 px-3.5 py-3">
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-warning/20 text-warning">
              <Icon name="coin" size={18} />
            </span>
            <div class="min-w-0">
              <span class="block text-[11px] font-semibold text-base-content/70">Perlu Diganti</span>
              <strong
                class="num block truncate text-base font-bold {totalToReimburse > 0
                  ? 'text-primary'
                  : 'text-base-content'}"
              >
                {privacyStore.format(totalToReimburse)}
              </strong>
            </div>
          </div>
        {/if}
      </div>
    </div>

    <div class="flex flex-row items-center justify-between gap-4 border-t border-base-300/50 pt-4 md:col-span-4 md:flex-col md:justify-center md:border-t-0 md:border-l md:pt-0 md:pl-5">
      <img
        src="/brand/piko.webp"
        alt="Maskot Piko"
        width="96"
        height="96"
        class="pt-piko-float h-20 w-20 shrink-0 object-contain drop-shadow-xs sm:h-24 sm:w-24"
        decoding="async"
      />
      <div class="flex flex-col items-end gap-1.5 md:items-center">
        <button
          type="button"
          class="btn btn-secondary min-h-11 rounded-full px-5 text-xs font-bold shadow-xs gap-1.5"
          onclick={onAskPiko}
        >
          <Icon name="info" size={15} />
          <span>Tanya Piko</span>
        </button>
        <span class="text-[11px] text-right text-base-content/70 md:text-center">
          Cek arti 3 saldo atau hitung cepat
        </span>
      </div>
    </div>
  </div>
</section>
