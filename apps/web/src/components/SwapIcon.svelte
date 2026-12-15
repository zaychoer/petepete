<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';

  interface Props {
    active: boolean;
    idleIcon?: IconName;
    activeIcon?: IconName;
    size?: number;
  }

  let {
    active,
    idleIcon = 'copy',
    activeIcon = 'check',
    size = 14,
  }: Props = $props();
</script>

<span class="pt-swap-icon" style={`width: ${size}px; height: ${size}px;`}>
  <span class={`pt-swap-layer ${active ? 'pt-swap-hidden' : 'pt-swap-visible'}`}>
    <Icon name={idleIcon} {size} />
  </span>
  <span class={`pt-swap-layer pt-swap-layer-overlay ${active ? 'pt-swap-visible' : 'pt-swap-hidden'}`}>
    <Icon name={activeIcon} {size} />
  </span>
</span>
