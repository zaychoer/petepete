<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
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
  import { buildWaUrl } from '../lib/whatsapp';
  import Icon from '../components/Icon.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';
  import Toast from '../components/Toast.svelte';
  import { drawerReveal } from '../lib/motion';

  interface Props {
    billToken: string;
  }
  let { billToken }: Props = $props();

  let loading = $state(true);
  let refreshing = $state(false);
  let error = $state<string | null>(null);
  let data = $state<PublicBillPayload | null>(null);
  let copiedKey = $state<string | null>(null);
  let copyError = $state<string | null>(null);
  let toastText = $state<string | null>(null);
  let showRevisionHistory = $state(false);

  let copiedTimer: ReturnType<typeof setTimeout> | null = null;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let lastFetchedAt = 0;
  const previousTitle = typeof document !== 'undefined' ? document.title : 'Tagihan Patungan : Petepete';

  function showToast(msg: string) {
    if (toastTimer) clearTimeout(toastTimer);
    toastText = msg;
    toastTimer = setTimeout(() => {
      if (toastText === msg) toastText = null;
    }, 2400);
  }

  async function loadBill(silent = false) {
    const reqToken = billToken;
    if (!silent) {
      loading = !data;
    } else {
      refreshing = true;
    }
    error = null;
    try {
      const res = await apiRequest<PublicBillPayload>(`/api/public/bills/${reqToken}`);
      if (reqToken !== billToken) return;
      data = res;
      lastFetchedAt = Date.now();
      if (typeof document !== 'undefined') {
        document.title = `${res.session_title} (${res.group_name}) : Petepete`;
      }
    } catch (err) {
      if (reqToken !== billToken) return;
      if (!silent || !data) {
        error = err instanceof ApiClientError ? err.message : 'Tautan tagihan tidak dapat dimuat.';
      }
    } finally {
      if (reqToken === billToken) {
        loading = false;
        refreshing = false;
      }
    }
  }

  $effect(() => {
    const currentToken = billToken;
    if (currentToken) {
      untrack(() => {
        data = null;
        copyError = null;
        copiedKey = null;
        showRevisionHistory = false;
        void loadBill(false);
      });
    }
  });

  $effect(() => {
    if (typeof document === 'undefined') return;
    const onVisible = () => {
      if (document.visibilityState === 'visible' && data && Date.now() - lastFetchedAt > 5000) {
        void loadBill(true);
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

  function cleanAccountNumber(num: string): string {
    const digits = num.replace(/\D/g, '');
    return digits || num.trim();
  }

  const coveredAmount = $derived(
    data ? data.bill.paid_amount + data.bill.fifo_credit_applied : 0,
  );
  const payPercent = $derived(
    data && data.bill.amount_due > 0
      ? Math.min(100, Math.round((coveredAmount / data.bill.amount_due) * 100))
      : 100,
  );
  const dateRangeLabel = $derived.by(() => {
    if (!data) return '';
    const startStr = formatDateId(data.starts_at);
    if (!data.ends_at) return startStr;
    const endStr = formatDateId(data.ends_at);
    return endStr !== startStr ? `${startStr} - ${endStr}` : startStr;
  });
  const latestPayment = $derived.by(() => {
    if (!data || data.payments.length === 0) return null;
    return data.payments[data.payments.length - 1];
  });
  const isCoveredByTalangan = $derived(
    Boolean(
      data &&
        data.bill.status === 'paid' &&
        data.bill.paid_amount === 0 &&
        (data.bill.credit_applied > 0 || data.bill.fifo_credit_applied > 0),
    ),
  );
  const hasDeductionsOrPayments = $derived(
    Boolean(
      data &&
        (data.bill.credit_applied > 0 ||
          data.bill.fifo_credit_applied > 0 ||
          data.bill.paid_amount > 0),
    ),
  );
  const waConfirmHref = $derived.by(() => {
    if (!data?.payment_instructions?.host_wa_opt_in) return null;
    const amountText = formatRupiah(data.bill.remaining_due);
    const msg =
      data.bill.status === 'partial'
        ? `Halo kak, saya ${data.bill.display_name} sudah transfer pelunasan patungan ${data.session_title} (${data.group_name}) sebesar ${amountText}. Berikut bukti transfernya, mohon dicek ya!`
        : `Halo kak, saya ${data.bill.display_name} sudah transfer patungan ${data.session_title} (${data.group_name}) sebesar ${amountText}. Berikut bukti transfernya, mohon dicek ya!`;
    return buildWaUrl(msg, data.payment_instructions.host_wa_opt_in);
  });
</script>

<section class="mx-auto flex w-full min-w-0 max-w-xl flex-col gap-4 py-2 sm:py-4">
  {#if loading}
    <div
      class="flex w-full flex-col gap-4"
      role="status"
      aria-busy="true"
      aria-label="Memuat rincian tagihan"
    >
      <div class="skeleton h-48 w-full rounded-box"></div>
      <div class="skeleton h-44 w-full rounded-box"></div>
      <div class="skeleton h-40 w-full rounded-box"></div>
    </div>
  {:else if error || !data}
    <div role="alert" class="pt-inset-group p-5 flex flex-col gap-4">
      <div class="flex items-start gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-error/12 text-error">
          <Icon name="alert" size={20} />
        </div>
        <div class="min-w-0 flex-1">
          <h1 class="font-display text-lg font-bold text-base-content">Tagihan tidak dapat dimuat</h1>
          <p class="mt-1 text-sm text-base-content/75">
            {error ?? 'Tautan tagihan tidak ditemukan atau sudah tidak berlaku.'}
          </p>
          <p class="mt-1.5 text-xs text-base-content/70">
            Periksa koneksi internetmu, atau minta tautan tagihan terbaru ke Host grup.
          </p>
        </div>
      </div>
      <div class="flex justify-end">
        <button
          type="button"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold gap-1.5 sm:w-auto"
          onclick={() => loadBill(false)}
        >
          <Icon name="refresh" size={15} />
          <span>Coba Lagi</span>
        </button>
      </div>
    </div>
  {:else}
    <!-- Kartu 1: Ringkasan Tagihan & Rincian Hitungan -->
    <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
      <!-- Header Grup & Sesi -->
      <div class="px-5 py-4 flex flex-col gap-2.5">
        <div class="flex flex-col gap-2.5 sm:flex-row sm:items-start sm:justify-between">
          <div class="min-w-0 flex-1">
            <h1 class="text-2xl font-bold leading-tight text-base-content">{data.session_title}</h1>
            <p class="mt-1.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-xs text-base-content/75">
              <span class="font-semibold text-base-content/90">{data.group_name}</span>
              <span aria-hidden="true">·</span>
              <span class="inline-flex items-center gap-1">
                <Icon name="calendar" size={13} class="shrink-0" />
                <time datetime={data.starts_at}>{dateRangeLabel}</time>
              </span>
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-1.5 shrink-0">
            {#if (data.revision_count ?? 0) > 0}
              <span class="badge badge-secondary badge-soft badge-sm font-semibold num">
                Revisi #{data.revision_count}
              </span>
            {/if}
            {#if data.bill.status === 'paid'}
              <span class="badge badge-success badge-soft badge-sm gap-1 font-semibold">
                <Icon name="check" size={12} />
                Lunas
              </span>
            {:else if data.bill.status === 'partial'}
              <span class="badge badge-info badge-soft badge-sm gap-1 font-semibold">
                <Icon name="clock" size={12} />
                Cicilan
              </span>
            {:else if data.bill.status === 'void'}
              <span class="badge badge-error badge-soft badge-sm gap-1 font-semibold">
                <Icon name="x" size={12} />
                Dibatalkan
              </span>
            {:else}
              <span class="badge badge-warning badge-soft badge-sm gap-1 font-semibold">
                <Icon name="circle-dot" size={12} />
                Menunggu
              </span>
            {/if}
          </div>
        </div>

        {#if data.bill.status === 'unpaid' || data.bill.status === 'partial'}
          <div class="flex items-center justify-between gap-2 pt-0.5">
            <span class="text-xs text-base-content/70">Status tagihan diperbarui otomatis saat kamu kembali ke halaman ini.</span>
            <button
              type="button"
              aria-label="Perbarui status tagihan"
              class="btn btn-ghost min-h-11 shrink-0 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
              disabled={refreshing}
              onclick={() => loadBill(true)}
            >
              <Icon name="refresh" size={14} class={refreshing ? 'animate-spin' : ''} />
              <span>{refreshing ? 'Memuat…' : 'Perbarui'}</span>
            </button>
          </div>
        {/if}
      </div>

      <!-- Identitas Peserta & Nominal Utama -->
      <div class="px-5 py-4 flex flex-col gap-3">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
          <div class="min-w-0">
            <p class="text-xs text-base-content/70">Tagihan atas nama</p>
            <div class="mt-0.5 flex flex-wrap items-center gap-1.5">
              <p class="text-lg font-bold text-base-content">{data.bill.display_name}</p>
              {#if data.bill.is_custom}
                <span class="badge badge-info badge-soft badge-sm">Biaya Kustom</span>
              {:else if data.bill.weight_centi !== 100}
                <span class="badge badge-neutral badge-soft badge-sm">Porsi {formatWeight(data.bill.weight_centi)}</span>
              {/if}
            </div>
          </div>

          <div class="text-left sm:text-right shrink-0">
            {#if data.bill.status === 'void'}
              <p class="text-xs text-base-content/70">Nominal Dibatalkan</p>
              <p class="num text-2xl font-extrabold text-base-content/50 line-through">
                {formatRupiah(data.bill.amount_due)}
              </p>
            {:else if data.bill.status === 'paid'}
              <p class="text-xs text-base-content/70">Sisa Tagihan</p>
              <p class="num text-2xl font-extrabold text-success">{formatRupiah(0)}</p>
            {:else}
              <p class="text-xs text-base-content/70">Sisa yang Perlu Ditransfer</p>
              <p class="num text-2xl font-extrabold text-warning">{formatRupiah(data.bill.remaining_due)}</p>
            {/if}
          </div>
        </div>

        <!-- Penegasan Status Khusus: Void / Lunas / Progres Cicilan -->
        {#if data.bill.status === 'void'}
          <div role="status" class="rounded-xl bg-error/10 px-4 py-3 text-xs text-base-content flex items-start gap-2.5">
            <Icon name="alert" size={16} class="text-error mt-0.5 shrink-0" />
            <div class="min-w-0 flex flex-col gap-1">
              <p>
                {#if data.latest_revision?.new_status === 'void'}
                  <strong>Tidak ikut patungan (dikeluarkan pada Revisi #{data.latest_revision.revision_no}).</strong> Kamu tidak perlu melakukan transfer untuk tagihan ini.
                {:else}
                  <strong>Tagihan ini dibatalkan oleh Host.</strong> Kamu tidak perlu melakukan transfer untuk tagihan ini.
                {/if}
              </p>
              {#if data.bill.paid_amount > 0}
                <p class="text-base-content/80 num">
                  Pembayaranmu sebelumnya sebesar <strong>{formatRupiah(data.bill.paid_amount)}</strong> tetap tercatat aman sebagai saldo kredit yang perlu diganti oleh Host.
                </p>
              {/if}
            </div>
          </div>
        {:else if data.bill.status === 'paid'}
          <div role="status" class="pt-piko-banner rounded-xl px-4 py-3.5 text-xs flex items-center gap-3.5">
            <img
              src="/brand/sukses.webp"
              alt="Tagihan Lunas"
              width="56"
              height="56"
              class="h-14 w-14 shrink-0 object-contain"
              decoding="async"
            />
            <div class="min-w-0">
              <p class="font-display font-bold text-sm text-[var(--pt-piko-ink)] flex items-center gap-1.5">
                <Icon name="check-circle" size={16} class="shrink-0" />
                <span>Tagihan Lunas Tercatat!</span>
              </p>
              <p class="mt-0.5 text-[var(--pt-piko-ink)]/85 leading-relaxed">
                {#if isCoveredByTalangan}
                  Bagian patunganmu tertutup penuh oleh talangan atau kredit kamu di grup ini.
                {:else if latestPayment}
                  Pembayaran terakhir dicatat Host pada <time datetime={latestPayment.paid_at}>{formatDateTimeId(latestPayment.paid_at)}</time>. Terima kasih sudah melunasi!
                {:else}
                  Pembayaranmu sudah dikonfirmasi lunas oleh Host. Terima kasih!
                {/if}
              </p>
            </div>
          </div>
        {:else if data.bill.amount_due > 0 && coveredAmount > 0}
          <div class="flex flex-col gap-1.5 pt-0.5">
            <div class="flex items-center justify-between gap-2 text-xs text-base-content/75 num">
              <span>Tertutup {formatRupiah(coveredAmount)} dari {formatRupiah(data.bill.amount_due)}</span>
              <span class="font-semibold">{payPercent}%</span>
            </div>
            <progress
              class="progress progress-primary w-full"
              value={payPercent}
              max="100"
              aria-label={`Progres pelunasan tagihan ${payPercent} persen`}
            ></progress>
          </div>
        {/if}

        <!-- Saldo Kredit / Perlu Diganti (jika ada kelebihan bayar atau talangan) -->
        {#if (data.member_credit_balance ?? 0) > 0}
          <div role="status" class="rounded-xl bg-success/10 px-4 py-3 text-xs text-base-content flex items-start gap-2.5">
            <Icon name="wallet" size={16} class="text-success mt-0.5 shrink-0" />
            <div class="min-w-0">
              <p class="font-semibold text-success num">
                Kelebihan {formatRupiah(data.member_credit_balance ?? 0)} masuk Saldo Kredit / Perlu Diganti
              </p>
              <p class="mt-0.5 text-base-content/75">
                Saldo ini akan diganti oleh Bendahara atau otomatis memotong tagihanmu pada sesi berikutnya.
              </p>
            </div>
          </div>
        {/if}

        <!-- Banner Transparansi Revisi Tagihan (khusus pemilik tagihan ini, bebas PII) -->
        {#if (data.revision_count ?? 0) > 0 && data.latest_revision}
          {@const rev = data.latest_revision}
          <div class="rounded-xl bg-primary/8 px-4 py-3 text-xs text-base-content flex flex-col gap-1.5">
            <div class="flex flex-wrap items-center justify-between gap-1.5">
              <span class="font-semibold text-primary inline-flex items-center gap-1.5">
                <Icon name="sliders" size={13} />
                <span>Diperbarui · Revisi #{rev.revision_no}</span>
              </span>
              <time datetime={rev.created_at} class="text-base-content/70">
                {formatDateTimeId(rev.created_at)}
              </time>
            </div>
            <p class="text-base-content/85">Alasan: {rev.reason}</p>
            {#if rev.prev_share !== rev.new_share}
              <p class="text-base-content/80 num">
                Bagian kamu: <span class="whitespace-nowrap">{formatRupiah(rev.prev_share)}</span> → <strong class="whitespace-nowrap text-base-content">{formatRupiah(rev.new_share)}</strong>
                <span class="whitespace-nowrap">({rev.share_delta > 0 ? '+' : ''}{formatRupiah(rev.share_delta)})</span>
              </p>
            {/if}
            {#if rev.prev_talangan !== rev.new_talangan}
              <p class="text-base-content/80 num">
                Talangan kamu: {formatRupiah(rev.prev_talangan)} → <strong class="text-base-content">{formatRupiah(rev.new_talangan)}</strong>
              </p>
            {/if}

            {#if (data.revision_history?.length ?? 0) > 1}
              <div class="pt-1">
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 -ml-2 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
                  aria-expanded={showRevisionHistory}
                  aria-controls="pb-revision-history"
                  onclick={() => (showRevisionHistory = !showRevisionHistory)}
                >
                  <span>Lihat riwayat revisi ({data.revision_history?.length})</span>
                  <Icon
                    name="chevron-down"
                    size={13}
                    class={showRevisionHistory ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                  />
                </button>
                {#if showRevisionHistory && data.revision_history}
                  <div
                    id="pb-revision-history"
                    class="mt-2 rounded-lg bg-base-100/80 divide-y divide-base-300/60"
                    transition:drawerReveal
                  >
                    {#each data.revision_history as item (item.revision_no)}
                      <div class="px-3 py-2 flex flex-col gap-0.5 text-xs">
                        <div class="flex flex-wrap items-center justify-between gap-1">
                          <span class="font-semibold text-base-content">Revisi #{item.revision_no}</span>
                          <time datetime={item.created_at} class="text-base-content/65">
                            {formatDateTimeId(item.created_at)}
                          </time>
                        </div>
                        <p class="text-base-content/80">{item.reason}</p>
                        {#if item.prev_share !== item.new_share}
                          <p class="text-base-content/70 num">
                            Bagian: {formatRupiah(item.prev_share)} → {formatRupiah(item.new_share)}
                          </p>
                        {/if}
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Alur Hitung Patungan (Tanpa Jargon FIFO) -->
      <div class="px-5 py-4 flex flex-col gap-2">
        <div class="grid grid-cols-[1fr_auto] items-baseline gap-x-4 gap-y-1.5 text-xs">
          <span class="text-base-content/75">Bagian patungan</span>
          <span class="num text-right font-medium text-base-content">{formatRupiah(data.bill.share)}</span>

          {#if data.bill.credit_applied > 0}
            <span class="text-base-content/75">Dipotong talangan / kredit</span>
            <span class="num text-right font-medium text-success">-{formatRupiah(data.bill.credit_applied)}</span>

            <span class="font-medium text-base-content/85">Tagihan bersih</span>
            <span class="num text-right font-semibold text-base-content">{formatRupiah(data.bill.amount_due)}</span>
          {/if}

          {#if data.bill.fifo_credit_applied > 0}
            <span class="text-base-content/75">Dipotong dari talangan di sesi lain</span>
            <span class="num text-right font-medium text-success">-{formatRupiah(data.bill.fifo_credit_applied)}</span>
          {/if}

          {#if data.bill.paid_amount > 0}
            <span class="text-base-content/75">Sudah kamu bayar</span>
            <span class="num text-right font-medium text-success">-{formatRupiah(data.bill.paid_amount)}</span>
          {/if}

          {#if data.bill.status !== 'void' && data.bill.status !== 'paid' && hasDeductionsOrPayments}
            <span class="pt-1.5 border-t border-base-300/70 font-semibold text-base-content">Sisa yang perlu ditransfer</span>
            <span class="pt-1.5 border-t border-base-300/70 num text-right font-bold text-warning">
              {formatRupiah(data.bill.remaining_due)}
            </span>
          {/if}
        </div>

        {#if data.rounding_unit > 1}
          <p class="pt-1 text-xs text-base-content/70">
            Pembulatan ke atas per <span class="num font-medium text-base-content/85">{formatRupiah(data.rounding_unit)}</span> otomatis masuk ke Kas Grup.
          </p>
        {/if}
      </div>
    </div>

    <!-- Kartu 2: Tiket Transfer Cepat (Nominal + Rekening + Konfirmasi WA dalam Satu Blok) -->
    {#if data.bill.status !== 'void' && data.bill.status !== 'paid'}
      <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
        <!-- Strip Nominal Transfer Co-located -->
        <div class="px-5 py-4 flex flex-col gap-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h2 class="font-display text-base font-bold text-base-content">Instruksi Pembayaran</h2>
            <span class="text-xs text-base-content/70">Salin nominal lalu nomor tujuan</span>
          </div>

          {#if data.bill.remaining_due > 0}
            <div class="flex flex-nowrap items-center justify-between gap-3 rounded-xl bg-base-200/70 px-4 py-3">
              <div class="min-w-0">
                <p class="text-xs text-base-content/70">Nominal Transfer</p>
                <p class="num text-xl font-extrabold text-warning">{formatRupiah(data.bill.remaining_due)}</p>
              </div>
              <button
                type="button"
                class="btn btn-outline min-h-11 shrink-0 rounded-xl px-4 text-xs font-semibold gap-1.5"
                onclick={() =>
                  copyText(
                    'amount',
                    String(data!.bill.remaining_due),
                    `Nominal ${formatRupiah(data!.bill.remaining_due)} disalin`,
                  )}
              >
                <SwapIcon active={copiedKey === 'amount'} idleIcon="copy" size={14} />
                <span>{copiedKey === 'amount' ? 'Disalin' : 'Salin Nominal'}</span>
              </button>
            </div>
          {/if}

          {#if copyError}
            <div role="alert" class="alert alert-error alert-soft text-xs">
              <Icon name="alert" size={15} class="shrink-0" />
              <span>{copyError}</span>
            </div>
          {/if}
        </div>

        <!-- Daftar Rekening / E-Wallet (Hairline Dividers, Tanpa Nested Bordered Boxes) -->
        {#if data.payment_instructions && data.payment_instructions.accounts.length > 0}
          <div class="divide-y divide-base-300/70">
            {#each data.payment_instructions.accounts as acc, idx}
              {@const cleanNum = cleanAccountNumber(acc.number)}
              <div class="flex flex-nowrap items-center justify-between gap-3 px-5 py-3.5">
                <div class="min-w-0 flex-1">
                  <p class="text-xs font-semibold text-base-content/70">{acc.label}</p>
                  <button
                    type="button"
                    aria-label={`Salin nomor ${acc.label} ${acc.number}`}
                    class="inline-flex min-h-11 items-center font-mono num text-base font-bold text-base-content text-left hover:text-primary transition-colors break-all"
                    onclick={() => copyText(`acc_${idx}`, cleanNum, `Nomor ${acc.label} disalin`)}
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
                  onclick={() => copyText(`acc_${idx}`, cleanNum, `Nomor ${acc.label} disalin`)}
                >
                  <SwapIcon active={copiedKey === `acc_${idx}`} idleIcon="copy" size={14} />
                  <span>{copiedKey === `acc_${idx}` ? 'Disalin' : 'Salin Nomor'}</span>
                </button>
              </div>
            {/each}
          </div>
        {:else}
          <div class="px-5 py-4 text-sm text-base-content/75">
            Host belum menambahkan nomor rekening atau e-wallet. Tanyakan langsung nomor tujuan transfer ke Host grup.
          </div>
        {/if}

        <!-- Catatan Host, Konfirmasi WhatsApp & Disclaimer Non-Kustodian -->
        <div class="px-5 py-4 flex flex-col gap-3">
          {#if data.payment_instructions?.note}
            <p class="flex items-start gap-2 rounded-xl bg-base-200/70 px-3.5 py-2.5 text-xs text-base-content/85">
              <Icon name="info" size={15} class="text-primary mt-0.5 shrink-0" />
              <span>{data.payment_instructions.note}</span>
            </p>
          {/if}

          {#if waConfirmHref}
            <div class="flex flex-col gap-2">
              <p class="text-xs text-base-content/75">
                Setelah transfer, kirim bukti transfer ke Host lewat WhatsApp agar tagihanmu segera ditandai Lunas.
              </p>
              <a
                href={waConfirmHref}
                target="_blank"
                rel="noopener noreferrer"
                class="btn btn-success min-h-11 w-full rounded-xl font-semibold gap-1.5"
              >
                <Icon name="message" size={16} />
                <span>Konfirmasi Bayar via WhatsApp</span>
              </a>
            </div>
          {:else}
            <p class="text-xs text-base-content/75">
              Setelah transfer, kirim bukti transfer langsung ke Host grup agar status tagihanmu diperbarui menjadi Lunas.
            </p>
          {/if}

          <p class="text-xs text-base-content/75 leading-relaxed">
            Petepete hanya mencatat pembagian biaya dan tidak menampung dana. Pembayaran dilakukan langsung ke rekening Host.
          </p>
        </div>
      </div>
    {/if}

    <!-- Kartu 3: Rincian Pos Biaya Sesi (Hairline List, Harga Tetap Lurus Kanan di 390px) -->
    <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
      <div class="px-5 py-4 flex flex-col gap-2">
        <div class="flex flex-nowrap items-baseline justify-between gap-3">
          <h2 class="font-display text-base font-bold text-base-content">Rincian Pos Biaya Sesi</h2>
          <span class="num shrink-0 text-xs font-semibold text-base-content/75">
            Total {formatRupiah(data.total_session_cost)}
          </span>
        </div>
        {#if data.bill.is_custom}
          <p class="flex items-start gap-1.5 text-xs text-info">
            <Icon name="info" size={14} class="mt-0.5 shrink-0" />
            <span>Nominal patunganmu ditetapkan sebagai <strong>Biaya Kustom ({formatRupiah(data.bill.share)})</strong> oleh Host.</span>
          </p>
        {/if}
      </div>

      {#if data.cost_items.length === 0}
        <p class="px-5 py-4 text-sm text-base-content/70">
          Belum ada rincian pos biaya tercatat untuk sesi ini.
        </p>
      {:else}
        <div class="divide-y divide-base-300/70">
          {#each data.cost_items as item (item.id)}
            <div class="flex flex-nowrap items-start justify-between gap-3 px-5 py-3.5">
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="text-sm font-semibold text-base-content">{item.label}</span>
                  {#if item.scope === 'subset'}
                    <span class="badge badge-info badge-soft badge-sm">Patungan sebagian</span>
                  {/if}
                </div>
                <p class="mt-0.5 text-xs text-base-content/70">
                  {item.category}
                  {#if item.quantity > 1} · {item.quantity} × {formatRupiah(item.unit_price)}{/if}
                  · Ditalangi {item.paid_by_name}
                </p>
                {#if item.notes}
                  <p class="mt-1 text-xs text-base-content/75">{item.notes}</p>
                {/if}
              </div>
              <span class="num shrink-0 whitespace-nowrap text-right text-sm font-semibold text-base-content">
                {formatRupiah(item.total_amount)}
              </span>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Kartu 4: Riwayat Pembayaran Kamu (Apple Inset Group, Tanpa .card.card-border) -->
    {#if data.payments.length > 0}
      <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
        <div class="px-5 py-4">
          <h2 class="font-display text-base font-bold text-base-content">Riwayat Pembayaran Kamu</h2>
        </div>
        <div class="divide-y divide-base-300/70">
          {#each data.payments as p (p.id)}
            <div class="flex flex-nowrap items-start justify-between gap-3 px-5 py-3.5 text-xs">
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="num text-sm font-semibold text-base-content">{formatRupiah(p.amount)}</span>
                  <span class="text-base-content/75">· {PAYMENT_METHOD_LABELS[p.method] ?? p.method}</span>
                </div>
                {#if p.notes}
                  <p class="mt-0.5 text-base-content/75">{p.notes}</p>
                {/if}
              </div>
              <time datetime={p.paid_at} class="shrink-0 text-right text-base-content/70">
                {formatDateTimeId(p.paid_at)}
              </time>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  {/if}

  <Toast message={toastText} />
</section>
