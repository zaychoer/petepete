//! Helper transisi Svelte 5 yang otomatis menghormati `prefers-reduced-motion`.
//! Hanya menganimasikan `transform` dan `opacity` (plus tinggi terukur via `slide` bila penuh).

import { cubicOut } from 'svelte/easing';
import { fade, slide, type TransitionConfig } from 'svelte/transition';

export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return false;
  }
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Transisi masuk/keluar dialog terpusat: masuk dari scale(0.98) + 6px, keluar ke scale(0.99). */
export function modalPanel(
  node: Element,
  params: { mode?: 'in' | 'out' } = {},
): TransitionConfig {
  const isOut = params.mode === 'out';
  if (prefersReducedMotion()) {
    return fade(node, { duration: 120 });
  }
  const startScale = isOut ? 0.99 : 0.98;
  const startY = isOut ? 4 : 6;
  return {
    duration: isOut ? 150 : 220,
    easing: cubicOut,
    css: (t) => {
      const s = startScale + (1 - startScale) * t;
      const y = startY * (1 - t);
      return `opacity: ${t}; transform: translate3d(0, ${y.toFixed(2)}px, 0) scale(${s.toFixed(4)});`;
    },
  };
}

/** Transisi toast simetris masuk & keluar dari tepi bawah (`translateY(100%)`). */
export function toastMotion(
  node: Element,
  params: { mode?: 'in' | 'out' } = {},
): TransitionConfig {
  const isOut = params.mode === 'out';
  if (prefersReducedMotion()) {
    return fade(node, { duration: 120 });
  }
  return {
    duration: isOut ? 160 : 220,
    easing: cubicOut,
    css: (t) => {
      const pct = (1 - t) * 100;
      return `opacity: ${t}; transform: translate3d(0, ${pct.toFixed(1)}%, 0);`;
    },
  };
}

/** Transisi reveal vertikal lembut untuk daftar pengingat H+1 & opsi biaya lanjutan. */
export function drawerReveal(node: Element): TransitionConfig {
  if (prefersReducedMotion()) {
    return fade(node, { duration: 120 });
  }
  return slide(node, { duration: 220, easing: cubicOut });
}
