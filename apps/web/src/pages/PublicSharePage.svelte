<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateId,
    formatDateTimeId,
    formatRupiah,
    type PublicSharePayload,
    type PublicShareSession,
  } from '../lib/api';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';

  interface Props {
    shareToken: string;
    onNavigate: (path: string) => void;
  }
  let { shareToken, onNavigate }: Props = $props();

  let loading = $state(true);
  let error = $state<string | null>(null);
  let data = $state<PublicSharePayload | null>(null);
  let tab = $state<'sessions' | 'balances' | 'ledger'>('sessions');
  let selectedSessionId = $state<string | null>(null);
  let copiedKey = $state<string | null>(null);

  type ShareBill = PublicShareSession['bills'][number];
  let drilldownBill = $state<{ session: PublicShareSession; bill: ShareBill } | null>(null);

  async function loadShare() {
    loading = true;
    error = null;
    try {
      const res = await apiRequest<PublicSharePayload>(`/api/public/share/${shareToken}`);
      data = res;
      if (res.sessions.length > 0) {
        selectedSessionId = res.sessions[0].id;
      }
    } catch (err) {
      error = err instanceof ApiClientError ? err.message : 'Tautan grup tidak dapat dimuat.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadShare();
  });

  async function copyText(key: string, value: string) {
    await navigator.clipboard?.writeText(value);
    copiedKey = key;
    setTimeout(() => {
      if (copiedKey === key) copiedKey = null;
    }, 2000);
  }

  const activeSession = $derived(
    data?.sessions.find((s) => s.id === selectedSessionId) ?? data?.sessions[0] ?? null,
  );
  const creditMembers = $derived((data?.balances.members ?? []).filter((m) => m.balance > 0));
  const owedMembers = $derived((data?.balances.members ?? []).filter((m) => m.balance < 0));
</script>

<section class="mx-auto flex max-w-3xl flex-col gap-4 py-4">
  {#if loading}
    <div class="flex flex-col gap-4" aria-label="Memuat dasbor grup">
      <div class="skeleton h-20 w-full rounded-box"></div>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <div class="skeleton h-24 w-full rounded-box"></div>
        <div class="skeleton h-24 w-full rounded-box"></div>
        <div class="skeleton h-24 w-full rounded-box"></div>
      </div>
      <div class="skeleton h-52 w-full rounded-box"></div>
    </div>
  {:else if error || !data}
    <div role="alert" class="alert alert-error alert-soft">
      <Icon name="alert" size={16} />
      <span>{error ?? 'Tautan berbagi grup tidak ditemukan.'}</span>
    </div>
  {:else}
    <!-- Header Grup Publik -->
    <div class="pt-surface px-5 py-4 flex flex-col gap-1">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h1 class="text-2xl font-bold">{data.group.name}</h1>
        <span class="badge badge-neutral badge-soft badge-sm gap-1">
          <Icon name="eye" size={12} />
          Mode Baca Saja
        </span>
      </div>
      <p class="text-xs text-base-content/65">
        Transparansi patungan &amp; buku kas bersama · Pembulatan
        <span class="num font-medium">Rp {data.group.rounding_unit.toLocaleString('id-ID')}</span>
      </p>
    </div>

    <!-- 3 Kartu Ringkas Buku Kas -->
    <div class="stats stats-vertical sm:stats-horizontal border border-base-300 bg-base-100 w-full">
      <div class="stat py-3">
        <div class="stat-title text-xs">Kas Grup</div>
        <div class="stat-value text-lg text-success">{formatRupiah(data.balances.kas_balance)}</div>
        <div class="stat-desc text-[11px]">Saldo kas bersama</div>
      </div>
      <div class="stat py-3">
        <div class="stat-title text-xs">Dana di Bendahara</div>
        <div class="stat-value text-lg">{formatRupiah(data.balances.treasury_balance)}</div>
        <div class="stat-desc text-[11px]">Setoran yang sedang dipegang</div>
      </div>
      <div class="stat py-3">
        <div class="stat-title text-xs">Tagihan Terbuka</div>
        <div class="stat-value text-lg">{formatRupiah(data.balances.total_open_bills)}</div>
        <div class="stat-desc text-[11px]">Perlu diganti: {formatRupiah(data.balances.total_to_reimburse)}</div>
      </div>
    </div>

    <div role="tablist" class="tabs tabs-box">
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'sessions'}
        class={tab === 'sessions' ? 'tab tab-active' : 'tab'}
        onclick={() => (tab = 'sessions')}
      >
        Sesi &amp; Tagihan ({data.sessions.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'balances'}
        class={tab === 'balances' ? 'tab tab-active' : 'tab'}
        onclick={() => (tab = 'balances')}
      >
        Saldo Anggota
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'ledger'}
        class={tab === 'ledger' ? 'tab tab-active' : 'tab'}
        onclick={() => (tab = 'ledger')}
      >
        Buku Kas ({data.ledger.length})
      </button>
    </div>

    {#if tab === 'sessions'}
      {#if data.sessions.length === 0}
        <div class="card card-border bg-base-100">
          <div class="card-body text-center text-sm text-base-content/65">
            Belum ada sesi di grup ini.
          </div>
        </div>
      {:else}
        {#if data.sessions.length > 1}
          <div class="flex flex-wrap gap-1.5">
            {#each data.sessions as s (s.id)}
              <button
                type="button"
                class={activeSession?.id === s.id ? 'btn btn-xs btn-primary' : 'btn btn-xs btn-outline'}
                onclick={() => (selectedSessionId = s.id)}
              >
                {s.title}
              </button>
            {/each}
          </div>
        {/if}

        {#if activeSession}
          {@const budgetPct = activeSession.target_budget && activeSession.target_budget > 0
            ? Math.min(100, Math.round((activeSession.total_cost / activeSession.target_budget) * 100))
            : 0}
          <div class="card card-border bg-base-100">
            <div class="card-body gap-3">
              <div class="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <div class="flex flex-wrap items-center gap-2">
                    <h2 class="text-lg font-bold">{activeSession.title}</h2>
                    {#if activeSession.status === 'draft'}
                      <span class="badge badge-info badge-soft badge-xs gap-1">
                        <Icon name="clock" size={10} />
                        Draf
                      </span>
                    {:else if activeSession.status === 'billed'}
                      <span class="badge badge-warning badge-soft badge-xs gap-1">
                        <Icon name="circle-dot" size={10} />
                        Ditagih
                      </span>
                    {:else}
                      <span class="badge badge-success badge-soft badge-xs gap-1">
                        <Icon name="check" size={10} />
                        Selesai
                      </span>
                    {/if}
                  </div>
                  <p class="text-xs text-base-content/65">
                    {formatDateId(activeSession.starts_at)}{activeSession.ends_at ? ` – ${formatDateId(activeSession.ends_at)}` : ''}
                    · Total biaya: <strong>{formatRupiah(activeSession.total_cost)}</strong>
                    {#if activeSession.status !== 'draft'}
                      · Lunas {activeSession.paid_count}/{activeSession.billed_count}
                    {/if}
                  </p>
                </div>
              </div>

              {#if activeSession.target_budget && activeSession.target_budget > 0}
                <div class="rounded-box bg-base-200/60 p-3 flex flex-col gap-1">
                  <div class="flex justify-between text-xs">
                    <span>Target Budget: <strong>{formatRupiah(activeSession.target_budget)}</strong></span>
                    <span>Sisa: <strong>{formatRupiah(activeSession.target_budget - activeSession.total_cost)}</strong> ({budgetPct}%)</span>
                  </div>
                  <progress
                    class={budgetPct >= 100 ? 'progress progress-error w-full' : budgetPct >= 80 ? 'progress progress-warning w-full' : 'progress progress-success w-full'}
                    value={budgetPct}
                    max="100"
                  ></progress>
                </div>
              {/if}

              {#if Object.keys(activeSession.category_totals).length > 0}
                <div class="flex flex-wrap gap-1.5">
                  {#each Object.entries(activeSession.category_totals) as [cat, amt]}
                    <span class="badge badge-ghost badge-sm">{cat}: {formatRupiah(amt)}</span>
                  {/each}
                </div>
              {/if}
            </div>
          </div>

          <!-- Grid Perlu Diganti vs Tagihan Sesi -->
          <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <div class="card card-border bg-base-100">
              <div class="card-body gap-2.5">
                <h3 class="card-title text-base">Daftar Tagihan Peserta</h3>
                <p class="text-xs text-base-content/65">
                  Klik nama kamu untuk melihat rincian pos biaya &amp; instruksi transfer.
                </p>
                {#if activeSession.bills.length === 0}
                  <p class="text-xs text-base-content/65">Tagihan untuk sesi ini belum diterbitkan.</p>
                {:else}
                  <div class="flex flex-col gap-2">
                    {#each activeSession.bills as b (b.id)}
                      {@const covered = b.paid_amount + b.fifo_credit_applied}
                      {@const pct = b.amount_due > 0 ? Math.min(100, Math.round((covered / b.amount_due) * 100)) : 100}
                      <button
                        type="button"
                        class="pt-row-interactive rounded-field border border-base-300 bg-base-100 p-3 text-left flex flex-col gap-1.5"
                        onclick={() => (drilldownBill = { session: activeSession, bill: b })}
                      >
                        <div class="flex items-center justify-between gap-2">
                          <div class="flex items-center gap-1.5">
                            <span class="font-semibold text-sm">{b.display_name}</span>
                            {#if b.status === 'paid'}
                              <span class="badge badge-success badge-soft badge-xs gap-1">
                                <Icon name="check" size={10} />
                                Lunas
                              </span>
                            {:else if b.status === 'partial'}
                              <span class="badge badge-info badge-soft badge-xs gap-1">
                                <Icon name="clock" size={10} />
                                Cicilan
                              </span>
                            {:else}
                              <span class="badge badge-warning badge-soft badge-xs gap-1">
                                <Icon name="circle-dot" size={10} />
                                Menunggu
                              </span>
                            {/if}
                          </div>
                          <span class="num font-bold text-sm">{formatRupiah(b.remaining_due)}</span>
                        </div>
                        {#if b.amount_due > 0}
                          <progress
                            class={b.status === 'paid' ? 'progress progress-success w-full h-1.5' : 'progress progress-primary w-full h-1.5'}
                            value={pct}
                            max="100"
                          ></progress>
                        {/if}
                      </button>
                    {/each}
                  </div>
                {/if}
              </div>
            </div>

            <div class="card card-border bg-base-100">
              <div class="card-body gap-2.5">
                <h3 class="card-title text-base">Rincian Pos Biaya ({activeSession.cost_items.length})</h3>
                {#if activeSession.cost_items.length === 0}
                  <p class="text-xs text-base-content/65">Belum ada pos biaya tercatat.</p>
                {:else}
                  <div class="flex flex-col gap-2">
                    {#each activeSession.cost_items as ci (ci.id)}
                      <div class="flex items-center justify-between gap-2 rounded-box border border-base-300 px-3 py-2 text-xs">
                        <div>
                          <p class="font-medium text-sm">{ci.label}</p>
                          <p class="text-base-content/65">
                            {ci.category} · Penalang: {ci.paid_by_name}
                            {ci.scope === 'subset' ? ' · Sebagian' : ''}
                          </p>
                        </div>
                        <span class="font-semibold text-sm">{formatRupiah(ci.total_amount)}</span>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            </div>
          </div>
        {/if}
      {/if}
    {:else if tab === 'balances'}
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div class="card card-border bg-base-100">
          <div class="card-body gap-2">
            <h2 class="card-title text-base">Perlu Diganti / Kredit</h2>
            {#if creditMembers.length === 0}
              <p class="flex items-center gap-1.5 text-xs text-base-content/65">
                <Icon name="check-circle" size={14} class="text-success" />
                <span>Tidak ada saldo talangan yang perlu diganti.</span>
              </p>
            {:else}
              {#each creditMembers as m (m.member_id)}
                <div class="flex justify-between rounded-field border border-base-300 px-3 py-2 text-sm">
                  <span class="font-medium">{m.display_name}</span>
                  <span class="num font-bold text-success">+{formatRupiah(m.balance)}</span>
                </div>
              {/each}
            {/if}
          </div>
        </div>
        <div class="card card-border bg-base-100">
          <div class="card-body gap-2">
            <h2 class="card-title text-base">Belum Lunas</h2>
            {#if owedMembers.length === 0}
              <p class="flex items-center gap-1.5 text-xs text-base-content/65">
                <Icon name="check-circle" size={14} class="text-success" />
                <span>Semua anggota sudah impas.</span>
              </p>
            {:else}
              {#each owedMembers as m (m.member_id)}
                <div class="flex justify-between rounded-field border border-base-300 px-3 py-2 text-sm">
                  <span class="font-medium">{m.display_name}</span>
                  <span class="num font-bold text-warning">{formatRupiah(m.balance)}</span>
                </div>
              {/each}
            {/if}
          </div>
        </div>
      </div>
    {:else}
      <div class="card card-border bg-base-100">
        <div class="card-body gap-3">
          <h2 class="card-title text-base">Riwayat Buku Kas Kronologis</h2>
          {#if data.ledger.length === 0}
            <p class="text-sm text-base-content/65">Belum ada transaksi buku kas.</p>
          {:else}
            <div class="flex flex-col gap-2">
              {#each data.ledger as txn (txn.id)}
                <div class="rounded-box border border-base-300 p-3">
                  <div class="flex flex-wrap items-center gap-1.5 text-xs text-base-content/60">
                    <span>{formatDateTimeId(txn.created_at)}</span>
                    {#if txn.is_reversed}
                      <span class="badge badge-error badge-outline badge-xs gap-1">
                        <Icon name="x" size={10} />
                        Dikoreksi
                      </span>
                    {/if}
                  </div>
                  <p class={txn.is_reversed ? 'mt-0.5 text-sm font-medium line-through opacity-60' : 'mt-0.5 text-sm font-medium'}>
                    {txn.summary_text}
                  </p>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/if}
  {/if}

  <!-- Modal Drill-Down Tagihan Pribadi dari Share Link (PP-LDG-03) -->
  <Modal open={Boolean(drilldownBill && data)} label="Rincian tagihan peserta" onClose={() => (drilldownBill = null)}>
    {#if drilldownBill && data}
      {@const b = drilldownBill.bill}
      {@const s = drilldownBill.session}
      {@const waHref = data.group.payment_instructions?.host_wa_opt_in
        ? `https://wa.me/${data.group.payment_instructions.host_wa_opt_in}?text=${encodeURIComponent(
            `Halo kak, saya ${b.display_name} sudah transfer patungan ${s.title} (${data.group.name}) sebesar ${formatRupiah(b.remaining_due)}. Mohon dicek ya!`,
          )}`
        : null}
      <h3 class="text-lg font-bold">{b.display_name} — {s.title}</h3>
      <div class="mt-3 rounded-box bg-base-200/60 p-3 flex flex-col gap-1 text-sm">
        <div class="flex justify-between">
          <span>Bagian patungan</span>
          <strong class="num">{formatRupiah(b.share)}</strong>
        </div>
        {#if b.credit_applied + b.fifo_credit_applied > 0}
          <div class="flex justify-between text-success">
            <span>Kredit / Talangan</span>
            <strong class="num">-{formatRupiah(b.credit_applied + b.fifo_credit_applied)}</strong>
          </div>
        {/if}
        <div class="flex justify-between">
          <span>Sudah dibayar</span>
          <span class="num">{formatRupiah(b.paid_amount)}</span>
        </div>
        <div class="divider my-1"></div>
        <div class="flex justify-between text-base">
          <span class="font-semibold">Sisa Tagihan</span>
          <strong class="num text-primary">{formatRupiah(b.remaining_due)}</strong>
        </div>
      </div>

      {#if b.remaining_due > 0 && data.group.payment_instructions}
        <div class="mt-3 flex flex-col gap-2">
          <p class="text-xs font-semibold text-base-content/70">Instruksi Pembayaran</p>
          {#each data.group.payment_instructions.accounts as acc, idx}
            <div class="flex items-center justify-between rounded-box border border-base-300 px-3 py-2 text-xs">
              <div>
                <span class="font-semibold">{acc.label}</span> · <span class="font-mono num font-bold">{acc.number}</span>
                {#if acc.holder}
                  <span class="text-base-content/65"> (a.n. {acc.holder})</span>
                {/if}
              </div>
              <button
                type="button"
                class="btn btn-xs btn-ghost gap-1"
                onclick={() => copyText(`m_acc_${idx}`, acc.number)}
              >
                <SwapIcon active={copiedKey === `m_acc_${idx}`} idleIcon="copy" size={12} />
                <span>{copiedKey === `m_acc_${idx}` ? 'Disalin' : 'Salin'}</span>
              </button>
            </div>
          {/each}
          {#if waHref}
            <a href={waHref} target="_blank" rel="noopener noreferrer" class="btn btn-success btn-sm w-full gap-1.5">
              <Icon name="message" size={14} />
              <span>Konfirmasi Bayar via WA</span>
            </a>
          {/if}
        </div>
      {/if}

      <div class="modal-action">
        <button
          type="button"
          class="btn btn-outline btn-sm gap-1.5"
          onclick={() => {
            const token = b.bill_token;
            drilldownBill = null;
            onNavigate(`/bill/${token}`);
          }}
        >
          <span>Buka Halaman Tagihan Lengkap</span>
          <Icon name="arrow-right" size={14} />
        </button>
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => (drilldownBill = null)}>
          Tutup
        </button>
      </div>
    {/if}
  </Modal>
</section>
