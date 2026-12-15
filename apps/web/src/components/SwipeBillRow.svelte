<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onDestroy } from 'svelte';
  import { FluidSpring, projectMomentum, rubberband } from '../lib/fluidPhysics';
  import Icon from './Icon.svelte';

  interface Props {
    enabled: boolean;
    revealText: string;
    onSwipeCommit: () => void;
    children: Snippet;
  }

  let { enabled, revealText, onSwipeCommit, children }: Props = $props();

  let shellEl = $state<HTMLDivElement | null>(null);
  let fgEl = $state<HTMLDivElement | null>(null);

  const spring = new FluidSpring(0, (x) => {
    if (fgEl) {
      fgEl.style.transform = x > 0.25 ? `translate3d(${x}px, 0, 0)` : '';
    }
  });

  onDestroy(() => spring.stop());

  let drag: {
    id: number;
    startX: number;
    startY: number;
    locked: boolean;
    active: boolean;
    hist: Array<{ x: number; t: number }>;
  } | null = null;

  function onPointerDown(e: PointerEvent) {
    if (!enabled) return;
    if ((e.target as HTMLElement | null)?.closest('button, a, input, select')) return;
    drag = {
      id: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      locked: false,
      active: false,
      hist: [{ x: e.clientX, t: performance.now() }],
    };
  }

  function onPointerMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.startX;
    const dy = e.clientY - drag.startY;
    if (!drag.locked) {
      if (Math.abs(dx) < 10 && Math.abs(dy) < 10) return;
      drag.locked = true;
      drag.active = dx > 0 && Math.abs(dx) > Math.abs(dy);
      if (drag.active && fgEl) {
        fgEl.setPointerCapture(e.pointerId);
        spring.stop();
      }
    }
    if (!drag.active) return;
    const width = shellEl?.getBoundingClientRect().width || 360;
    const clamped = dx < 0 ? 0 : dx > 115 ? 115 + rubberband(dx - 115, width, 0.45) : dx;
    spring.set(clamped);
    drag.hist.push({ x: e.clientX, t: performance.now() });
    while (drag.hist.length > 4) drag.hist.shift();
  }

  function onPointerEnd(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const wasActive = drag.active;
    const curX = spring.value;
    let vel = 0;
    if (drag.hist.length >= 2) {
      const a = drag.hist[0];
      const b = drag.hist[drag.hist.length - 1];
      vel = (b.x - a.x) / Math.max(0.01, (b.t - a.t) / 1000);
    }
    drag = null;
    if (!wasActive) return;

    const projected = curX + projectMomentum(vel, 0.992);
    spring.to(0, { damping: 0.85, response: 0.3, velocity: -Math.abs(vel * 0.2) });
    if (projected > 95) {
      onSwipeCommit();
    }
  }
</script>

<div bind:this={shellEl} class="pt-swipe-shell">
  {#if enabled}
    <div class="pt-swipe-reveal" aria-hidden="true">
      <Icon name="check" size={16} />
      <span>{revealText}</span>
    </div>
  {/if}
  <div
    bind:this={fgEl}
    role="presentation"
    class="pt-swipe-fg"
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerEnd}
    onpointercancel={onPointerEnd}
  >
    {@render children()}
  </div>
</div>
