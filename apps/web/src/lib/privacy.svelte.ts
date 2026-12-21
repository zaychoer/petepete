/** Store privasi nominal saldo (tersembunyi sebagai Rp •••••• di layar publik/beranda). */

import { formatRupiah } from './api';

const STORAGE_KEY = 'petepete_hide_amounts';

function loadInitialHidden(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    return window.localStorage.getItem(STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

class PrivacyStore {
  hideAmounts = $state<boolean>(loadInitialHidden());

  toggle() {
    this.setHidden(!this.hideAmounts);
  }

  setHidden(next: boolean) {
    this.hideAmounts = next;
    try {
      window.localStorage.setItem(STORAGE_KEY, next ? '1' : '0');
    } catch {
      // Abaikan bila localStorage dibatasi
    }
  }

  format(amount: number, opts?: { signed?: boolean }): string {
    if (this.hideAmounts) return 'Rp ••••••';
    const base = formatRupiah(amount);
    if (opts?.signed && amount > 0) {
      return `+${base}`;
    }
    return base;
  }
}

export const privacyStore = new PrivacyStore();
