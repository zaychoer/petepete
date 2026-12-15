/**
 * Mesin fisika antarmuka cair bergaya Apple (WWDC 2018: Designing Fluid Interfaces).
 * Menggunakan parameter (damping, response) yang interruptible dan velocity-aware,
 * proyeksi momentum peluruhan eksponensial, serta rubber-banding batas elastis.
 */

export function prefersReducedMotion(): boolean {
  return (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/** Proyeksi posisi berhenti dari kecepatan lepas (px/s) dengan peluruhan eksponensial. */
export function projectMomentum(velocityPxPerSec: number, decelerationRate = 0.998): number {
  return ((velocityPxPerSec / 1000) * decelerationRate) / (1 - decelerationRate);
}

/** Tahanan elastis progresif saat menarik melewati tepi batas. */
export function rubberband(overshoot: number, dimension: number, constant = 0.55): number {
  const dim = Math.max(1, dimension);
  return (overshoot * dim * constant) / (dim + constant * Math.abs(overshoot));
}

export interface SpringOptions {
  damping?: number;
  response?: number;
  velocity?: number | null;
  onRest?: (() => void) | null;
}

/**
 * Animator pegas 1D yang dapat diinterupsi kapan saja.
 * Memulai gerak dari nilai presentasi layar terkini dan mewarisi kecepatan.
 */
export class FluidSpring {
  value: number;
  target: number;
  velocity = 0;
  private damping = 1.0;
  private response = 0.34;
  private onUpdate: (val: number) => void;
  private raf: number | null = null;
  private lastTs = 0;
  private onRest: (() => void) | null = null;

  constructor(initialValue: number, onUpdate: (val: number) => void) {
    this.value = initialValue;
    this.target = initialValue;
    this.onUpdate = onUpdate;
  }

  set(val: number) {
    this.stop();
    this.value = val;
    this.target = val;
    this.velocity = 0;
    this.onUpdate(val);
  }

  stop() {
    if (this.raf !== null) {
      cancelAnimationFrame(this.raf);
      this.raf = null;
    }
  }

  to(target: number, opts: SpringOptions = {}) {
    this.target = target;
    this.damping = opts.damping ?? 1.0;
    this.response = opts.response ?? 0.34;
    if (opts.velocity !== undefined && opts.velocity !== null) {
      this.velocity = opts.velocity;
    }
    this.onRest = opts.onRest ?? null;

    if (prefersReducedMotion() || typeof requestAnimationFrame === 'undefined') {
      this.set(target);
      if (this.onRest) {
        const cb = this.onRest;
        this.onRest = null;
        cb();
      }
      return;
    }

    if (this.raf === null) {
      this.lastTs = performance.now();
      this.raf = requestAnimationFrame((ts) => this.tick(ts));
    }
  }

  private tick(ts: number) {
    const dt = Math.min(0.032, Math.max(0.001, (ts - this.lastTs) / 1000));
    this.lastTs = ts;

    const omega = (2 * Math.PI) / Math.max(0.05, this.response);
    const stiffness = omega * omega;
    const c = 2 * this.damping * omega;

    const steps = 2;
    const h = dt / steps;
    for (let i = 0; i < steps; i++) {
      const force = -stiffness * (this.value - this.target) - c * this.velocity;
      this.velocity += force * h;
      this.value += this.velocity * h;
    }

    this.onUpdate(this.value);

    if (Math.abs(this.value - this.target) < 0.35 && Math.abs(this.velocity) < 3) {
      this.value = this.target;
      this.velocity = 0;
      this.raf = null;
      this.onUpdate(this.value);
      if (this.onRest) {
        const cb = this.onRest;
        this.onRest = null;
        cb();
      }
      return;
    }

    this.raf = requestAnimationFrame((nextTs) => this.tick(nextTs));
  }
}
