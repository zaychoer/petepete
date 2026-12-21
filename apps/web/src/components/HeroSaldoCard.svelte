<script lang="ts">
  import { privacyStore } from '../lib/privacy.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    title?: string;
    subtitle?: string;
    kasBalance: number;
    treasuryBalance: number;
    totalToReimburse: number;
    totalOpenBills?: number;
    openBillsCount?: number;
    onAskPiko: () => void;
    onClickKas?: () => void;
    onClickTreasury?: () => void;
    onClickReimburse?: () => void;
    onClickOpenBills?: () => void;
  }

  let {
    title = 'Total Saldo Kas Grup',
    subtitle = '',
    kasBalance,
    treasuryBalance,
    totalToReimburse,
    totalOpenBills,
    openBillsCount = 0,
    onAskPiko,
    onClickKas,
    onClickTreasury,
    onClickReimburse,
    onClickOpenBills,
  }: Props = $props();

  const showOpenBills = $derived(totalOpenBills !== undefined);
</script>

<section class="pt-hero-saldo" aria-label={title}>
  <!-- Top Primary Balance + Piko Trigger -->
  <div class="flex flex-col gap-5 p-5 sm:flex-row sm:items-center sm:justify-between sm:px-6 sm:py-5">
    <div class="min-w-0">
      <div class="flex items-center gap-1.5">
        <span class="pt-hero-sub text-xs font-semibold uppercase tracking-wide">
          {title}
        </span>
        <button
          type="button"
          class="inline-flex h-11 w-11 min-h-11 min-w-11 items-center justify-center rounded-full bg-base-100/70 text-base-content/80 transition-colors hover:bg-base-100 hover:text-base-content"
          aria-label={privacyStore.hideAmounts ? 'Tampilkan nominal saldo' : 'Sembunyikan nominal saldo'}
          aria-pressed={privacyStore.hideAmounts}
          onclick={() => privacyStore.toggle()}
        >
          <Icon name={privacyStore.hideAmounts ? 'eye-off' : 'eye'} size={17} />
        </button>
      </div>

      {#if onClickKas}
        <button
          type="button"
          class="inline-flex min-h-11 items-center text-left transition-opacity hover:opacity-80"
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
          class="font-display num mt-0.5 text-3xl font-extrabold tracking-tight sm:text-4xl {kasBalance < 0
            ? 'text-error'
            : 'text-base-content'}"
        >
          {privacyStore.format(kasBalance)}
        </p>
      {/if}

      {#if subtitle}
        <p class="pt-hero-sub mt-0.5 text-xs font-medium">{subtitle}</p>
      {/if}
    </div>

    <div class="flex shrink-0 items-center justify-between gap-4 border-t border-base-content/10 pt-3.5 sm:justify-end sm:border-t-0 sm:pt-0">
      <img
        src="/brand/piko.webp"
        alt="Maskot Piko"
        width="80"
        height="80"
        class="h-16 w-16 shrink-0 object-contain drop-shadow-xs sm:h-20 sm:w-20"
        decoding="async"
      />
      <button
        type="button"
        class="btn btn-secondary min-h-11 rounded-full px-5 text-xs font-bold gap-1.5"
        onclick={onAskPiko}
      >
        <Icon name="info" size={15} />
        <span>Tanya Piko</span>
      </button>
    </div>
  </div>

  <!-- Flush Hairline-Divided Metric Strip (Zero Nested Cards) -->
  <div
    class="pt-hero-strip grid grid-cols-1 divide-y divide-base-content/10 {showOpenBills
      ? 'md:grid-cols-3 md:divide-x md:divide-y-0'
      : 'sm:grid-cols-2 sm:divide-x sm:divide-y-0'}"
  >
    {#if onClickTreasury}
      <button
        type="button"
        class="flex min-h-16 items-center gap-3 px-5 py-3.5 text-left transition-colors hover:bg-base-100/45 sm:px-6"
        onclick={onClickTreasury}
      >
        <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-secondary/12 text-secondary">
          <Icon name="wallet" size={18} />
        </span>
        <div class="min-w-0">
          <span class="block text-[11px] font-semibold text-base-content/70">Dana di Bendahara</span>
          <strong class="num block whitespace-nowrap text-base font-bold text-base-content">
            {privacyStore.format(treasuryBalance)}
          </strong>
        </div>
      </button>
    {:else}
      <div class="flex min-h-16 items-center gap-3 px-5 py-3.5 sm:px-6">
        <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-secondary/12 text-secondary">
          <Icon name="wallet" size={18} />
        </span>
        <div class="min-w-0">
          <span class="block text-[11px] font-semibold text-base-content/70">Dana di Bendahara</span>
          <strong class="num block whitespace-nowrap text-base font-bold text-base-content">
            {privacyStore.format(treasuryBalance)}
          </strong>
        </div>
      </div>
    {/if}

    {#if onClickReimburse}
      <button
        type="button"
        class="flex min-h-16 items-center gap-3 px-5 py-3.5 text-left transition-colors hover:bg-base-100/45 sm:px-6"
        onclick={onClickReimburse}
      >
        <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-warning/20 text-warning">
          <Icon name="coin" size={18} />
        </span>
        <div class="min-w-0">
          <span class="block text-[11px] font-semibold text-base-content/70">Perlu Diganti</span>
          <strong
            class="num block whitespace-nowrap text-base font-bold {totalToReimburse > 0
              ? 'text-primary'
              : 'text-base-content'}"
          >
            {privacyStore.format(totalToReimburse)}
          </strong>
        </div>
      </button>
    {:else}
      <div class="flex min-h-16 items-center gap-3 px-5 py-3.5 sm:px-6">
        <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-warning/20 text-warning">
          <Icon name="coin" size={18} />
        </span>
        <div class="min-w-0">
          <span class="block text-[11px] font-semibold text-base-content/70">Perlu Diganti</span>
          <strong
            class="num block whitespace-nowrap text-base font-bold {totalToReimburse > 0
              ? 'text-primary'
              : 'text-base-content'}"
          >
            {privacyStore.format(totalToReimburse)}
          </strong>
        </div>
      </div>
    {/if}

    {#if showOpenBills}
      {#if onClickOpenBills}
        <button
          type="button"
          class="flex min-h-16 items-center gap-3 px-5 py-3.5 text-left transition-colors hover:bg-base-100/45 sm:px-6"
          onclick={onClickOpenBills}
        >
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-info/15 text-info">
            <Icon name="clock" size={18} />
          </span>
          <div class="min-w-0">
            <span class="block text-[11px] font-semibold text-base-content/70">
              Tagihan Terbuka{openBillsCount > 0 ? ` (${openBillsCount})` : ''}
            </span>
            <strong
              class="num block whitespace-nowrap text-base font-bold {(totalOpenBills ?? 0) > 0
                ? 'text-warning'
                : 'text-base-content'}"
            >
              {privacyStore.format(totalOpenBills ?? 0)}
            </strong>
          </div>
        </button>
      {:else}
        <div class="flex min-h-16 items-center gap-3 px-5 py-3.5 sm:px-6">
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-info/15 text-info">
            <Icon name="clock" size={18} />
          </span>
          <div class="min-w-0">
            <span class="block text-[11px] font-semibold text-base-content/70">
              Tagihan Terbuka{openBillsCount > 0 ? ` (${openBillsCount})` : ''}
            </span>
            <strong
              class="num block whitespace-nowrap text-base font-bold {(totalOpenBills ?? 0) > 0
                ? 'text-warning'
                : 'text-base-content'}"
            >
              {privacyStore.format(totalOpenBills ?? 0)}
            </strong>
          </div>
        </div>
      {/if}
    {/if}
  </div>
</section>
