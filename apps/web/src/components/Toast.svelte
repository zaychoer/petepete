<script lang="ts">
  import Icon from './Icon.svelte';
  import { toastMotion } from '../lib/motion';

  interface Props {
    message: string | null;
    undoLabel?: string;
    onUndo?: (() => void) | null;
  }

  let { message, undoLabel = 'Urungkan', onUndo = null }: Props = $props();
</script>

{#if message}
  <div class="fixed inset-x-0 bottom-5 z-50 flex justify-center px-4 pointer-events-none pb-[env(safe-area-inset-bottom)]">
    <div
      role="status"
      aria-live="polite"
      class="pointer-events-auto inline-flex items-center gap-3 rounded-full bg-neutral px-4 py-2.5 text-sm font-medium text-neutral-content shadow-lg border border-base-content/15"
      in:toastMotion={{ mode: 'in' }}
      out:toastMotion={{ mode: 'out' }}
    >
      <Icon name="check-circle" size={16} class="text-success shrink-0" />
      <span>{message}</span>
      {#if onUndo}
        <button
          type="button"
          class="btn btn-primary min-h-11 rounded-full px-4 text-xs font-bold"
          onclick={onUndo}
        >
          {undoLabel}
        </button>
      {/if}
    </div>
  </div>
{/if}
