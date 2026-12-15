<script lang="ts">
  import Icon from './Icon.svelte';
  import { toastMotion } from '../lib/motion';

  interface Props {
    message: string | null;
  }

  let { message }: Props = $props();
</script>

{#if message}
  <div class="toast toast-bottom toast-end z-50 pointer-events-none">
    <div
      role="status"
      aria-live="polite"
      class="alert alert-success text-sm gap-2 pointer-events-auto"
      in:toastMotion={{ mode: 'in' }}
      out:toastMotion={{ mode: 'out' }}
    >
      <Icon name="check-circle" size={16} />
      <span>{message}</span>
    </div>
  </div>
{/if}
