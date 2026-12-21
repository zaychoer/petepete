<script lang="ts">
  import Icon from './Icon.svelte';
  import { buildPageTokens, clampPage } from '../lib/pagination';

  interface Props {
    totalItems: number;
    page?: number;
    pageSize?: number;
    pageSizeOptions?: number[];
    itemLabel?: string;
    compact?: boolean;
    standalone?: boolean;
  }

  let {
    totalItems,
    page = $bindable(1),
    pageSize = $bindable(10),
    pageSizeOptions = [10, 20, 50],
    itemLabel = 'data',
    compact = false,
    standalone = false,
  }: Props = $props();

  let navEl = $state<HTMLElement | null>(null);

  // Selalu sertakan pageSize aktif agar <select> tidak pernah kosong (mis. default 15 vs [10, 20, 50])
  const effectivePageSizeOptions = $derived(
    Array.from(new Set([...pageSizeOptions, pageSize]))
      .filter((n) => Number.isFinite(n) && n > 0)
      .sort((a, b) => a - b),
  );
  const minOption = $derived(
    effectivePageSizeOptions.length > 0 ? effectivePageSizeOptions[0] : pageSize,
  );
  const safePage = $derived(clampPage(page, totalItems, pageSize));
  const totalPages = $derived(Math.max(1, Math.ceil(totalItems / Math.max(1, pageSize))));
  const startDisplay = $derived(totalItems === 0 ? 0 : (safePage - 1) * pageSize + 1);
  const endDisplay = $derived(Math.min(safePage * pageSize, totalItems));
  const tokens = $derived(buildPageTokens(safePage, totalPages));
  const shouldRender = $derived(totalItems > minOption || totalPages > 1);

  $effect(() => {
    if (page !== safePage) {
      page = safePage;
    }
  });

  function scrollSiblingListToTop() {
    const prev = navEl?.previousElementSibling;
    if (
      prev instanceof HTMLElement &&
      (prev.classList.contains('pt-scroll-list') || prev.classList.contains('pt-scroll-table'))
    ) {
      const reduced =
        typeof window !== 'undefined' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      prev.scrollTo({ top: 0, behavior: reduced ? 'auto' : 'smooth' });
    }
  }

  function goTo(next: number) {
    const target = clampPage(next, totalItems, pageSize);
    if (target === page) return;
    page = target;
    scrollSiblingListToTop();
  }

  function handlePageSizeChange(e: Event) {
    const nextSize = Number((e.currentTarget as HTMLSelectElement).value);
    if (Number.isFinite(nextSize) && nextSize > 0) {
      pageSize = nextSize;
      page = 1;
      scrollSiblingListToTop();
    }
  }
</script>

{#if shouldRender}
  <nav
    bind:this={navEl}
    aria-label={`Navigasi halaman ${itemLabel}`}
    class={`flex flex-col gap-3 bg-base-200/40 text-xs ${
      standalone ? '' : 'border-t border-base-300/70'
    } ${
      compact
        ? 'px-3.5 py-3'
        : 'px-4 py-3 sm:flex-row sm:items-center sm:justify-between sm:px-5'
    }`}
  >
    <!-- Info Rentang + Pilihan Jumlah per Halaman (Selalu ringkas & sejajar) -->
    <div
      class={compact
        ? 'flex flex-wrap items-center justify-between gap-2.5'
        : 'flex flex-wrap items-center justify-between gap-2.5 sm:justify-start'}
    >
      <p class="num text-base-content/75">
        <span class="hidden sm:inline">Menampilkan </span>
        <strong class="font-semibold text-base-content">{startDisplay}-{endDisplay}</strong>
        {' '}dari{' '}
        <strong class="font-semibold text-base-content">{totalItems}</strong>
        {' '}{itemLabel}
      </p>

      {#if effectivePageSizeOptions.length > 1}
        <select
          aria-label={`Jumlah ${itemLabel} per halaman`}
          class="select select-sm num min-h-11 w-auto min-w-[6.25rem] shrink-0 rounded-xl bg-base-100 pl-3 pr-8 text-xs font-medium text-base-content"
          value={pageSize}
          onchange={handlePageSizeChange}
        >
          {#each effectivePageSizeOptions as opt (opt)}
            <option value={opt}>{opt} / hal</option>
          {/each}
        </select>
      {/if}
    </div>

    {#if totalPages > 1}
      <!-- Mode Ringkas: Mobile (< 640px) & Kartu Sempit (compact) -> 0px overflow bahkan 100+ halaman -->
      <div
        class={compact
          ? 'pt-pager-track grid w-full grid-cols-[auto_1fr_auto] items-center gap-1'
          : 'pt-pager-track grid w-full grid-cols-[auto_1fr_auto] items-center gap-1 sm:hidden'}
      >
        <button
          type="button"
          aria-label="Halaman sebelumnya"
          class="pt-pager-btn pt-pager-btn-step px-2.5"
          disabled={safePage <= 1}
          onclick={() => goTo(safePage - 1)}
        >
          <Icon name="arrow-left" size={15} />
        </button>

        <span class="num text-center text-xs font-semibold text-base-content/85">
          Hal <strong class="font-bold text-base-content">{safePage}</strong> / {totalPages}
        </span>

        <button
          type="button"
          aria-label="Halaman berikutnya"
          class="pt-pager-btn pt-pager-btn-step px-2.5"
          disabled={safePage >= totalPages}
          onclick={() => goTo(safePage + 1)}
        >
          <Icon name="arrow-right" size={15} />
        </button>
      </div>

      <!-- Mode Penuh: Desktop (>= 640px, non-compact) -> Rel bernomor taktil -->
      {#if !compact}
        <div class="pt-pager-track hidden shrink-0 items-center gap-0.5 sm:inline-flex">
          <button
            type="button"
            aria-label="Halaman sebelumnya"
            title="Halaman sebelumnya"
            class="pt-pager-btn"
            disabled={safePage <= 1}
            onclick={() => goTo(safePage - 1)}
          >
            <Icon name="arrow-left" size={15} />
          </button>

          {#each tokens as tok, idx (tok === 'ellipsis' ? `e-${idx}` : tok)}
            {#if tok === 'ellipsis'}
              <span
                class="inline-flex min-w-7 select-none items-center justify-center text-xs font-medium text-base-content/65"
                aria-hidden="true"
              >
                …
              </span>
            {:else}
              <button
                type="button"
                aria-label={`Halaman ${tok}`}
                aria-current={tok === safePage ? 'page' : undefined}
                class="pt-pager-btn num px-2"
                onclick={() => goTo(tok)}
              >
                {tok}
              </button>
            {/if}
          {/each}

          <button
            type="button"
            aria-label="Halaman berikutnya"
            title="Halaman berikutnya"
            class="pt-pager-btn"
            disabled={safePage >= totalPages}
            onclick={() => goTo(safePage + 1)}
          >
            <Icon name="arrow-right" size={15} />
          </button>
        </div>
      {/if}
    {/if}
  </nav>
{/if}
