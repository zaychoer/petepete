<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    applyRupiahInput,
    formatDateTimeId,
    newIdempotencyKey,
    parseRupiahInput,
    type ActivityPagePayload,
    type CrossGroupActivityItem,
    type DashboardPayload,
  } from '../lib/api';
  import { privacyStore } from '../lib/privacy.svelte';
  import GroupCategoryIcon from '../components/GroupCategoryIcon.svelte';
  import HeroSaldoCard from '../components/HeroSaldoCard.svelte';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import TanyaPikoModal from '../components/TanyaPikoModal.svelte';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    dashboard: DashboardPayload | null;
    onRefresh: () => Promise<void>;
    onNavigate: (path: string) => void;
    onNotify: (msg: string) => void;
  }

  let { dashboard, onRefresh, onNavigate, onNotify }: Props = $props();

  const activeGroups = $derived(
    (dashboard?.groups ?? []).filter((g) => g.status === 'active'),
  );

  let showPiko = $state(false);

  // Modal Catat Kas Cepat (Masuk / Keluar)
  let showKasModal = $state(false);
  let kasMode = $state<'income' | 'expense'>('income');
  let kasGroupId = $state('');
  let kasAmount = $state('');
  let kasReason = $state('');
  let kasDate = $state('');
  let kasSaving = $state(false);
  let kasErr = $state<string | null>(null);

  // Modal Pilih Grup untuk Input Tabel Kas (Google Sheet)
  let showSheetPicker = $state(false);

  // Riwayat arus kas lintas grup
  let directionFilter = $state<'' | 'in' | 'out'>('');
  let groupFilter = $state('');
  let items = $state<CrossGroupActivityItem[]>([]);
  let nextCursor = $state<string | null>(null);
  let loadingFeed = $state(true);
  let loadingMore = $state(false);
  let feedErr = $state<string | null>(null);
  let page = $state(1);
  let pageSize = $state(10);

  const pagedItems = $derived(paginateItems(items, page, pageSize));

  function openQuickKas(mode: 'income' | 'expense') {
    if (activeGroups.length === 0) {
      onNotify('Buat grup aktif terlebih dahulu untuk mencatat kas.');
      return;
    }
    kasMode = mode;
    kasGroupId = activeGroups[0]?.id ?? '';
    kasAmount = '';
    kasReason = '';
    kasDate = '';
    kasErr = null;
    showKasModal = true;
  }

  function handleOpenSheet() {
    if (activeGroups.length === 0) {
      onNotify('Buat grup aktif terlebih dahulu untuk membuka Tabel Kas.');
      return;
    }
    if (activeGroups.length === 1) {
      onNavigate(`/g/${activeGroups[0].id}?tab=ledger&sheet=1`);
      return;
    }
    showSheetPicker = true;
  }

  async function submitQuickKas(e: Event) {
    e.preventDefault();
    kasErr = null;
    const amount = parseRupiahInput(kasAmount) ?? 0;
    if (!kasGroupId) {
      kasErr = 'Pilih grup tujuan terlebih dahulu.';
      return;
    }
    if (amount <= 0) {
      kasErr = 'Nominal kas harus lebih besar dari Rp 0.';
      return;
    }
    if (!kasReason.trim()) {
      kasErr = 'Keterangan kas wajib diisi.';
      return;
    }

    kasSaving = true;
    try {
      const endpoint =
        kasMode === 'income'
          ? `/api/groups/${kasGroupId}/kas-incomes`
          : `/api/groups/${kasGroupId}/kas-expenses`;
      await apiRequest(endpoint, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          amount,
          reason: kasReason.trim(),
          entry_date: kasDate.trim() || null,
        }),
      });
      showKasModal = false;
      onNotify(
        kasMode === 'income'
          ? 'Pemasukan kas berhasil dicatat.'
          : 'Pengeluaran kas berhasil dicatat.',
      );
      await Promise.all([onRefresh(), loadFeed(true)]);
    } catch (err) {
      kasErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat transaksi kas.';
    } finally {
      kasSaving = false;
    }
  }

  async function loadFeed(reset: boolean) {
    if (reset) {
      loadingFeed = true;
      feedErr = null;
      page = 1;
    } else {
      loadingMore = true;
    }
    try {
      const params = new URLSearchParams();
      params.set('limit', '30');
      if (directionFilter) params.set('direction', directionFilter);
      if (groupFilter) params.set('group_id', groupFilter);
      if (!reset && nextCursor) params.set('cursor', nextCursor);

      const res = await apiRequest<ActivityPagePayload>(`/api/activity?${params.toString()}`);
      items = reset ? res.items : [...items, ...res.items];
      nextCursor = res.next_cursor;
    } catch (err) {
      feedErr = err instanceof ApiClientError ? err.message : 'Gagal memuat riwayat kas.';
    } finally {
      loadingFeed = false;
      loadingMore = false;
    }
  }

  onMount(() => {
    void loadFeed(true);
  });
</script>

<section class="flex w-full min-w-0 flex-col gap-5 sm:gap-6">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="min-w-0">
      <h1 class="text-2xl font-bold text-base-content">Buku Kas</h1>
      <p class="mt-0.5 text-sm text-base-content/70">
        Pantau saldo kas, dana bendahara, dan hak penalang di seluruh grup aktif.
      </p>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
        onclick={handleOpenSheet}
      >
        <Icon name="receipt" size={15} />
        <span>Input Tabel Kas (Sheet)</span>
      </button>
      <button
        type="button"
        class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
        onclick={() => openQuickKas('income')}
      >
        <Icon name="plus" size={15} />
        <span>Catat Kas</span>
      </button>
    </div>
  </div>

  <HeroSaldoCard
    title="Total Saldo Kas Grup Aktif"
    subtitle={`${dashboard?.totals.active_groups_count ?? 0} grup aktif`}
    kasBalance={dashboard?.totals.kas_balance ?? 0}
    treasuryBalance={dashboard?.totals.treasury_balance ?? 0}
    totalToReimburse={dashboard?.totals.total_to_reimburse ?? 0}
    totalOpenBills={dashboard?.totals.total_open_bills ?? 0}
    openBillsCount={dashboard?.totals.open_bills_count ?? 0}
    onAskPiko={() => (showPiko = true)}
    onClickKas={() => openQuickKas('income')}
  />

  <!-- Ringkasan Kas Per Grup -->
  <div class="flex flex-col gap-3">
    <div class="flex items-center justify-between gap-2">
      <h2 class="text-base font-bold text-base-content">Posisi Kas per Grup ({activeGroups.length})</h2>
    </div>

    {#if activeGroups.length === 0}
      <div class="pt-inset-group flex flex-col items-center gap-3 p-6 text-center">
        <img src="/brand/piko.webp" alt="Piko" width="64" height="64" class="h-16 w-16 object-contain" />
        <p class="text-sm font-semibold text-base-content">Belum ada grup aktif</p>
        <p class="text-xs text-base-content/70">
          Buat grup terlebih dahulu di Beranda untuk mulai mencatat buku kas.
        </p>
        <button
          type="button"
          class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold"
          onclick={() => onNavigate('/')}
        >
          Ke Beranda
        </button>
      </div>
    {:else}
      <div class="pt-inset-group divide-y divide-base-300/70 overflow-hidden">
        {#each activeGroups as g (g.id)}
          <button
            type="button"
            class="pt-row-interactive flex w-full flex-col gap-3 px-4 py-4 text-left sm:flex-row sm:items-center sm:justify-between sm:px-5"
            onclick={() => onNavigate(`/g/${g.id}?tab=ledger`)}
          >
            <div class="flex min-w-0 items-center gap-3">
              <GroupCategoryIcon template={g.template} />
              <div class="min-w-0">
                <p class="font-display truncate text-sm font-bold text-base-content sm:text-base">{g.name}</p>
                <p class="mt-0.5 text-xs text-base-content/70">
                  Bendahara: <span class="num whitespace-nowrap font-semibold text-base-content">{privacyStore.format(g.treasury_balance)}</span>
                  {' · '}Perlu Diganti: <span class="num whitespace-nowrap font-semibold {g.total_to_reimburse > 0 ? 'text-info' : 'text-base-content/75'}">{privacyStore.format(g.total_to_reimburse)}</span>
                </p>
              </div>
            </div>
            <div class="flex items-center justify-between gap-3 sm:justify-end">
              <div class="text-left sm:text-right">
                <span class="block text-[11px] font-medium text-base-content/65">Kas Grup</span>
                <strong class="num whitespace-nowrap text-sm font-bold {g.kas_balance < 0 ? 'text-error' : 'text-success'}">
                  {privacyStore.format(g.kas_balance)}
                </strong>
              </div>
              <Icon name="arrow-right" size={16} class="text-base-content/45 shrink-0" />
            </div>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <!-- Mutasi Kas & Pembayaran Lintas Grup -->
  <div class="flex flex-col gap-3">
    <div class="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
      <h2 class="text-base font-bold text-base-content">Mutasi Lintas Grup</h2>
      <div class="flex flex-wrap items-center gap-2">
        <div class="max-w-full overflow-x-auto pb-0.5">
          <div role="group" aria-label="Filter arus kas" class="pt-segmented">
            <button
              type="button"
              aria-pressed={directionFilter === ''}
              class="pt-seg-btn text-xs"
              onclick={() => {
                directionFilter = '';
                void loadFeed(true);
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
                void loadFeed(true);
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
                void loadFeed(true);
              }}
            >
              Keluar
            </button>
          </div>
        </div>

        {#if activeGroups.length > 1}
          <select
            aria-label="Filter grup"
            class="select select-sm min-h-11 w-full rounded-xl text-xs sm:w-52"
            bind:value={groupFilter}
            onchange={() => void loadFeed(true)}
          >
            <option value="">Semua Grup</option>
            {#each activeGroups as g (g.id)}
              <option value={g.id}>{g.name}</option>
            {/each}
          </select>
        {/if}
      </div>
    </div>

    {#if feedErr}
      <div role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} />
        <span>{feedErr}</span>
      </div>
    {:else if loadingFeed}
      <div class="flex flex-col gap-2.5">
        <div class="skeleton h-16 w-full rounded-box"></div>
        <div class="skeleton h-16 w-full rounded-box"></div>
        <div class="skeleton h-16 w-full rounded-box"></div>
      </div>
    {:else if items.length === 0}
      <div class="pt-inset-group p-6 text-center text-xs text-base-content/70">
        Belum ada catatan mutasi kas untuk filter ini.
      </div>
    {:else}
      <div class="pt-inset-group overflow-hidden">
        <div class="pt-scroll-list divide-y divide-base-300/70">
          {#each pagedItems.items as item (item.id)}
            <button
              type="button"
              class="pt-row-interactive flex w-full items-center justify-between gap-3 px-4 py-3.5 text-left sm:px-5"
              onclick={() => onNavigate(`/g/${item.group_id}?tab=ledger`)}
            >
              <div class="flex min-w-0 items-center gap-3">
                <span
                  class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full {item.direction === 'in'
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
                    size={16}
                  />
                </span>
                <div class="min-w-0">
                  <p class="truncate text-xs font-semibold text-base-content sm:text-sm {item.is_reversed ? 'line-through opacity-60' : ''}">
                    {item.summary_text}
                  </p>
                  <p class="mt-0.5 truncate text-[11px] text-base-content/65">
                    {item.group_name} · {formatDateTimeId(item.created_at)}
                    {#if item.is_reversed}
                      · Dikoreksi
                    {/if}
                  </p>
                </div>
              </div>
              <span
                class="num shrink-0 whitespace-nowrap text-xs font-bold sm:text-sm {item.direction === 'in'
                  ? 'text-success'
                  : item.direction === 'out'
                    ? 'text-primary'
                    : 'text-base-content'}"
              >
                {#if item.direction === 'in'}+{:else if item.direction === 'out'}-{/if}{privacyStore.format(item.amount_display)}
              </span>
            </button>
          {/each}
        </div>
        <PaginationBar
          totalItems={items.length}
          bind:page
          bind:pageSize
          itemLabel="transaksi"
        />
        {#if nextCursor}
          <div class="border-t border-base-300/70 px-4 py-3 flex justify-center">
            <button
              type="button"
              class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
              disabled={loadingMore}
              onclick={() => void loadFeed(false)}
            >
              {loadingMore ? 'Memuat…' : 'Muat transaksi lebih lama'}
            </button>
          </div>
        {/if}
      </div>
    {/if}
  </div>
</section>

<!-- Modal Catat Kas Masuk / Keluar -->
<Modal open={showKasModal} label="Catat transaksi kas" onClose={() => (showKasModal = false)}>
  <form class="flex flex-col gap-4" onsubmit={submitQuickKas} novalidate>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="font-display text-base font-bold text-base-content">Catat Transaksi Kas</h2>
      <div role="group" aria-label="Jenis mutasi kas" class="pt-segmented">
        <button
          type="button"
          aria-pressed={kasMode === 'income'}
          class="pt-seg-btn text-xs"
          onclick={() => (kasMode = 'income')}
        >
          Kas Masuk
        </button>
        <button
          type="button"
          aria-pressed={kasMode === 'expense'}
          class="pt-seg-btn text-xs"
          onclick={() => (kasMode = 'expense')}
        >
          Kas Keluar
        </button>
      </div>
    </div>

    <label class="flex flex-col gap-1.5 text-xs">
      <span class="font-semibold text-base-content/85">Pilih Grup</span>
      <select class="select min-h-11 w-full rounded-xl" bind:value={kasGroupId} required>
        {#each activeGroups as g (g.id)}
          <option value={g.id}>{g.name}</option>
        {/each}
      </select>
    </label>

    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Nominal (Rp)</span>
        <input
          type="text"
          inputmode="numeric"
          autocomplete="off"
          class="input num min-h-11 w-full rounded-xl"
          placeholder="Mis. 150.000"
          value={kasAmount}
          oninput={(e) => (kasAmount = applyRupiahInput(e.currentTarget))}
          required
        />
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Tanggal (opsional)</span>
        <input type="date" class="input min-h-11 w-full rounded-xl" bind:value={kasDate} />
      </label>
    </div>

    <label class="flex flex-col gap-1.5 text-xs">
      <span class="font-semibold text-base-content/85">Keterangan</span>
      <input
        type="text"
        class="input min-h-11 w-full rounded-xl"
        placeholder={kasMode === 'income' ? 'Mis. Saldo awal kas dari Google Sheet' : 'Mis. Beli bola baru'}
        bind:value={kasReason}
        maxlength="120"
        required
      />
    </label>

    {#if kasErr}
      <div role="alert" class="alert alert-error alert-soft text-xs">
        <Icon name="alert" size={15} />
        <span>{kasErr}</span>
      </div>
    {/if}

    <div class="modal-action mt-1">
      <button
        type="button"
        class="btn btn-ghost min-h-11 rounded-xl"
        disabled={kasSaving}
        onclick={() => (showKasModal = false)}
      >
        Batal
      </button>
      <button
        type="submit"
        class="btn btn-primary min-h-11 rounded-xl px-5 font-semibold"
        disabled={kasSaving}
      >
        {kasSaving ? 'Menyimpan…' : 'Simpan ke Buku Kas'}
      </button>
    </div>
  </form>
</Modal>

<!-- Modal Pilih Grup untuk Input Tabel Kas (Sheet) -->
<Modal open={showSheetPicker} label="Pilih grup untuk Tabel Kas" onClose={() => (showSheetPicker = false)}>
  <div class="flex flex-col gap-3">
    <h2 class="font-display text-base font-bold text-base-content">Pilih Grup untuk Input Tabel Kas</h2>
    <p class="text-xs text-base-content/70">
      Buka mode impor massal bergaya Google Sheet langsung di Buku Kas grup pilihanmu.
    </p>
    <div class="divide-y divide-base-300/70 border-y border-base-300/70 -mx-1">
      {#each activeGroups as g (g.id)}
        <button
          type="button"
          class="pt-row-interactive flex min-h-12 w-full items-center justify-between gap-3 px-2 py-3 text-left"
          onclick={() => {
            showSheetPicker = false;
            onNavigate(`/g/${g.id}?tab=ledger&sheet=1`);
          }}
        >
          <div class="flex min-w-0 items-center gap-3">
            <GroupCategoryIcon template={g.template} size="sm" />
            <span class="truncate text-sm font-semibold text-base-content">{g.name}</span>
          </div>
          <Icon name="arrow-right" size={15} class="text-primary shrink-0" />
        </button>
      {/each}
    </div>
    <div class="modal-action mt-1">
      <button type="button" class="btn btn-ghost min-h-11 rounded-xl" onclick={() => (showSheetPicker = false)}>
        Tutup
      </button>
    </div>
  </div>
</Modal>

<TanyaPikoModal
  open={showPiko}
  onClose={() => (showPiko = false)}
  contextLabel="Buku Kas Lintas Grup"
  kasBalance={dashboard?.totals.kas_balance ?? 0}
  treasuryBalance={dashboard?.totals.treasury_balance ?? 0}
  totalToReimburse={dashboard?.totals.total_to_reimburse ?? 0}
  totalOpenBills={dashboard?.totals.total_open_bills ?? 0}
  shortcuts={[
    { label: 'Catat Kas Masuk', icon: 'plus', onClick: () => openQuickKas('income') },
    { label: 'Input Tabel Kas', icon: 'receipt', onClick: handleOpenSheet },
  ]}
/>
