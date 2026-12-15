<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateId,
    formatDateTimeId,
    formatRupiah,
    formatWeight,
    PAYMENT_METHOD_LABELS,
    type PublicBillPayload,
  } from '../lib/api';
  import Icon from '../components/Icon.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';

  interface Props {
    billToken: string;
  }
  let { billToken }: Props = $props();

  let loading = $state(true);
  let error = $state<string | null>(null);
  let data = $state<PublicBillPayload | null>(null);
  let copiedKey = $state<string | null>(null);

  async function loadBill() {
    loading = true;
    error = null;
    try {
      data = await apiRequest<PublicBillPayload>(`/api/public/bills/${billToken}`);
    } catch (err) {
      error = err instanceof ApiClientError ? err.message : 'Tautan tagihan tidak dapat dimuat.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadBill();
  });

  async function copyText(key: string, value: string) {
    await navigator.clipboard?.writeText(value);
    copiedKey = key;
    setTimeout(() => {
      if (copiedKey === key) copiedKey = null;
    }, 2000);
  }

  const coveredAmount = $derived(
    data ? data.bill.paid_amount + data.bill.fifo_credit_applied : 0,
  );
  const payPercent = $derived(
    data && data.bill.amount_due > 0
      ? Math.min(100, Math.round((coveredAmount / data.bill.amount_due) * 100))
      : 100,
  );
  const waConfirmHref = $derived.by(() => {
    if (!data?.payment_instructions?.host_wa_opt_in) return null;
    const msg = `Halo kak, saya ${data.bill.display_name} sudah transfer patungan ${data.session_title} (${data.group_name}) sebesar ${formatRupiah(data.bill.remaining_due)}. Mohon dicek ya, terima kasih!`;
    return `https://wa.me/${data.payment_instructions.host_wa_opt_in}?text=${encodeURIComponent(msg)}`;
  });
</script>

<section class="mx-auto flex max-w-xl flex-col gap-4 py-4">
  {#if loading}
    <div class="flex flex-col gap-4" aria-label="Memuat tagihan">
      <div class="skeleton h-44 w-full rounded-box"></div>
      <div class="skeleton h-36 w-full rounded-box"></div>
      <div class="skeleton h-40 w-full rounded-box"></div>
    </div>
  {:else if error || !data}
    <div role="alert" class="alert alert-error alert-soft">
      <Icon name="alert" size={16} />
      <span>{error ?? 'Tagihan tidak ditemukan.'}</span>
    </div>
  {:else}
    <!-- Header Tagihan Pribadi -->
    <div class="pt-surface p-5 flex flex-col gap-3.5">
      <div class="flex flex-wrap items-start justify-between gap-2">
        <div>
          <p class="text-xs font-semibold text-primary">{data.group_name}</p>
          <h1 class="text-2xl font-bold">{data.session_title}</h1>
          <p class="mt-0.5 flex items-center gap-1.5 text-xs text-base-content/65">
            <Icon name="calendar" size={13} />
            <span>{formatDateId(data.starts_at)}{data.ends_at ? ` – ${formatDateId(data.ends_at)}` : ''}</span>
          </p>
        </div>
        {#if data.bill.status === 'paid'}
          <span class="badge badge-success badge-soft gap-1">
            <Icon name="check" size={12} />
            Lunas
          </span>
        {:else if data.bill.status === 'partial'}
          <span class="badge badge-info badge-soft gap-1">
            <Icon name="clock" size={12} />
            Cicilan
          </span>
        {:else if data.bill.status === 'void'}
          <span class="badge badge-error badge-soft gap-1">
            <Icon name="x" size={12} />
            Dibatalkan
          </span>
        {:else}
          <span class="badge badge-warning badge-soft gap-1">
            <Icon name="circle-dot" size={12} />
            Menunggu
          </span>
        {/if}
      </div>

      <div class="rounded-field bg-base-200/70 p-4 flex flex-col gap-2">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <p class="text-xs text-base-content/65">Tagihan atas nama</p>
            <p class="text-base font-bold">
              {data.bill.display_name}
              {#if data.bill.is_custom}
                <span class="badge badge-info badge-soft badge-xs ml-1">Biaya Kustom</span>
              {:else if data.bill.weight_centi !== 100}
                <span class="badge badge-ghost badge-xs ml-1">Bobot {formatWeight(data.bill.weight_centi)}</span>
              {/if}
            </p>
          </div>
          <div class="text-right">
            <p class="text-xs text-base-content/65">Sisa Tagihan</p>
            <p class="num text-2xl font-extrabold text-primary">{formatRupiah(data.bill.remaining_due)}</p>
          </div>
        </div>

        {#if data.bill.remaining_due > 0 && data.bill.status !== 'void'}
          <div class="flex justify-end">
            <button
              type="button"
              class="btn btn-outline min-h-11 rounded-xl px-4 text-xs gap-1.5"
              onclick={() => copyText('amount', String(data!.bill.remaining_due))}
            >
              <SwapIcon active={copiedKey === 'amount'} idleIcon="copy" size={14} />
              <span>{copiedKey === 'amount' ? 'Nominal Disalin' : 'Salin Nominal'}</span>
            </button>
          </div>
        {/if}

        {#if data.bill.amount_due > 0}
          <div class="flex flex-col gap-1 pt-1">
            <div class="flex justify-between text-xs text-base-content/70 num">
              <span>Terbayar {formatRupiah(coveredAmount)} dari {formatRupiah(data.bill.amount_due)}</span>
              <span>{payPercent}%</span>
            </div>
            <progress
              class={data.bill.status === 'paid' ? 'progress progress-success w-full' : 'progress progress-primary w-full'}
              value={payPercent}
              max="100"
            ></progress>
          </div>
        {/if}

        <div class="divider my-1"></div>
        <div class="grid grid-cols-2 gap-1 text-xs">
          <span class="text-base-content/70">Bagian patungan</span>
          <span class="num text-right font-medium">{formatRupiah(data.bill.share)}</span>
          {#if data.bill.credit_applied > 0}
            <span class="text-base-content/70">Potongan kredit / talangan</span>
            <span class="num text-right font-medium text-success">-{formatRupiah(data.bill.credit_applied)}</span>
          {/if}
          {#if data.bill.fifo_credit_applied > 0}
            <span class="text-base-content/70">Tertutup talangan sesi baru (FIFO)</span>
            <span class="num text-right font-medium text-success">-{formatRupiah(data.bill.fifo_credit_applied)}</span>
          {/if}
          <span class="text-base-content/70">Total dibayar</span>
          <span class="num text-right font-medium">{formatRupiah(data.bill.paid_amount)}</span>
        </div>
      </div>
    </div>

    <!-- Instruksi Pembayaran Manual Host -->
    {#if data.bill.status !== 'void' && data.bill.status !== 'paid'}
      <div class="pt-surface p-5 flex flex-col gap-3">
        <h2 class="text-base font-bold">Instruksi Pembayaran</h2>
        {#if data.payment_instructions && data.payment_instructions.accounts.length > 0}
          <div class="flex flex-col gap-2">
            {#each data.payment_instructions.accounts as acc, idx}
              <div class="flex flex-wrap items-center justify-between gap-2 rounded-field border border-base-300 p-3">
                <div>
                  <p class="text-xs font-semibold text-base-content/65">{acc.label}</p>
                  <p class="font-mono num text-base font-bold">{acc.number}</p>
                  {#if acc.holder}
                    <p class="text-xs text-base-content/70">a.n. {acc.holder}</p>
                  {/if}
                </div>
                <button
                  type="button"
                  class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs gap-1.5"
                  onclick={() => copyText(`acc_${idx}`, acc.number)}
                >
                  <SwapIcon active={copiedKey === `acc_${idx}`} idleIcon="copy" size={14} />
                  <span>{copiedKey === `acc_${idx}` ? 'Disalin' : 'Salin Nomor'}</span>
                </button>
              </div>
            {/each}
          </div>
        {:else}
          <p class="text-sm text-base-content/70">
            Host belum menambahkan nomor rekening/e-wallet. Silakan koordinasi langsung dengan Host grup.
          </p>
        {/if}

        {#if data.payment_instructions?.note}
          <p class="flex items-start gap-2 rounded-field bg-base-200/70 p-3 text-xs text-base-content/80">
            <Icon name="info" size={14} class="text-primary mt-0.5" />
            <span>{data.payment_instructions.note}</span>
          </p>
        {/if}

        {#if waConfirmHref}
          <a
            href={waConfirmHref}
            target="_blank"
            rel="noopener noreferrer"
            class="btn btn-success min-h-11 rounded-xl w-full gap-1.5"
          >
            <Icon name="message" size={15} />
            <span>Konfirmasi Bayar via WhatsApp</span>
          </a>
        {/if}

        <p class="text-[11px] text-base-content/55">
          Petepete hanya mencatat pembagian biaya dan tidak menampung dana. Pembayaran dilakukan langsung ke Host.
        </p>
      </div>
    {/if}

    <!-- Rincian Pos Biaya yang Ditanggung -->
    <div class="pt-surface p-5 flex flex-col gap-3">
      <div class="flex items-center justify-between gap-2">
        <h2 class="text-base font-bold">Rincian Pos Biaya Sesi</h2>
        <span class="num text-xs font-medium text-base-content/65">Total: {formatRupiah(data.total_session_cost)}</span>
      </div>
      {#if data.bill.is_custom}
        <p class="flex items-center gap-1.5 text-xs text-info">
          <Icon name="info" size={14} />
          <span>Nominal patungan kamu ditetapkan sebagai <strong>Biaya Kustom ({formatRupiah(data.bill.share)})</strong> oleh Host.</span>
        </p>
      {/if}
        <div class="flex flex-col gap-2">
          {#each data.cost_items as item (item.id)}
            <div class="flex flex-wrap items-center justify-between gap-2 rounded-box border border-base-300 px-3 py-2 text-sm">
              <div>
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="font-medium">{item.label}</span>
                  <span class="badge badge-ghost badge-xs">{item.category}</span>
                  {#if item.scope === 'subset'}
                    <span class="badge badge-info badge-soft badge-xs">Sebagian</span>
                  {/if}
                </div>
                <p class="text-xs text-base-content/65">
                  {#if item.quantity > 1}{item.quantity} × {formatRupiah(item.unit_price)} · {/if}
                  Ditalangi {item.paid_by_name}
                </p>
              </div>
              <span class="num font-semibold">{formatRupiah(item.total_amount)}</span>
            </div>
          {/each}
        </div>
    </div>

    <!-- Riwayat Pembayaran / Cicilan -->
    {#if data.payments.length > 0}
      <div class="card card-border bg-base-100">
        <div class="card-body gap-2">
          <h2 class="card-title text-base">Riwayat Pembayaran Kamu</h2>
          <div class="flex flex-col gap-1.5">
            {#each data.payments as p (p.id)}
              <div class="flex flex-wrap items-center justify-between gap-2 rounded-box bg-base-200/50 px-3 py-2 text-xs">
                <div>
                  <span class="font-semibold">{formatRupiah(p.amount)}</span>
                  <span class="badge badge-ghost badge-xs ml-1">{PAYMENT_METHOD_LABELS[p.method] ?? p.method}</span>
                  {p.notes ? ` · ${p.notes}` : ''}
                </div>
                <span class="text-base-content/60">{formatDateTimeId(p.paid_at)}</span>
              </div>
            {/each}
          </div>
        </div>
      </div>
    {/if}
  {/if}
</section>
