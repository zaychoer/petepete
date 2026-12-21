<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateId,
    formatDateTimeId,
    formatRupiah,
    type LedgerTxnItem,
    type PublicSharePayload,
    type PublicShareSession,
  } from '../lib/api';
  import { buildWaUrl } from '../lib/whatsapp';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';
  import Toast from '../components/Toast.svelte';
  import { drawerReveal } from '../lib/motion';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    shareToken: string;
    onNavigate: (path: string) => void;
  }
  let { shareToken, onNavigate }: Props = $props();

  type ShareTab = 'sessions' | 'balances' | 'ledger';
  const TAB_ORDER: ShareTab[] = ['sessions', 'balances', 'ledger'];

  const SESSION_STATUS_LABELS: Record<PublicShareSession['status'], string> = {
    draft: 'Draf',
    billed: 'Ditagih',
    settled: 'Selesai',
  };

  const LEDGER_KIND_BADGE: Record<LedgerTxnItem['kind'], { label: string; cls: string }> = {
    session_issue: { label: 'Terbit Tagihan', cls: 'badge-primary badge-soft' },
    session_revision: { label: 'Revisi Tagihan', cls: 'badge-secondary badge-soft' },
    bill_payment: { label: 'Pembayaran', cls: 'badge-success badge-soft' },
    reimbursement: { label: 'Penggantian', cls: 'badge-info badge-soft' },
    kas_income: { label: 'Pemasukan Kas', cls: 'badge-success badge-soft' },
    kas_expense: { label: 'Pengeluaran Kas', cls: 'badge-warning badge-soft' },
    reversal: { label: 'Koreksi', cls: 'badge-error badge-soft' },
  };

  function readInitialTab(): ShareTab {
    if (typeof window === 'undefined') return 'sessions';
    const q = new URLSearchParams(window.location.search).get('tab');
    return TAB_ORDER.includes(q as ShareTab) ? (q as ShareTab) : 'sessions';
  }

  function formatSessionDateRange(startsAt: string, endsAt: string | null): string {
    const startStr = formatDateId(startsAt);
    if (!endsAt) return startStr;
    const endStr = formatDateId(endsAt);
    return endStr !== startStr ? `${startStr} - ${endStr}` : startStr;
  }

  function cleanAccountNumber(num: string): string {
    const digits = num.replace(/\D/g, '');
    return digits || num.trim();
  }

  let loading = $state(true);
  let refreshing = $state(false);
  let error = $state<string | null>(null);
  let data = $state<PublicSharePayload | null>(null);
  let tab = $state<ShareTab>(readInitialTab());
  let selectedSessionId = $state<string | null>(null);
  let billSearch = $state('');
  let billFilter = $state<'all' | 'unpaid'>('all');
  let copiedKey = $state<string | null>(null);
  let copyError = $state<string | null>(null);
  let toastText = $state<string | null>(null);
  let showSessionRevisions = $state(false);

  let copiedTimer: ReturnType<typeof setTimeout> | null = null;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let lastFetchedAt = 0;
  const previousTitle = typeof document !== 'undefined' ? document.title : 'Ringkasan Grup & Kas : Petepete';

  type ShareBill = PublicShareSession['bills'][number];
  let drilldownBill = $state<{ session: PublicShareSession; bill: ShareBill } | null>(null);
  let shareBillsPage = $state(1);
  let shareBillsPageSize = $state(10);
  let shareLedgerPage = $state(1);
  let shareLedgerPageSize = $state(10);

  function showToast(msg: string) {
    if (toastTimer) clearTimeout(toastTimer);
    toastText = msg;
    toastTimer = setTimeout(() => {
      if (toastText === msg) toastText = null;
    }, 2400);
  }

  function switchTab(next: ShareTab) {
    tab = next;
    if (typeof window !== 'undefined') {
      const url = new URL(window.location.href);
      url.searchParams.set('tab', next);
      window.history.replaceState(window.history.state, '', `${url.pathname}${url.search}`);
    }
  }

  function handleTabKeydown(e: KeyboardEvent, idx: number) {
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % TAB_ORDER.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + TAB_ORDER.length) % TAB_ORDER.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = TAB_ORDER.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    const nextTab = TAB_ORDER[nextIdx];
    switchTab(nextTab);
    document.getElementById(`ps-tab-${nextTab}`)?.focus();
  }

  async function loadShare(silent = false) {
    const reqToken = shareToken;
    if (!silent) {
      loading = !data;
    } else {
      refreshing = true;
    }
    error = null;
    try {
      const res = await apiRequest<PublicSharePayload>(`/api/public/share/${reqToken}`);
      if (reqToken !== shareToken) return;
      data = res;
      lastFetchedAt = Date.now();
      if (res.sessions.length > 0) {
        const stillExists = selectedSessionId && res.sessions.some((s) => s.id === selectedSessionId);
        if (!stillExists) {
          selectedSessionId = res.sessions[0].id;
        }
      } else {
        selectedSessionId = null;
      }
      if (typeof document !== 'undefined') {
        document.title = `${res.group.name} : Petepete`;
      }
    } catch (err) {
      if (reqToken !== shareToken) return;
      if (!silent || !data) {
        error = err instanceof ApiClientError ? err.message : 'Tautan berbagi grup tidak dapat dimuat.';
      }
    } finally {
      if (reqToken === shareToken) {
        loading = false;
        refreshing = false;
      }
    }
  }

  // Reaktif terhadap perubahan shareToken pada navigasi SPA
  $effect(() => {
    const currentToken = shareToken;
    if (currentToken) {
      untrack(() => {
        data = null;
        selectedSessionId = null;
        drilldownBill = null;
        billSearch = '';
        billFilter = 'all';
        copyError = null;
        copiedKey = null;
        loading = true;
        void loadShare(false);
      });
    }
  });

  // Segarkan otomatis saat anggota kembali dari aplikasi m-banking/WA
  $effect(() => {
    if (typeof document === 'undefined') return;
    const onVisible = () => {
      if (document.visibilityState === 'visible' && data && Date.now() - lastFetchedAt > 5000) {
        void loadShare(true);
      }
    };
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      document.removeEventListener('visibilitychange', onVisible);
    };
  });

  onDestroy(() => {
    if (copiedTimer) clearTimeout(copiedTimer);
    if (toastTimer) clearTimeout(toastTimer);
    if (typeof document !== 'undefined') {
      document.title = previousTitle;
    }
  });

  async function copyText(key: string, rawValue: string, successLabel: string) {
    copyError = null;
    let copied = false;

    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(rawValue);
        copied = true;
      } catch {
        copied = false;
      }
    }

    if (!copied && typeof document !== 'undefined') {
      try {
        const ta = document.createElement('textarea');
        ta.value = rawValue;
        ta.setAttribute('readonly', '');
        ta.style.position = 'fixed';
        ta.style.top = '-9999px';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        ta.setSelectionRange(0, rawValue.length);
        copied = document.execCommand('copy');
        document.body.removeChild(ta);
      } catch {
        copied = false;
      }
    }

    if (copied) {
      copiedKey = key;
      showToast(successLabel);
      if (copiedTimer) clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => {
        if (copiedKey === key) copiedKey = null;
      }, 2200);
    } else {
      copiedKey = null;
      copyError = 'Gagal menyalin otomatis di browser ini. Tahan teks nomor atau nominal di atas untuk salin manual.';
    }
  }

  function jumpToMemberBills(displayName: string) {
    if (!data) return;
    // Pilih sesi terbaru yang memiliki tagihan terbuka untuk anggota ini bila ada
    const openMatch = data.sessions.find((s) =>
      s.bills.some(
        (b) =>
          b.display_name.toLowerCase() === displayName.toLowerCase() &&
          (b.status === 'unpaid' || b.status === 'partial'),
      ),
    );
    if (openMatch) {
      selectedSessionId = openMatch.id;
    }
    billSearch = displayName;
    billFilter = 'all';
    switchTab('sessions');
  }

  const activeSession = $derived(
    data?.sessions.find((s) => s.id === selectedSessionId) ?? data?.sessions[0] ?? null,
  );

  // Urutkan tagihan: belum lunas & cicilan paling atas, lalu lunas, lalu dibatalkan (void)
  const sortedActiveSessionBills = $derived.by(() => {
    if (!activeSession) return [];
    const rank: Record<ShareBill['status'], number> = {
      unpaid: 0,
      partial: 1,
      paid: 2,
      void: 3,
    };
    return [...activeSession.bills].sort((a, b) => rank[a.status] - rank[b.status]);
  });

  const activeNonVoidBillsCount = $derived(
    activeSession ? activeSession.bills.filter((b) => b.status !== 'void').length : 0,
  );
  const activeOpenBillsCount = $derived(
    activeSession
      ? activeSession.bills.filter((b) => b.status === 'unpaid' || b.status === 'partial').length
      : 0,
  );

  const filteredSessionBills = $derived.by(() => {
    const q = billSearch.trim().toLowerCase();
    return sortedActiveSessionBills.filter((b) => {
      if (billFilter === 'unpaid' && b.status !== 'unpaid' && b.status !== 'partial') {
        return false;
      }
      if (q && !b.display_name.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  });

  const creditMembers = $derived((data?.balances.members ?? []).filter((m) => m.balance > 0));
  const owedMembers = $derived((data?.balances.members ?? []).filter((m) => m.balance < 0));
</script>

<section class="mx-auto flex w-full min-w-0 max-w-3xl flex-col gap-4 py-2 sm:py-4">
  {#if loading}
    <div
      class="flex w-full flex-col gap-4"
      role="status"
      aria-busy="true"
      aria-label="Memuat ringkasan grup"
    >
      <div class="skeleton h-24 w-full rounded-box"></div>
      <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="skeleton h-20 w-full rounded-box"></div>
      </div>
      <div class="skeleton h-12 w-full rounded-box"></div>
      <div class="skeleton h-52 w-full rounded-box"></div>
    </div>
  {:else if error || !data}
    <div role="alert" class="pt-inset-group p-5 flex flex-col gap-4">
      <div class="flex items-start gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-error/12 text-error">
          <Icon name="alert" size={20} />
        </div>
        <div class="min-w-0 flex-1">
          <h1 class="font-display text-lg font-bold text-base-content">Tautan grup tidak dapat dimuat</h1>
          <p class="mt-1 text-sm text-base-content/75">
            {error ?? 'Tautan berbagi grup tidak ditemukan atau sudah diperbarui oleh Host.'}
          </p>
          <p class="mt-1.5 text-xs text-base-content/70">
            Periksa koneksi internetmu, atau minta tautan terbaru di grup WhatsApp.
          </p>
        </div>
      </div>
      <div class="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl px-4 text-xs font-semibold sm:w-auto"
          onclick={() => onNavigate('/')}
        >
          Ke Beranda
        </button>
        <button
          type="button"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold gap-1.5 sm:w-auto"
          onclick={() => loadShare(false)}
        >
          <Icon name="refresh" size={14} />
          <span>Coba Lagi</span>
        </button>
      </div>
    </div>
  {:else}
    <!-- Header Grup + Strip 4-Angka Buku Kas (Apple Inset Surface, Hemat Scroll HP) -->
    <div class="pt-inset-group overflow-hidden">
      <div class="px-5 py-4 flex flex-wrap items-start justify-between gap-2">
        <div class="min-w-0 flex-1">
          <h1 class="text-2xl font-bold text-base-content">{data.group.name}</h1>
          <p class="mt-1 text-xs text-base-content/70">
            Transparansi patungan &amp; buku kas · Pembulatan
            <span class="num whitespace-nowrap font-medium text-base-content">
              {formatRupiah(data.group.rounding_unit)}
            </span>
          </p>
        </div>
        <button
          type="button"
          aria-label="Perbarui ringkasan grup"
          class="btn btn-ghost min-h-11 shrink-0 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
          disabled={refreshing}
          onclick={() => loadShare(true)}
        >
          <Icon name="refresh" size={14} class={refreshing ? 'animate-spin' : ''} />
          <span>{refreshing ? 'Memuat…' : 'Perbarui'}</span>
        </button>
      </div>

      <div class="pt-cash-strip !border-b-0" aria-label="Ringkasan posisi kas grup">
        <div class="pt-cash-cell">
          <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Kas Grup</span>
          <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {data.balances.kas_balance < 0 ? 'text-error' : 'text-success'}">
            {formatRupiah(data.balances.kas_balance)}
          </strong>
          <span class="text-xs text-base-content/70">
            {data.balances.kas_balance < 0 ? 'Kekurangan / defisit kas' : 'Saldo kas bersama'}
          </span>
        </div>
        <div class="pt-cash-cell">
          <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Dana di Bendahara</span>
          <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {data.balances.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
            {formatRupiah(data.balances.treasury_balance)}
          </strong>
          <span class="text-xs text-base-content/70">Setoran yang dipegang</span>
        </div>
        <div class="pt-cash-cell">
          <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Tagihan Terbuka</span>
          <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {data.balances.total_open_bills > 0 ? 'text-warning' : 'text-base-content'}">
            {formatRupiah(data.balances.total_open_bills)}
          </strong>
          <span class="text-xs text-base-content/70">Belum dilunasi</span>
        </div>
        <div class="pt-cash-cell">
          <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Perlu Diganti</span>
          <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {data.balances.total_to_reimburse > 0 ? 'text-info' : 'text-base-content/75'}">
            {formatRupiah(data.balances.total_to_reimburse)}
          </strong>
          <span class="text-xs text-base-content/70">Hak kredit penalang</span>
        </div>
      </div>
    </div>

    <!-- Bilah Tab Segmented (Scrollable di 390px, WAI-ARIA + Navigasi Panah + Sync ?tab=) -->
    <div class="w-full min-w-0 overflow-x-auto pb-0.5">
      <div role="tablist" aria-label="Bagian ringkasan grup" class="pt-segmented">
        <button
          id="ps-tab-sessions"
          type="button"
          role="tab"
          aria-selected={tab === 'sessions'}
          aria-controls="ps-panel-sessions"
          tabindex={tab === 'sessions' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('sessions')}
          onkeydown={(e) => handleTabKeydown(e, 0)}
        >
          Sesi &amp; Tagihan ({data.sessions.length})
        </button>
        <button
          id="ps-tab-balances"
          type="button"
          role="tab"
          aria-selected={tab === 'balances'}
          aria-controls="ps-panel-balances"
          tabindex={tab === 'balances' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('balances')}
          onkeydown={(e) => handleTabKeydown(e, 1)}
        >
          Saldo Anggota
        </button>
        <button
          id="ps-tab-ledger"
          type="button"
          role="tab"
          aria-selected={tab === 'ledger'}
          aria-controls="ps-panel-ledger"
          tabindex={tab === 'ledger' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('ledger')}
          onkeydown={(e) => handleTabKeydown(e, 2)}
        >
          Buku Kas ({data.ledger.length})
        </button>
      </div>
    </div>

    <!-- PANEL 1: SESI & TAGIHAN -->
    {#if tab === 'sessions'}
      <div id="ps-panel-sessions" role="tabpanel" aria-labelledby="ps-tab-sessions" class="flex w-full min-w-0 flex-col gap-4">
        {#if data.sessions.length === 0}
          <div class="pt-inset-group border-dashed p-6 text-center text-sm text-base-content/75">
            Belum ada sesi patungan di grup ini. Tunggu Host membuat sesi pertama.
          </div>
        {:else}
          <!-- Pemilih Sesi (>= 44px, Memuat Tanggal & Status, Skala 2-30 Sesi) -->
          {#if data.sessions.length > 1}
            <div class="pt-inset-group px-4 py-3 flex flex-col gap-1.5 sm:flex-row sm:items-center sm:justify-between">
              <label for="ps-session-select" class="text-xs font-semibold text-base-content/80 shrink-0">
                Pilih Sesi Patungan
              </label>
              <select
                id="ps-session-select"
                class="select min-h-11 w-full rounded-xl text-sm font-medium sm:max-w-md"
                value={activeSession?.id ?? ''}
                onchange={(e) => {
                  selectedSessionId = (e.currentTarget as HTMLSelectElement).value;
                  billSearch = '';
                  billFilter = 'all';
                  showSessionRevisions = false;
                }}
              >
                {#each data.sessions as s (s.id)}
                  <option value={s.id}>
                    {s.title} · {formatDateId(s.starts_at)} ({SESSION_STATUS_LABELS[s.status]}{(s.revision_count ?? 0) > 0 ? `, Revisi ×${s.revision_count}` : ''})
                  </option>
                {/each}
              </select>
            </div>
          {/if}

          {#if activeSession}
            {@const rawBudgetPct = activeSession.target_budget && activeSession.target_budget > 0
              ? Math.round((activeSession.total_cost / activeSession.target_budget) * 100)
              : 0}
            {@const clampedBudgetPct = Math.min(100, rawBudgetPct)}
            {@const isOverBudget = Boolean(activeSession.target_budget && activeSession.total_cost > activeSession.target_budget)}
            {@const sessionBilledTotal = activeSession.bills
              .filter((b) => b.status !== 'void')
              .reduce((sum, b) => sum + b.share, 0)}
            {@const sessionKasDiff = activeSession.status !== 'draft' ? sessionBilledTotal - activeSession.total_cost : 0}

            <!-- Ringkasan Sesi Aktif -->
            <div class="pt-inset-group p-5 flex flex-col gap-3">
              <div class="flex flex-wrap items-start justify-between gap-2">
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <h2 class="font-display text-lg font-bold text-base-content">{activeSession.title}</h2>
                    {#if activeSession.status === 'draft'}
                      <span class="badge badge-info badge-soft badge-sm gap-1">
                        <Icon name="clock" size={11} />
                        Draf
                      </span>
                    {:else if activeSession.status === 'billed'}
                      <span class="badge badge-warning badge-soft badge-sm gap-1">
                        <Icon name="circle-dot" size={11} />
                        Ditagih
                      </span>
                    {:else}
                      <span class="badge badge-success badge-soft badge-sm gap-1">
                        <Icon name="check" size={11} />
                        Selesai
                      </span>
                    {/if}
                    {#if (activeSession.revision_count ?? 0) > 0}
                      <span class="badge badge-secondary badge-soft badge-sm num">
                        Direvisi ×{activeSession.revision_count}
                      </span>
                    {/if}
                    {#if activeSession.status !== 'draft' && sessionKasDiff > 0}
                      <span class="badge badge-success badge-soft badge-sm num">
                        Kelebihan +{formatRupiah(sessionKasDiff)} masuk Kas
                      </span>
                    {:else if activeSession.status !== 'draft' && sessionKasDiff < 0}
                      <span class="badge badge-warning badge-soft badge-sm num">
                        Kekurangan -{formatRupiah(Math.abs(sessionKasDiff))} ditutup Kas
                      </span>
                    {/if}
                  </div>
                  <p class="mt-1 text-xs text-base-content/70">
                    <time datetime={activeSession.starts_at}>{formatSessionDateRange(activeSession.starts_at, activeSession.ends_at)}</time>
                    · Total biaya <strong class="num whitespace-nowrap text-base-content">{formatRupiah(activeSession.total_cost)}</strong>
                    {#if activeSession.status !== 'draft'}
                      · Lunas <span class="num font-medium text-base-content/85">{activeSession.paid_count}/{activeNonVoidBillsCount || activeSession.billed_count}</span>
                    {/if}
                  </p>
                </div>
              </div>

              {#if activeSession.status !== 'draft' && activeOpenBillsCount === 0 && activeNonVoidBillsCount > 0}
                <div class="pt-piko-banner flex items-center gap-3 px-3.5 py-2.5 text-xs text-base-content">
                  <img
                    src="/brand/sukses.webp"
                    alt="Semua tagihan lunas"
                    width="48"
                    height="48"
                    class="h-12 w-12 shrink-0 object-contain"
                    decoding="async"
                  />
                  <div class="min-w-0">
                    <p class="font-display font-bold text-success">Semua peserta sudah lunas!</p>
                    <p class="text-base-content/75">Tidak ada tagihan tersisa di sesi ini. Terima kasih semuanya!</p>
                  </div>
                </div>
              {/if}

              {#if activeSession.target_budget && activeSession.target_budget > 0}
                <div class="rounded-xl bg-base-200/60 p-3.5 flex flex-col gap-1.5">
                  <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
                    <span>Target Budget: <strong class="num whitespace-nowrap text-base-content">{formatRupiah(activeSession.target_budget)}</strong></span>
                    {#if isOverBudget}
                      <span class="text-error font-semibold num">
                        Melebihi target {formatRupiah(activeSession.total_cost - activeSession.target_budget)} ({rawBudgetPct}%)
                      </span>
                    {:else}
                      <span class="num">
                        Sisa: <strong class="text-success">{formatRupiah(activeSession.target_budget - activeSession.total_cost)}</strong> ({rawBudgetPct}%)
                      </span>
                    {/if}
                  </div>
                  <progress
                    class={isOverBudget ? 'progress progress-error w-full' : rawBudgetPct >= 85 ? 'progress progress-warning w-full' : 'progress progress-success w-full'}
                    value={clampedBudgetPct}
                    max="100"
                    aria-label={`Pemakaian target budget ${rawBudgetPct} persen`}
                  ></progress>
                </div>
              {/if}

              {#if Object.keys(activeSession.category_totals).length > 0}
                <div class="flex flex-wrap gap-1.5">
                  {#each Object.entries(activeSession.category_totals) as [cat, amt]}
                    <span class="badge badge-ghost badge-sm num whitespace-nowrap">{cat}: {formatRupiah(amt)}</span>
                  {/each}
                </div>
              {/if}

              {#if activeSession.revisions && activeSession.revisions.length > 0}
                <div class="rounded-xl border border-base-300/70 bg-base-200/40 overflow-hidden">
                  <button
                    type="button"
                    class="flex min-h-11 w-full items-center justify-between gap-2 px-3.5 py-2.5 text-left text-xs font-semibold text-base-content"
                    aria-expanded={showSessionRevisions}
                    aria-controls="ps-session-revisions"
                    onclick={() => (showSessionRevisions = !showSessionRevisions)}
                  >
                    <span class="inline-flex items-center gap-1.5">
                      <Icon name="sliders" size={13} class="text-primary shrink-0" />
                      <span>Riwayat Revisi Sesi ({activeSession.revisions.length})</span>
                    </span>
                    <Icon
                      name="chevron-down"
                      size={13}
                      class={showSessionRevisions ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                    />
                  </button>
                  {#if showSessionRevisions}
                    <div
                      id="ps-session-revisions"
                      class="border-t border-base-300/70 divide-y divide-base-300/60 bg-base-100/80"
                      transition:drawerReveal
                    >
                      {#each activeSession.revisions as rev (rev.revision_no)}
                        <div class="px-3.5 py-2.5 text-xs flex flex-col gap-0.5">
                          <div class="flex flex-wrap items-center justify-between gap-1.5">
                            <span class="font-semibold text-base-content">Revisi #{rev.revision_no}</span>
                            <time datetime={rev.created_at} class="text-base-content/70">
                              {formatDateTimeId(rev.created_at)}
                            </time>
                          </div>
                          <p class="text-base-content/80">{rev.reason}</p>
                          <p class="text-base-content/70 num">
                            Total biaya: {formatRupiah(rev.prev_total_cost)} → <strong class="text-base-content">{formatRupiah(rev.new_total_cost)}</strong>
                          </p>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/if}
            </div>

            <!-- Grid Daftar Tagihan Peserta & Rincian Pos Biaya (Apple Inset Groups) -->
            <div class="grid w-full min-w-0 grid-cols-1 gap-4 lg:grid-cols-2 items-start">
              <!-- Daftar Tagihan Peserta dengan Pencarian & Filter -->
              <div class="pt-inset-group min-w-0 overflow-hidden divide-y divide-base-300/70">
                <div class="p-4 sm:p-5 flex flex-col gap-3">
                  <div>
                    <h3 class="font-display text-base font-bold text-base-content">Daftar Tagihan Peserta</h3>
                    <p class="mt-0.5 text-xs text-base-content/70">
                      Ketuk namamu untuk lihat rincian hitung, salin rekening, dan konfirmasi transfer.
                    </p>
                  </div>

                  {#if activeSession.bills.length > 0}
                    <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                      <label class="input flex min-h-11 w-full flex-1 items-center gap-1.5 rounded-xl bg-base-200/60">
                        <Icon name="search" size={14} class="text-base-content/65 shrink-0" />
                        <input
                          type="search"
                          class="grow min-w-0 bg-transparent text-xs outline-none"
                          placeholder="Cari namamu…"
                          aria-label="Cari nama peserta"
                          bind:value={billSearch}
                        />
                      </label>
                      <div class="w-full min-w-0 overflow-x-auto pb-0.5 sm:w-auto">
                        <div class="pt-segmented" role="group" aria-label="Filter daftar tagihan">
                          <button
                            type="button"
                            class="pt-seg-btn text-xs"
                            aria-pressed={billFilter === 'all'}
                            onclick={() => (billFilter = 'all')}
                          >
                            Semua ({activeSession.bills.length})
                          </button>
                          <button
                            type="button"
                            class="pt-seg-btn text-xs"
                            aria-pressed={billFilter === 'unpaid'}
                            onclick={() => (billFilter = 'unpaid')}
                          >
                            Belum ({activeOpenBillsCount})
                          </button>
                        </div>
                      </div>
                    </div>
                  {/if}
                </div>

                {#if activeSession.bills.length === 0}
                  <p class="p-5 text-sm text-base-content/70">
                    Tagihan sesi ini belum diterbitkan. Host masih mengumpulkan daftar kehadiran atau pos biaya.
                  </p>
                {:else if filteredSessionBills.length === 0}
                  <p class="p-5 text-center text-xs text-base-content/70">
                    {billSearch.trim()
                      ? `Nama "${billSearch.trim()}" tidak ditemukan di sesi ini.`
                      : 'Semua tagihan peserta di sesi ini sudah lunas.'}
                  </p>
                {:else}
                  {@const pagedShareBills = paginateItems(filteredSessionBills, shareBillsPage, shareBillsPageSize)}
                  <div class="pt-scroll-list divide-y divide-base-300/70">
                    {#each pagedShareBills.items as b (b.id)}
                      {@const covered = b.paid_amount + b.fifo_credit_applied}
                      {@const pct = b.amount_due > 0 ? Math.min(100, Math.round((covered / b.amount_due) * 100)) : 100}
                      <button
                        type="button"
                        class="pt-row-interactive flex w-full flex-col gap-2 px-4 py-3.5 text-left sm:px-5"
                        onclick={() => {
                          copyError = null;
                          copiedKey = null;
                          drilldownBill = { session: activeSession, bill: b };
                        }}
                      >
                        <div class="flex flex-nowrap items-center justify-between gap-3 w-full">
                          <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-center gap-1.5">
                              <span class={b.status === 'void' ? 'font-semibold text-sm text-base-content/60 line-through' : 'font-semibold text-sm text-base-content'}>
                                {b.display_name}
                              </span>
                              {#if b.status === 'paid'}
                                <span class="badge badge-success badge-soft badge-sm gap-1">
                                  <Icon name="check" size={11} />
                                  Lunas
                                </span>
                              {:else if b.status === 'partial'}
                                <span class="badge badge-info badge-soft badge-sm gap-1">
                                  <Icon name="clock" size={11} />
                                  Cicilan
                                </span>
                              {:else if b.status === 'void'}
                                <span class="badge badge-error badge-soft badge-sm gap-1">
                                  <Icon name="x" size={11} />
                                  Dibatalkan
                                </span>
                              {:else}
                                <span class="badge badge-warning badge-soft badge-sm gap-1">
                                  <Icon name="circle-dot" size={11} />
                                  Menunggu
                                </span>
                              {/if}
                            </div>
                            {#if b.status === 'paid'}
                              <p class="mt-0.5 text-xs text-base-content/70 num">
                                Bagian {formatRupiah(b.share)} · Sudah lunas
                              </p>
                            {:else if b.status === 'void'}
                              <p class="mt-0.5 text-xs text-base-content/65">
                                Dibatalkan oleh Host · Tidak perlu transfer
                              </p>
                            {/if}
                          </div>
                          <div class="flex items-center gap-1.5 shrink-0">
                            {#if b.status === 'paid'}
                              <span class="num whitespace-nowrap font-bold text-sm text-success">
                                {formatRupiah(0)}
                              </span>
                            {:else if b.status === 'void'}
                              <span class="num whitespace-nowrap text-xs text-base-content/60 line-through">
                                {formatRupiah(b.amount_due)}
                              </span>
                            {:else}
                              <span class="num whitespace-nowrap font-bold text-sm text-warning">
                                {formatRupiah(b.remaining_due)}
                              </span>
                            {/if}
                            <Icon name="arrow-right" size={14} class="text-base-content/50 shrink-0" />
                          </div>
                        </div>

                        {#if b.status === 'partial' && b.amount_due > 0}
                          <div class="flex w-full flex-col gap-1">
                            <div class="flex justify-between text-xs text-base-content/70 num">
                              <span>Tertutup {formatRupiah(covered)} dari {formatRupiah(b.amount_due)}</span>
                              <span>{pct}%</span>
                            </div>
                            <progress
                              class="progress progress-primary w-full h-1.5"
                              value={pct}
                              max="100"
                              aria-label={`Progres pelunasan ${b.display_name} ${pct} persen`}
                            ></progress>
                          </div>
                        {/if}
                      </button>
                    {/each}
                  </div>
                  <PaginationBar
                    totalItems={filteredSessionBills.length}
                    bind:page={shareBillsPage}
                    bind:pageSize={shareBillsPageSize}
                    itemLabel="tagihan"
                    compact
                  />
                {/if}
              </div>

              <!-- Rincian Pos Biaya (Hairline List, Tanpa Pemotongan Rp) -->
              <div class="pt-inset-group min-w-0 overflow-hidden divide-y divide-base-300/70">
                <div class="px-4 py-4 sm:px-5">
                  <h3 class="font-display text-base font-bold text-base-content">
                    Rincian Pos Biaya ({activeSession.cost_items.length})
                  </h3>
                </div>
                {#if activeSession.cost_items.length === 0}
                  <p class="p-5 text-sm text-base-content/70">Belum ada pos biaya tercatat pada sesi ini.</p>
                {:else}
                  <div class="divide-y divide-base-300/70">
                    {#each activeSession.cost_items as ci (ci.id)}
                      <div class="flex flex-nowrap items-start justify-between gap-3 px-4 py-3.5 sm:px-5">
                        <div class="min-w-0 flex-1">
                          <div class="flex flex-wrap items-center gap-1.5">
                            <p class="font-semibold text-sm text-base-content">{ci.label}</p>
                            {#if ci.scope === 'subset'}
                              <span class="badge badge-info badge-soft badge-sm">Patungan sebagian</span>
                            {/if}
                          </div>
                          <p class="mt-0.5 text-xs text-base-content/70 num">
                            {ci.category}
                            {#if ci.quantity > 1} · {ci.quantity} × {formatRupiah(ci.unit_price)}{/if}
                            · Ditalangi {ci.paid_by_name}
                          </p>
                        </div>
                        <span class="num shrink-0 whitespace-nowrap font-semibold text-sm text-base-content">
                          {formatRupiah(ci.total_amount)}
                        </span>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            </div>
          {/if}
        {/if}
      </div>

    <!-- PANEL 2: SALDO ANGGOTA -->
    {:else if tab === 'balances'}
      <div id="ps-panel-balances" role="tabpanel" aria-labelledby="ps-tab-balances" class="grid w-full min-w-0 grid-cols-1 gap-4 sm:grid-cols-2 items-start">
        <div class="pt-inset-group min-w-0 overflow-hidden divide-y divide-base-300/70">
          <div class="px-5 py-4">
            <h2 class="font-display text-base font-bold text-base-content">Perlu Diganti (Hak Penalang)</h2>
            <p class="mt-0.5 text-xs text-base-content/70">Anggota yang menalangi biaya atau punya saldo lebih.</p>
          </div>
          {#if creditMembers.length === 0}
            <p class="flex items-center gap-2 p-5 text-xs text-base-content/75">
              <Icon name="check-circle" size={15} class="text-success shrink-0" />
              <span>Tidak ada saldo talangan yang perlu diganti.</span>
            </p>
          {:else}
            <div class="divide-y divide-base-300/70">
              {#each creditMembers as m (m.member_id)}
                <div class="flex flex-nowrap items-center justify-between gap-3 px-5 py-3.5 text-sm">
                  <span class="font-medium text-base-content min-w-0 truncate">{m.display_name}</span>
                  <span class="num shrink-0 whitespace-nowrap font-bold text-info">+{formatRupiah(m.balance)}</span>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="pt-inset-group min-w-0 overflow-hidden divide-y divide-base-300/70">
          <div class="px-5 py-4">
            <h2 class="font-display text-base font-bold text-base-content">Belum Lunas</h2>
            <p class="mt-0.5 text-xs text-base-content/70">Ketuk nama untuk langsung melihat tagihan terbukanya.</p>
          </div>
          {#if owedMembers.length === 0}
            <p class="flex items-center gap-2 p-5 text-xs text-base-content/75">
              <Icon name="check-circle" size={15} class="text-success shrink-0" />
              <span>Semua anggota sudah impas.</span>
            </p>
          {:else}
            <div class="divide-y divide-base-300/70">
              {#each owedMembers as m (m.member_id)}
                <button
                  type="button"
                  class="pt-row-interactive flex min-h-12 w-full flex-nowrap items-center justify-between gap-3 px-5 py-3 text-left text-sm"
                  onclick={() => jumpToMemberBills(m.display_name)}
                >
                  <span class="font-medium text-base-content min-w-0 truncate">{m.display_name}</span>
                  <span class="inline-flex items-center gap-1.5 shrink-0">
                    <span class="num whitespace-nowrap font-bold text-warning">
                      {formatRupiah(Math.abs(m.balance))}
                    </span>
                    <Icon name="arrow-right" size={14} class="text-base-content/50" />
                  </span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </div>

    <!-- PANEL 3: BUKU KAS -->
    {:else}
      <div id="ps-panel-ledger" role="tabpanel" aria-labelledby="ps-tab-ledger" class="flex w-full min-w-0 flex-col gap-4">
        <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
          <div class="px-5 py-4">
            <h2 class="font-display text-base font-bold text-base-content">Riwayat Buku Kas Kronologis</h2>
            <p class="mt-0.5 text-xs text-base-content/70">Catatan transparan setiap tagihan, pembayaran, penggantian, dan koreksi.</p>
          </div>
          {#if data.ledger.length === 0}
            <p class="p-5 text-sm text-base-content/70">Belum ada transaksi buku kas tercatat.</p>
          {:else}
            {@const pagedShareLedger = paginateItems(data.ledger, shareLedgerPage, shareLedgerPageSize)}
            <div class="pt-scroll-list divide-y divide-base-300/70">
              {#each pagedShareLedger.items as txn (txn.id)}
                {@const kindMeta = LEDGER_KIND_BADGE[txn.kind]}
                <div class="px-5 py-3.5 flex flex-col gap-1">
                  <div class="flex flex-wrap items-center gap-1.5 text-xs text-base-content/70">
                    {#if kindMeta}
                      <span class={`badge badge-sm ${kindMeta.cls}`}>{kindMeta.label}</span>
                    {/if}
                    {#if txn.is_reversed}
                      <span class="badge badge-error badge-outline badge-sm gap-1">
                        <Icon name="x" size={11} />
                        Dikoreksi
                      </span>
                    {/if}
                    <time datetime={txn.created_at}>{formatDateTimeId(txn.created_at)}</time>
                  </div>
                  <p class={txn.is_reversed ? 'text-sm font-medium line-through opacity-65' : 'text-sm font-medium text-base-content'}>
                    {txn.summary_text}
                  </p>
                  {#if txn.reason}
                    <p class="text-xs text-base-content/70">Catatan: {txn.reason}</p>
                  {/if}
                </div>
              {/each}
            </div>
            <PaginationBar
              totalItems={data.ledger.length}
              bind:page={shareLedgerPage}
              bind:pageSize={shareLedgerPageSize}
              itemLabel="transaksi"
            />
          {/if}
        </div>
      </div>
    {/if}
  {/if}

  <!-- Fluid Sheet Drill-Down Tagihan Pribadi (Tiket Transfer Cepat Setara PublicBillPage) -->
  <Modal open={Boolean(drilldownBill && data)} label="Rincian tagihan peserta" onClose={() => (drilldownBill = null)}>
    {#if drilldownBill && data}
      {@const b = drilldownBill.bill}
      {@const s = drilldownBill.session}
      {@const totalCredit = b.credit_applied + b.fifo_credit_applied}
      {@const waMsg = `Halo kak, saya ${b.display_name} sudah transfer patungan ${s.title} (${data.group.name}) sebesar ${formatRupiah(b.remaining_due)}. Berikut bukti transfernya, mohon dicek ya!`}
      {@const waHref = data.group.payment_instructions?.host_wa_opt_in
        ? buildWaUrl(waMsg, data.group.payment_instructions.host_wa_opt_in)
        : null}

      <div class="flex flex-col gap-1">
        <h2 class="font-display text-lg font-bold text-base-content">{b.display_name}</h2>
        <p class="text-xs text-base-content/70">
          {s.title} · {formatSessionDateRange(s.starts_at, s.ends_at)}
        </p>
      </div>

      <!-- Status Khusus Void / Lunas -->
      {#if b.status === 'void'}
        <div role="status" class="mt-3 rounded-xl bg-error/10 px-4 py-3 text-xs text-base-content flex items-start gap-2.5">
          <Icon name="alert" size={16} class="text-error mt-0.5 shrink-0" />
          <span><strong>Tagihan ini dibatalkan oleh Host.</strong> Kamu tidak perlu melakukan transfer.</span>
        </div>
      {:else if b.status === 'paid'}
        <div role="status" class="mt-3 rounded-xl bg-success/12 px-4 py-3 text-xs text-base-content flex items-start gap-2.5">
          <Icon name="check-circle" size={16} class="text-success mt-0.5 shrink-0" />
          <span><strong>Tagihan sudah Lunas tercatat.</strong> Terima kasih sudah melunasi!</span>
        </div>
      {/if}

      <!-- Rincian Hitung Pribadi -->
      <div class="mt-3 rounded-xl bg-base-200/70 p-3.5 flex flex-col gap-1.5 text-xs">
        <div class="flex justify-between gap-2">
          <span class="text-base-content/75">Bagian patungan</span>
          <strong class="num whitespace-nowrap text-base-content">{formatRupiah(b.share)}</strong>
        </div>
        {#if totalCredit > 0}
          <div class="flex justify-between gap-2 text-success">
            <span>Dipotong talangan / kredit</span>
            <strong class="num whitespace-nowrap">-{formatRupiah(totalCredit)}</strong>
          </div>
        {/if}
        {#if b.paid_amount > 0}
          <div class="flex justify-between gap-2 text-success">
            <span>Sudah dibayar</span>
            <strong class="num whitespace-nowrap">-{formatRupiah(b.paid_amount)}</strong>
          </div>
        {/if}
        <div class="border-t border-base-300/80 pt-1.5 mt-0.5 flex justify-between items-baseline gap-2 text-sm">
          <span class="font-semibold text-base-content">
            {b.status === 'void' ? 'Nominal Dibatalkan' : b.status === 'paid' ? 'Sisa Tagihan' : 'Sisa yang Perlu Ditransfer'}
          </span>
          <strong
            class={b.status === 'void'
              ? 'num whitespace-nowrap text-base-content/50 line-through'
              : b.status === 'paid'
                ? 'num whitespace-nowrap text-success'
                : 'num whitespace-nowrap text-warning text-base'}
          >
            {b.status === 'void' ? formatRupiah(b.amount_due) : formatRupiah(b.remaining_due)}
          </strong>
        </div>
      </div>

      <!-- Tiket Transfer Cepat (Hanya untuk Tagihan Aktif Belum Lunas) -->
      {#if b.status !== 'void' && b.status !== 'paid' && b.remaining_due > 0}
        <div class="mt-4 flex flex-col gap-3">
          <div class="flex flex-nowrap items-center justify-between gap-3 rounded-xl bg-base-200/70 px-3.5 py-2.5">
            <div class="min-w-0">
              <p class="text-xs text-base-content/70">Nominal Transfer</p>
              <p class="num whitespace-nowrap text-lg font-extrabold text-warning">
                {formatRupiah(b.remaining_due)}
              </p>
            </div>
            <button
              type="button"
              class="btn btn-outline min-h-11 shrink-0 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
              onclick={() =>
                copyText(
                  'm_amount',
                  String(b.remaining_due),
                  `Nominal ${formatRupiah(b.remaining_due)} disalin`,
                )}
            >
              <SwapIcon active={copiedKey === 'm_amount'} idleIcon="copy" size={14} />
              <span>{copiedKey === 'm_amount' ? 'Disalin' : 'Salin Nominal'}</span>
            </button>
          </div>

          {#if copyError}
            <div role="alert" class="alert alert-error alert-soft text-xs">
              <Icon name="alert" size={15} class="shrink-0" />
              <span>{copyError}</span>
            </div>
          {/if}

          {#if data.group.payment_instructions && data.group.payment_instructions.accounts.length > 0}
            <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
              {#each data.group.payment_instructions.accounts as acc, idx}
                {@const cleanNum = cleanAccountNumber(acc.number)}
                <div class="flex flex-nowrap items-center justify-between gap-2 px-3.5 py-2.5">
                  <div class="min-w-0 flex-1">
                    <p class="text-xs font-semibold text-base-content/70">{acc.label}</p>
                    <button
                      type="button"
                      aria-label={`Salin nomor ${acc.label} ${acc.number}`}
                      class="inline-flex min-h-11 items-center font-mono num text-sm font-bold text-base-content text-left hover:text-primary break-all"
                      onclick={() => copyText(`m_acc_${idx}`, cleanNum, `Nomor ${acc.label} disalin`)}
                    >
                      {acc.number}
                    </button>
                    {#if acc.holder}
                      <p class="text-xs text-base-content/70">a.n. {acc.holder}</p>
                    {/if}
                  </div>
                  <button
                    type="button"
                    aria-label={`Salin nomor rekening ${acc.label}`}
                    class="btn btn-outline min-h-11 shrink-0 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                    onclick={() => copyText(`m_acc_${idx}`, cleanNum, `Nomor ${acc.label} disalin`)}
                  >
                    <SwapIcon active={copiedKey === `m_acc_${idx}`} idleIcon="copy" size={14} />
                    <span>{copiedKey === `m_acc_${idx}` ? 'Disalin' : 'Salin Nomor'}</span>
                  </button>
                </div>
              {/each}
            </div>
          {:else}
            <p class="rounded-xl bg-base-200/60 p-3 text-xs text-base-content/75">
              Host belum menambahkan nomor rekening atau e-wallet. Tanyakan langsung ke Host grup.
            </p>
          {/if}

          {#if data.group.payment_instructions?.note}
            <p class="flex items-start gap-2 rounded-xl bg-base-200/70 px-3 py-2.5 text-xs text-base-content/85">
              <Icon name="info" size={14} class="text-primary mt-0.5 shrink-0" />
              <span>{data.group.payment_instructions.note}</span>
            </p>
          {/if}

          {#if waHref}
            <a
              href={waHref}
              target="_blank"
              rel="noopener noreferrer"
              class="btn btn-success min-h-11 w-full rounded-xl text-xs font-semibold gap-1.5"
            >
              <Icon name="message" size={15} />
              <span>Konfirmasi Bayar via WhatsApp</span>
            </a>
          {/if}

          <p class="text-xs text-base-content/75 leading-relaxed">
            Petepete hanya mencatat pembagian biaya dan tidak menampung dana. Pembayaran dilakukan langsung ke rekening Host.
          </p>
        </div>
      {/if}

      <div class="mt-4 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl text-xs font-semibold sm:w-auto"
          onclick={() => (drilldownBill = null)}
        >
          Tutup
        </button>
        <button
          type="button"
          class="btn btn-outline min-h-11 w-full rounded-xl px-4 text-xs font-semibold gap-1.5 sm:w-auto"
          onclick={() => {
            const token = b.bill_token;
            drilldownBill = null;
            onNavigate(`/bill/${token}`);
          }}
        >
          <span>Halaman Tagihan Lengkap</span>
          <Icon name="arrow-right" size={14} />
        </button>
      </div>
    {/if}
  </Modal>

  <Toast message={toastText} />
</section>
