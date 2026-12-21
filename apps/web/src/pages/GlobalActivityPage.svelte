<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateTimeId,
    type ActivityPagePayload,
    type CrossGroupActivityItem,
    type DashboardPayload,
  } from '../lib/api';
  import { privacyStore } from '../lib/privacy.svelte';
  import Icon from '../components/Icon.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    dashboard: DashboardPayload | null;
    onNavigate: (path: string) => void;
  }

  let { dashboard, onNavigate }: Props = $props();

  let directionFilter = $state<'' | 'in' | 'out'>('');
  let kindFilter = $state('');
  let groupFilter = $state('');
  let items = $state<CrossGroupActivityItem[]>([]);
  let nextCursor = $state<string | null>(null);
  let loading = $state(true);
  let loadingMore = $state(false);
  let errorMsg = $state<string | null>(null);
  let page = $state(1);
  let pageSize = $state(15);

  const paged = $derived(paginateItems(items, page, pageSize));

  async function loadActivity(reset: boolean) {
    if (reset) {
      loading = true;
      errorMsg = null;
      page = 1;
    } else {
      loadingMore = true;
    }

    try {
      const params = new URLSearchParams();
      params.set('limit', '30');
      if (directionFilter) params.set('direction', directionFilter);
      if (kindFilter) params.set('kind', kindFilter);
      if (groupFilter) params.set('group_id', groupFilter);
      if (!reset && nextCursor) params.set('cursor', nextCursor);

      const res = await apiRequest<ActivityPagePayload>(`/api/activity?${params.toString()}`);
      items = reset ? res.items : [...items, ...res.items];
      nextCursor = res.next_cursor;
    } catch (err) {
      errorMsg = err instanceof ApiClientError ? err.message : 'Gagal memuat riwayat aktivitas.';
    } finally {
      loading = false;
      loadingMore = false;
    }
  }

  onMount(() => {
    void loadActivity(true);
  });
</script>

<section class="flex w-full min-w-0 flex-col gap-5 sm:gap-6">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="min-w-0">
      <h1 class="text-2xl font-bold text-base-content">Aktivitas</h1>
      <p class="mt-0.5 text-sm text-base-content/70">
        Catatan kronologis pembayaran, penerbitan tagihan, penggantian talangan, dan kas di semua grup.
      </p>
    </div>
    {#if !loading && items.length > 0}
      <span class="badge badge-neutral badge-soft badge-sm num font-semibold">
        {items.length} catatan termuat
      </span>
    {/if}
  </div>

  <!-- Filter Bar -->
  <div class="flex flex-wrap items-center gap-2.5">
    <div class="max-w-full overflow-x-auto pb-0.5">
      <div role="group" aria-label="Filter arah transaksi" class="pt-segmented">
        <button
          type="button"
          aria-pressed={directionFilter === ''}
          class="pt-seg-btn text-xs"
          onclick={() => {
            directionFilter = '';
            void loadActivity(true);
          }}
        >
          Semua
        </button>
        <button
          type="button"
          aria-pressed={directionFilter === 'in'}
          class="pt-seg-btn text-xs"
          onclick={() => {
            directionFilter = 'in';
            void loadActivity(true);
          }}
        >
          Masuk
        </button>
        <button
          type="button"
          aria-pressed={directionFilter === 'out'}
          class="pt-seg-btn text-xs"
          onclick={() => {
            directionFilter = 'out';
            void loadActivity(true);
          }}
        >
          Keluar
        </button>
      </div>
    </div>

    <select
      aria-label="Filter jenis transaksi"
      class="select select-sm min-h-11 w-full rounded-xl text-xs sm:w-48"
      bind:value={kindFilter}
      onchange={() => void loadActivity(true)}
    >
      <option value="">Semua Jenis</option>
      <option value="bill_payment">Pembayaran Tagihan</option>
      <option value="session_issue">Penerbitan Sesi</option>
      <option value="session_revision">Revisi Tagihan</option>
      <option value="reimbursement">Ganti Talangan</option>
      <option value="kas_income">Kas Masuk</option>
      <option value="kas_expense">Kas Keluar</option>
      <option value="reversal">Koreksi</option>
    </select>

    {#if (dashboard?.groups.length ?? 0) > 1}
      <select
        aria-label="Filter grup"
        class="select select-sm min-h-11 w-full rounded-xl text-xs sm:w-52"
        bind:value={groupFilter}
        onchange={() => void loadActivity(true)}
      >
        <option value="">Semua Grup</option>
        {#each dashboard?.groups ?? [] as g (g.id)}
          <option value={g.id}>{g.name}</option>
        {/each}
      </select>
    {/if}
  </div>

  {#if errorMsg}
    <div role="alert" class="alert alert-error alert-soft text-sm">
      <Icon name="alert" size={16} />
      <span>{errorMsg}</span>
    </div>
  {:else if loading}
    <div class="flex flex-col gap-2.5">
      <div class="skeleton h-16 w-full rounded-box"></div>
      <div class="skeleton h-16 w-full rounded-box"></div>
      <div class="skeleton h-16 w-full rounded-box"></div>
      <div class="skeleton h-16 w-full rounded-box"></div>
    </div>
  {:else if items.length === 0}
    <div class="pt-inset-group flex flex-col items-center gap-3 p-8 text-center">
      <img src="/brand/piko.webp" alt="Piko" width="64" height="64" class="h-16 w-16 object-contain" />
      <p class="text-sm font-semibold text-base-content">Belum ada aktivitas yang cocok</p>
      <p class="text-xs text-base-content/70">
        Ubah filter di atas atau mulai terbitkan tagihan sesi di salah satu grupmu.
      </p>
    </div>
  {:else}
    <div class="pt-inset-group overflow-hidden">
      <div class="pt-scroll-list divide-y divide-base-300/70">
        {#each paged.items as item (item.id)}
          <button
            type="button"
            class="pt-row-interactive flex w-full items-center justify-between gap-3 px-4 py-3.5 text-left sm:px-5"
            onclick={() => onNavigate(`/g/${item.group_id}?tab=ledger`)}
          >
            <div class="flex min-w-0 items-center gap-3">
              <span
                class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full {item.direction === 'in'
                  ? 'bg-success/15 text-success'
                  : item.direction === 'out'
                    ? 'bg-primary/15 text-primary'
                    : 'bg-base-300/60 text-base-content/75'}"
              >
                <Icon
                  name={item.direction === 'in'
                    ? 'arrow-down-left'
                    : item.direction === 'out'
                      ? 'arrow-up-right'
                      : 'receipt'}
                  size={17}
                />
              </span>
              <div class="min-w-0">
                <p
                  class="truncate text-xs font-semibold text-base-content sm:text-sm {item.is_reversed
                    ? 'line-through opacity-60'
                    : ''}"
                >
                  {item.summary_text}
                </p>
                <p class="mt-0.5 truncate text-[11px] text-base-content/65">
                  <span class="font-medium text-base-content/80">{item.group_name}</span>
                  · {formatDateTimeId(item.created_at)}
                  {#if item.kas_delta !== 0 && item.kind !== 'kas_income' && item.kind !== 'kas_expense'}
                    · Kas {item.kas_delta > 0 ? '+' : ''}{privacyStore.format(item.kas_delta)}
                  {/if}
                </p>
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-2">
              <span
                class="num whitespace-nowrap text-xs font-bold sm:text-sm {item.direction === 'in'
                  ? 'text-success'
                  : item.direction === 'out'
                    ? 'text-primary'
                    : 'text-base-content'}"
              >
                {#if item.direction === 'in'}+{:else if item.direction === 'out'}-{/if}{privacyStore.format(item.amount_display)}
              </span>
              <Icon name="arrow-right" size={14} class="text-base-content/40 hidden sm:inline" />
            </div>
          </button>
        {/each}
      </div>

      <PaginationBar
        totalItems={items.length}
        bind:page
        bind:pageSize
        itemLabel="aktivitas"
      />
      {#if nextCursor}
        <div class="border-t border-base-300/70 px-4 py-3 flex justify-center">
          <button
            type="button"
            class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
            disabled={loadingMore}
            onclick={() => void loadActivity(false)}
          >
            {loadingMore ? 'Memuat…' : 'Muat lebih banyak'}
          </button>
        </div>
      {/if}
    </div>
  {/if}
</section>
