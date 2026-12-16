<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onDestroy } from 'svelte';
  import {
    FluidSpring,
    prefersReducedMotion,
    projectMomentum,
    rubberband,
  } from '../lib/fluidPhysics';

  interface Props {
    open: boolean;
    label: string;
    boxClass?: string;
    onClose: () => void;
    children: Snippet;
  }

  let { open, label, boxClass = '', onClose, children }: Props = $props();

  let scrimEl = $state<HTMLDivElement | null>(null);
  let sheetEl = $state<HTMLDivElement | null>(null);
  let visible = $state(false);
  let lastFocused: HTMLElement | null = null;
  let sheetHeightCache = 440;

  function setStageInert(isInert: boolean) {
    if (typeof document === 'undefined') return;
    const stage = document.getElementById('app-stage');
    if (!stage) return;
    if (isInert) {
      stage.setAttribute('inert', '');
      stage.setAttribute('aria-hidden', 'true');
    } else {
      stage.removeAttribute('inert');
      stage.removeAttribute('aria-hidden');
    }
  }

  let drag: {
    pointerId: number;
    startY: number;
    startOffset: number;
    history: Array<{ y: number; t: number }>;
  } | null = null;

  function applyStageDepth(openProgress: number) {
    if (typeof document === 'undefined') return;
    const stage = document.getElementById('app-stage');
    if (!stage) return;
    if (prefersReducedMotion() || openProgress <= 0.002) {
      stage.style.transform = '';
      stage.style.borderRadius = '';
      return;
    }
    const scale = 1 - openProgress * 0.026;
    const radius = openProgress * 16;
    stage.style.transform = `scale(${scale.toFixed(4)})`;
    stage.style.borderRadius = `${radius.toFixed(1)}px`;
  }

  const spring = new FluidSpring(600, (y) => {
    const clamped = Math.max(0, Math.min(sheetHeightCache, y));
    const progress = 1 - clamped / Math.max(1, sheetHeightCache);
    if (sheetEl) {
      sheetEl.style.transform = `translate3d(0, ${y}px, 0)`;
      sheetEl.style.opacity = String(Math.max(0, Math.min(1, progress * 1.45)));
    }
    if (scrimEl) {
      scrimEl.style.opacity = String(Math.max(0, Math.min(1, progress)));
    }
    applyStageDepth(progress);
  });

  onDestroy(() => {
    spring.stop();
    applyStageDepth(0);
    setStageInert(false);
  });

  $effect(() => {
    if (open) {
      visible = true;
      setStageInert(true);
      lastFocused =
        typeof document !== 'undefined' && document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;

      requestAnimationFrame(() => {
        sheetHeightCache = Math.max(320, sheetEl?.getBoundingClientRect().height || 440);
        if (spring.value <= 0 || spring.value > sheetHeightCache + 80) {
          spring.set(sheetHeightCache + 32);
        }
        spring.to(0, { damping: 0.92, response: 0.34 });

        const preferred = sheetEl?.querySelector<HTMLElement>(
          '[data-autofocus]:not([disabled])',
        );
        const focusable =
          preferred ??
          sheetEl?.querySelector<HTMLElement>(
            'input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled])',
          );
        (focusable ?? sheetEl)?.focus({ preventScroll: true });
      });
    } else if (visible) {
      setStageInert(false);
      // Lepaskan pointer-events langsung agar input tidak pernah terkunci saat menutup (Apple §3)
      const dismissY = Math.max(420, sheetHeightCache + 60);
      spring.to(dismissY, {
        damping: 1.0,
        response: 0.26,
        onRest: () => {
          if (!open) {
            visible = false;
            applyStageDepth(0);
          }
        },
      });
      if (lastFocused) {
        const target = lastFocused;
        lastFocused = null;
        target.focus({ preventScroll: true });
      }
    }
  });

  function getFocusableInSheet(): HTMLElement[] {
    if (!sheetEl) return [];
    const selector =
      'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
    return Array.from(sheetEl.querySelectorAll<HTMLElement>(selector)).filter(
      (el) => el.offsetParent !== null || el === document.activeElement,
    );
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'Tab') {
      const focusables = getFocusableInSheet();
      if (focusables.length === 0) {
        e.preventDefault();
        sheetEl?.focus({ preventScroll: true });
        return;
      }
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (e.shiftKey) {
        if (!active || active === first || !sheetEl?.contains(active)) {
          e.preventDefault();
          last.focus({ preventScroll: true });
        }
      } else {
        if (!active || active === last || !sheetEl?.contains(active)) {
          e.preventDefault();
          first.focus({ preventScroll: true });
        }
      }
    }
  }

  function onGrabDown(e: PointerEvent) {
    if (!open) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    spring.stop();
    sheetHeightCache = Math.max(320, sheetEl?.getBoundingClientRect().height || 440);
    drag = {
      pointerId: e.pointerId,
      startY: e.clientY,
      startOffset: spring.value,
      history: [{ y: e.clientY, t: performance.now() }],
    };
  }

  function onGrabMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointerId) return;
    const rawY = drag.startOffset + (e.clientY - drag.startY);
    const nextY = rawY < 0 ? -rubberband(-rawY, sheetHeightCache, 0.55) : rawY;
    spring.set(nextY);
    drag.history.push({ y: e.clientY, t: performance.now() });
    while (drag.history.length > 5) drag.history.shift();
  }

  function onGrabEnd(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointerId) return;
    const hist = drag.history;
    let vel = 0;
    if (hist.length >= 2) {
      const a = hist[0];
      const b = hist[hist.length - 1];
      vel = (b.y - a.y) / Math.max(0.008, (b.t - a.t) / 1000);
    }
    const curY = spring.value;
    drag = null;

    const projected = curY + projectMomentum(vel, 0.996);
    if (projected > sheetHeightCache * 0.36) {
      spring.velocity = Math.max(0, vel);
      onClose();
    } else {
      spring.to(0, { damping: 0.82, response: 0.32, velocity: vel });
    }
  }
  function portalToBody(node: HTMLElement) {
    if (typeof document !== 'undefined' && node.parentNode !== document.body) {
      document.body.appendChild(node);
    }
    return {
      destroy() {
        node.remove();
      },
    };
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if visible}
  <div
    use:portalToBody
    class={`pt-sheet-portal is-visible ${open ? 'is-active' : ''}`}
    role="dialog"
    aria-modal="true"
    aria-label={label}
    aria-hidden={!open}
  >
    <div
      bind:this={scrimEl}
      class="pt-sheet-scrim"
      aria-hidden="true"
      onclick={onClose}
    ></div>

    <div
      bind:this={sheetEl}
      tabindex="-1"
      class={`pt-fluid-sheet focus:outline-none ${boxClass}`}
    >
      <div
        role="presentation"
        class="pt-sheet-grab"
        onpointerdown={onGrabDown}
        onpointermove={onGrabMove}
        onpointerup={onGrabEnd}
        onpointercancel={onGrabEnd}
      >
        <div class="pt-sheet-handle"></div>
      </div>
      {@render children()}
    </div>
  </div>
{/if}
