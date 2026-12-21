<script lang="ts">
  interface Props {
    template: string;
    size?: 'sm' | 'md';
  }

  let { template, size = 'md' }: Props = $props();

  type CatKind = 'soccer' | 'badminton' | 'run' | 'vila' | 'food' | 'gift';

  const kind = $derived.by<CatKind>(() => {
    const t = (template || '').toLowerCase();
    if (t.includes('futsal') || t.includes('soccer') || t.includes('bola')) return 'soccer';
    if (t.includes('badminton') || t.includes('padel') || t.includes('raket')) return 'badminton';
    if (t.includes('lari') || t.includes('run') || t.includes('olahraga')) return 'run';
    if (t.includes('liburan') || t.includes('vila') || t.includes('trip') || t.includes('outing')) return 'vila';
    if (t.includes('makan') || t.includes('bukber') || t.includes('nongkrong')) return 'food';
    return 'gift';
  });

  const bgVar = $derived(
    kind === 'soccer'
      ? 'var(--pt-tile-green)'
      : kind === 'badminton'
        ? 'var(--pt-tile-purple)'
        : kind === 'run'
          ? 'var(--pt-tile-teal)'
          : kind === 'vila'
            ? 'var(--pt-tile-blue)'
            : kind === 'food'
              ? 'var(--pt-tile-amber)'
              : 'var(--pt-tile-peach)',
  );

  const strokeCls = $derived(
    kind === 'soccer'
      ? 'text-success'
      : kind === 'badminton'
        ? 'text-secondary'
        : kind === 'run'
          ? 'text-secondary'
          : kind === 'vila'
            ? 'text-info'
            : kind === 'food'
              ? 'text-warning'
              : 'text-primary',
  );

  const boxCls = $derived(
    size === 'sm'
      ? 'grid h-10 w-10 shrink-0 place-items-center rounded-xl'
      : 'grid h-12 w-12 shrink-0 place-items-center rounded-2xl',
  );
  const svgSize = $derived(size === 'sm' ? 20 : 24);
</script>

<span class={`${boxCls} ${strokeCls}`} style={`background-color: ${bgVar};`} aria-hidden="true">
  <svg
    width={svgSize}
    height={svgSize}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.9"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    {#if kind === 'soccer'}
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7.2 15.8 10 14.3 14.5H9.7L8.2 10 12 7.2Z" />
      <path d="M12 3v4.2M20.5 9.2 15.8 10M17.5 19l-3.2-4.5M6.5 19l3.2-4.5M3.5 9.2 8.2 10" />
    {:else if kind === 'badminton'}
      <path d="M6.5 17.5 16.8 7.2" />
      <ellipse cx="15.2" cy="8.8" rx="4.2" ry="5.8" transform="rotate(45 15.2 8.8)" />
      <path d="M5 19l2.5-2.5" stroke-width="2.4" />
    {:else if kind === 'run'}
      <circle cx="14.5" cy="5.5" r="2" />
      <path d="m6.5 18 4-4.2 3 2.2 3.2-5.5" />
      <path d="m10.5 13.8-2.2-4 5.2-1.2 2.5 2.4" />
    {:else if kind === 'vila'}
      <path d="M3 19 10 7l7 12H3Z" />
      <path d="M13 19l4-6.8L21 19h-8Z" />
      <circle cx="18" cy="6" r="2" />
    {:else if kind === 'food'}
      <path d="M4 12h16a6 6 0 0 1-6 6h-4a6 6 0 0 1-6-6Z" />
      <path d="M7 12V8.5M12 12V7M17 12V9" />
      <path d="M7 20h10" />
    {:else}
      <rect x="4" y="10" width="16" height="10" rx="2" />
      <path d="M2.5 7h19v3h-19V7Z" />
      <path d="M12 7v13" />
      <path d="M12 7c-2-3.2-5-2.2-4 0h4Zm0 0c2-3.2 5-2.2 4 0h-4Z" />
    {/if}
  </svg>
</span>
