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
  }

  let {
    totalItems,
    page = $bindable(1),
    pageSize = $bindable(10),
    pageSizeOptions = [10, 20, 50],
    itemLabel = 'data',
    compact = false,
  }: Props = $props();

  const minOption = $derived(
    pageSizeOptions.length > 0 ? Math.min(...pageSizeOptions, pageSize) : pageSize,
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

  function goTo(next: number) {
    page = clampPage(next, totalItems, pageSize);
  }

  function handlePageSizeChange(e: Event) {
    const nextSize = Number((e.currentTarget as HTMLSelectElement).value);
    if (Number.isFinite(nextSize) && nextSize > 0) {
      pageSize = nextSize;
      page = 1;
    }
  }
</script>

{#if shouldRender}
  <nav
    aria-label={`Navigasi halaman ${itemLabel}`}
    class={compact
      ? 'flex flex-wrap items-center justify-between gap-2 border-t border-base-300/70 bg-base-200/35 px-3.5 py-2.5 text-xs'
      : 'flex flex-wrap items-center justify-between gap-2.5 border-t border-base-300/70 bg-base-200/35 px-4 py-3 text-xs sm:px-5'}
  >
    <p class="num text-base-content/75">
      Menampilkan <strong class="text-base-content">{startDisplay}-{endDisplay}</strong> dari
      <strong class="text-base-content">{totalItems}</strong> {itemLabel}
    </p>

    <div class="flex flex-wrap items-center gap-2">
      {#if pageSizeOptions.length > 1}
        <select
          aria-label={`Jumlah ${itemLabel} per halaman`}
          class="select select-sm min-h-11 rounded-xl border-base-300/90 bg-base-100 pr-8 text-xs num"
          value={pageSize}
          onchange={handlePageSizeChange}
        >
          {#each pageSizeOptions as opt}
            <option value={opt}>{opt} / hal</option>
          {/each}
        </select>
      {/if}

      {#if totalPages > 1}
        <div class="flex items-center gap-1">
          <button
            type="button"
            aria-label="Halaman sebelumnya"
            class="btn btn-ghost btn-sm min-h-11 min-w-11 rounded-xl px-2"
            disabled={safePage <= 1}
            onclick={() => goTo(safePage - 1)}
          >
            <Icon name="arrow-left" size={14} />
          </button>

          {#each tokens as tok, idx (tok === 'ellipsis' ? `e-${idx}` : tok)}
            {#if tok === 'ellipsis'}
              <span class="px-1.5 text-base-content/50" aria-hidden="true">…</span>
            {:else}
              <button
                type="button"
                aria-label={`Halaman ${tok}`}
                aria-current={tok === safePage ? 'page' : undefined}
                class={tok === safePage
                  ? 'btn btn-primary btn-sm num min-h-11 min-w-11 rounded-xl font-semibold'
                  : 'btn btn-ghost btn-sm num min-h-11 min-w-11 rounded-xl font-medium text-base-content/80'}
                onclick={() => goTo(tok)}
              >
                {tok}
              </button>
            {/if}
          {/each}

          <button
            type="button"
            aria-label="Halaman berikutnya"
            class="btn btn-ghost btn-sm min-h-11 min-w-11 rounded-xl px-2"
            disabled={safePage >= totalPages}
            onclick={() => goTo(safePage + 1)}
          >
            <Icon name="arrow-right" size={14} />
          </button>
        </div>
      {/if}
    </div>
  </nav>
{/if}
