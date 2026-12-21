<script lang="ts">
  export type IconName =
    | 'brand'
    | 'home'
    | 'coin'
    | 'eye-off'
    | 'arrow-down-left'
    | 'arrow-up-right'
    | 'arrow-left'
    | 'arrow-right'
    | 'check'
    | 'check-circle'
    | 'clock'
    | 'circle-dot'
    | 'alert'
    | 'info'
    | 'x'
    | 'plus'
    | 'minus'
    | 'trash'
    | 'copy'
    | 'link'
    | 'message'
    | 'image'
    | 'download'
    | 'share'
    | 'bell'
    | 'users'
    | 'calendar'
    | 'receipt'
    | 'wallet'
    | 'sliders'
    | 'refresh'
    | 'archive'
    | 'logout'
    | 'user'
    | 'eye'
    | 'shield'
    | 'rotate-ccw'
    | 'star'
    | 'mail'
    | 'send'
    | 'chevron-down'
    | 'sun'
    | 'moon'
    | 'search';

  interface Props {
    name: IconName;
    size?: number;
    class?: string;
  }

  let { name, size = 16, class: className = '' }: Props = $props();
</script>

{#if name === 'brand'}
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    aria-hidden="true"
    class={`shrink-0 ${className}`}
  >
    <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" stroke="currentColor" stroke-width="1.9" />
    <path d="M12 6.5v11" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" />
    <path
      d="M7.5 10.25h9M7.5 13.75h9"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
    />
  </svg>
{:else}
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.85"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    class={`shrink-0 ${className}`}
  >
    {#if name === 'home'}
      <path d="M3 10.5 12 3l9 7.5V20a1.5 1.5 0 0 1-1.5 1.5H15v-7h-6v7H4.5A1.5 1.5 0 0 1 3 20v-9.5Z" />
    {:else if name === 'coin'}
      <circle cx="12" cy="12" r="9.5" />
      <path d="M14.5 8.5h-3.2a1.8 1.8 0 0 0 0 3.6h1.6a1.8 1.8 0 0 1 0 3.6H9.5" />
      <path d="M12 6.8v1.7M12 15.7v1.6" />
    {:else if name === 'eye-off'}
      <path d="M3 3l18 18" />
      <path d="M10.6 10.6a2.5 2.5 0 0 0 2.8 2.8" />
      <path d="M9.9 5.1A10.4 10.4 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-4 4.8" />
      <path d="M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a10 10 0 0 0 4-.8" />
    {:else if name === 'arrow-down-left'}
      <path d="M18 6 6 18" />
      <path d="M6 8v10h10" />
    {:else if name === 'arrow-up-right'}
      <path d="M6 18 18 6" />
      <path d="M8 6h10v10" />
    {:else if name === 'arrow-left'}
      <path d="M19 12H5" />
      <path d="m12 19-7-7 7-7" />
    {:else if name === 'arrow-right'}
      <path d="M5 12h14" />
      <path d="m12 5 7 7-7 7" />
    {:else if name === 'check'}
      <path d="M20 6 9 17l-5-5" />
    {:else if name === 'check-circle'}
      <circle cx="12" cy="12" r="9.5" />
      <path d="m8.5 12.25 2.4 2.4 4.8-5.1" />
    {:else if name === 'clock'}
      <circle cx="12" cy="12" r="9.5" />
      <path d="M12 7v5l3.2 2" />
    {:else if name === 'circle-dot'}
      <circle cx="12" cy="12" r="9.5" />
      <circle cx="12" cy="12" r="2.75" fill="currentColor" stroke="none" />
    {:else if name === 'alert'}
      <path d="M10.3 3.9 2.6 17.5a2 2 0 0 0 1.7 3h15.4a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z" />
      <path d="M12 9.5v4" />
      <path d="M12 17h.01" />
    {:else if name === 'info'}
      <circle cx="12" cy="12" r="9.5" />
      <path d="M12 16v-4" />
      <path d="M12 8h.01" />
    {:else if name === 'x'}
      <path d="M18 6 6 18" />
      <path d="m6 6 12 12" />
    {:else if name === 'plus'}
      <path d="M12 5v14" />
      <path d="M5 12h14" />
    {:else if name === 'minus'}
      <path d="M5 12h14" />
    {:else if name === 'trash'}
      <path d="M3 6h18" />
      <path d="M8 6V4.5A1.5 1.5 0 0 1 9.5 3h5A1.5 1.5 0 0 1 16 4.5V6" />
      <path d="M19 6v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
    {:else if name === 'copy'}
      <rect width="13" height="13" x="9" y="9" rx="2" />
      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
    {:else if name === 'link'}
      <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
      <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
    {:else if name === 'message'}
      <path d="M21 11.5a8.4 8.4 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.4 8.4 0 0 1-3.8-.9L3 21l1.9-5.7a8.4 8.4 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.4 8.4 0 0 1 3.8-.9h.5a8.5 8.5 0 0 1 8 8v.5Z" />
    {:else if name === 'image'}
      <rect width="18" height="18" x="3" y="3" rx="2.5" />
      <circle cx="9" cy="9" r="1.75" />
      <path d="m21 15-4.5-4.5a1.8 1.8 0 0 0-2.55 0L6 18.5" />
    {:else if name === 'download'}
      <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
      <path d="m7 10 5 5 5-5" />
      <path d="M12 15V3" />
    {:else if name === 'share'}
      <path d="M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8" />
      <path d="m16 6-4-4-4 4" />
      <path d="M12 2v13" />
    {:else if name === 'bell'}
      <path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" />
      <path d="M10.3 21a1.94 1.94 0 0 0 3.4 0" />
    {:else if name === 'users'}
      <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
      <circle cx="9" cy="7" r="3.5" />
      <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
      <path d="M16 3.13a3.5 3.5 0 0 1 0 6.75" />
    {:else if name === 'calendar'}
      <rect width="18" height="18" x="3" y="4" rx="2.5" />
      <path d="M16 2v4" />
      <path d="M8 2v4" />
      <path d="M3 10h18" />
    {:else if name === 'receipt'}
      <path d="M4 3v18l2.5-1.5L9 21l3-1.5L15 21l2.5-1.5L20 21V3l-2.5 1.5L15 3l-3 1.5L9 3 6.5 4.5 4 3Z" />
      <path d="M8 9h8" />
      <path d="M8 13h5" />
    {:else if name === 'wallet'}
      <path d="M19 7V5a2 2 0 0 0-2-2H5a2 2 0 0 0 0 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5" />
      <path d="M17 14h.01" />
    {:else if name === 'sliders'}
      <path d="M4 6h16" />
      <path d="M4 12h16" />
      <path d="M4 18h16" />
      <circle cx="9" cy="6" r="2" fill="var(--color-base-100)" />
      <circle cx="15" cy="12" r="2" fill="var(--color-base-100)" />
      <circle cx="10" cy="18" r="2" fill="var(--color-base-100)" />
    {:else if name === 'refresh'}
      <path d="M21 12a9 9 0 1 1-2.64-6.36" />
      <path d="M21 3v6h-6" />
    {:else if name === 'archive'}
      <rect width="20" height="5" x="2" y="3" rx="1" />
      <path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" />
      <path d="M10 12h4" />
    {:else if name === 'logout'}
      <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
      <path d="m16 17 5-5-5-5" />
      <path d="M21 12H9" />
    {:else if name === 'user'}
      <circle cx="12" cy="8" r="4" />
      <path d="M4 20a8 8 0 0 1 16 0" />
    {:else if name === 'eye'}
      <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z" />
      <circle cx="12" cy="12" r="3" />
    {:else if name === 'shield'}
      <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z" />
    {:else if name === 'rotate-ccw'}
      <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
      <path d="M3 3v5h5" />
    {:else if name === 'star'}
      <path d="m12 2 3.1 6.3 6.9 1-5 4.9 1.2 6.8L12 17.8 5.8 21 7 14.2 2 9.3l6.9-1L12 2Z" />
    {:else if name === 'mail'}
      <rect width="20" height="16" x="2" y="4" rx="2" />
      <path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7" />
    {:else if name === 'send'}
      <path d="m22 2-7 20-4-9-9-4 20-7Z" />
      <path d="M22 2 11 13" />
    {:else if name === 'chevron-down'}
      <path d="m6 9 6 6 6-6" />
    {:else if name === 'sun'}
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
    {:else if name === 'moon'}
      <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
    {:else if name === 'search'}
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    {/if}
  </svg>
{/if}
