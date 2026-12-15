<script lang="ts">
  import type { Snippet } from 'svelte';
  import { fade } from 'svelte/transition';
  import { modalPanel } from '../lib/motion';

  interface Props {
    open: boolean;
    label: string;
    boxClass?: string;
    onClose: () => void;
    children: Snippet;
  }

  let { open, label, boxClass = '', onClose, children }: Props = $props();

  let boxEl = $state<HTMLDivElement | null>(null);
  let lastFocused: HTMLElement | null = null;

  $effect(() => {
    if (open) {
      lastFocused =
        typeof document !== 'undefined' && document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
      queueMicrotask(() => {
        const focusable = boxEl?.querySelector<HTMLElement>(
          'input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled])',
        );
        (focusable ?? boxEl)?.focus();
      });
    } else if (lastFocused) {
      const target = lastFocused;
      lastFocused = null;
      target.focus();
    }
  });

  function handleKeydown(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
  <div
    class="modal modal-open"
    role="dialog"
    aria-modal="true"
    aria-label={label}
    in:fade={{ duration: 180 }}
    out:fade={{ duration: 140 }}
  >
    <div
      bind:this={boxEl}
      tabindex="-1"
      class={`modal-box overscroll-contain focus:outline-none ${boxClass}`}
      in:modalPanel={{ mode: 'in' }}
      out:modalPanel={{ mode: 'out' }}
    >
      {@render children()}
    </div>
    <div class="modal-backdrop">
      <button type="button" aria-label="Tutup dialog" onclick={onClose}>tutup</button>
    </div>
  </div>
{/if}
