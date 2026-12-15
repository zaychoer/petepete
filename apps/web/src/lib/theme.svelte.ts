/** Store tema adaptif Terang ("Kertas Lapangan") & Gelap ("Lapangan Malam"). */

export type AppThemeMode = 'light' | 'dark';

const STORAGE_KEY = 'petepete_theme_mode';

function detectInitialTheme(): AppThemeMode {
  if (typeof window === 'undefined') return 'light';
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'dark' || saved === 'light') return saved;
  } catch {
    // Abaikan bila localStorage dibatasi
  }
  return 'light';
}

function applyThemeToDom(mode: AppThemeMode) {
  if (typeof document === 'undefined') return;
  document.documentElement.setAttribute('data-theme', mode === 'dark' ? 'petepete-dark' : 'petepete');
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (meta) {
    meta.content = mode === 'dark' ? '#0D1411' : '#F4F2EC';
  }
}

class ThemeStore {
  mode = $state<AppThemeMode>(detectInitialTheme());

  constructor() {
    applyThemeToDom(this.mode);
  }

  toggle() {
    this.setMode(this.mode === 'dark' ? 'light' : 'dark');
  }

  setMode(next: AppThemeMode) {
    this.mode = next;
    applyThemeToDom(next);
    try {
      window.localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Abaikan
    }
  }
}

export const themeStore = new ThemeStore();
