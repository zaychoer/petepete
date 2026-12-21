<script lang="ts">
  import { onMount } from 'svelte';
  import { apiRequest, type GroupSummary, type MeProfile } from './lib/api';
  import { themeStore } from './lib/theme.svelte';
  import Icon from './components/Icon.svelte';
  import Modal from './components/Modal.svelte';
  import Toast from './components/Toast.svelte';
  import HomePage from './pages/HomePage.svelte';
  import LoginPage from './pages/LoginPage.svelte';
  import AccountPage from './pages/AccountPage.svelte';
  import AdminPage from './pages/AdminPage.svelte';
  import GroupDetailPage from './pages/GroupDetailPage.svelte';
  import SessionWorkspacePage from './pages/SessionWorkspacePage.svelte';
  import PublicRsvpPage from './pages/PublicRsvpPage.svelte';
  import PublicBillPage from './pages/PublicBillPage.svelte';
  import PublicSharePage from './pages/PublicSharePage.svelte';
  import PrivacyPage from './pages/PrivacyPage.svelte';
  import TermsPage from './pages/TermsPage.svelte';

  let pathname = $state(typeof window !== 'undefined' ? window.location.pathname : '/');
  let loading = $state(true);
  let me = $state<MeProfile | null>(null);
  let groups = $state<GroupSummary[]>([]);
  let groupsError = $state<string | null>(null);
  let showLogoutConfirm = $state(false);
  let loggingOut = $state(false);
  let isNewHostSetup = $state(false);
  let appToast = $state<string | null>(null);
  let appToastTimer: ReturnType<typeof setTimeout> | null = null;

  function showAppToast(message: string, durationMs = 5500) {
    if (appToastTimer) {
      clearTimeout(appToastTimer);
    }
    appToast = message;
    appToastTimer = setTimeout(() => {
      appToast = null;
      appToastTimer = null;
    }, durationMs);
  }

  const rsvpTokenMatch = $derived(pathname.match(/^\/rsvp\/([^/]+)$/)?.[1] ?? null);
  const billTokenMatch = $derived(pathname.match(/^\/bill\/([^/]+)$/)?.[1] ?? null);
  const shareTokenMatch = $derived(pathname.match(/^\/share\/([^/]+)$/)?.[1] ?? null);
  const isPublicPage = $derived(Boolean(rsvpTokenMatch || billTokenMatch || shareTokenMatch));
  const sessionMatch = $derived(pathname.match(/^\/g\/([^/]+)\/s\/([^/]+)$/));
  const groupIdMatch = $derived(pathname.match(/^\/g\/([^/]+)$/)?.[1] ?? null);

  $effect(() => {
    if (typeof document === 'undefined') return;
    if (rsvpTokenMatch) {
      document.title = 'Konfirmasi RSVP : Petepete';
    } else if (billTokenMatch) {
      document.title = 'Tagihan Patungan : Petepete';
    } else if (shareTokenMatch) {
      document.title = 'Ringkasan Grup & Kas : Petepete';
    } else if (pathname === '/login') {
      document.title = 'Masuk Host : Petepete';
    } else if (pathname === '/account') {
      document.title = 'Akun & Privasi : Petepete';
    } else if (pathname === '/admin') {
      document.title = 'Pengaturan Admin : Petepete';
    } else if (pathname === '/privacy') {
      document.title = 'Kebijakan Privasi : Petepete';
    } else if (pathname === '/terms') {
      document.title = 'Syarat & Ketentuan : Petepete';
    } else if (sessionMatch) {
      document.title = 'Ruang Kerja Sesi : Petepete';
    } else if (groupIdMatch) {
      document.title = 'Beranda Grup : Petepete';
    } else {
      document.title = 'Petepete : Patungan & Kas Grup';
    }
  });

  function navigate(path: string) {
    if (typeof window !== 'undefined' && window.location.pathname !== path) {
      window.history.pushState({}, '', path);
    }
    pathname = path;
    if (typeof window !== 'undefined') {
      window.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior });
    }
  }

  async function refreshSession() {
    groupsError = null;
    try {
      const profile = await apiRequest<MeProfile>('/api/me');
      me = profile;
    } catch {
      me = null;
      groups = [];
      loading = false;
      return;
    }

    try {
      groups = await apiRequest<GroupSummary[]>('/api/groups');
    } catch {
      groupsError = 'Gagal memuat daftar grup. Periksa koneksi Anda lalu coba lagi.';
    } finally {
      loading = false;
    }
  }

  async function handleLogout() {
    loggingOut = true;
    try {
      await apiRequest('/api/auth/logout', { method: 'POST' });
    } finally {
      loggingOut = false;
      showLogoutConfirm = false;
      isNewHostSetup = false;
      me = null;
      groups = [];
      navigate('/');
    }
  }

  onMount(() => {
    const onPop = () => {
      pathname = window.location.pathname;
    };
    window.addEventListener('popstate', onPop);
    if (!isPublicPage) {
      void refreshSession();
    } else {
      loading = false;
    }
    return () => {
      window.removeEventListener('popstate', onPop);
      if (appToastTimer) {
        clearTimeout(appToastTimer);
      }
    };
  });
</script>

<div id="app-stage" class="min-h-screen bg-base-200 flex flex-col">
  <a
    href="#main-content"
    class="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-50 focus:rounded-field focus:bg-base-100 focus:px-3 focus:py-2 focus:text-sm focus:font-semibold focus:text-primary focus:shadow"
  >
    Lewati ke konten utama
  </a>

  <!-- Translucent Floating Top Chrome (Apple Material Depth) -->
  <header class="pt-chrome sticky top-0 z-30 pt-[env(safe-area-inset-top)]">
    <div class="mx-auto flex min-h-15 max-w-5xl items-center justify-between gap-1.5 px-3 py-2 sm:gap-2 sm:px-4">
      <button
        type="button"
        class="inline-flex min-h-11 min-w-0 shrink-0 items-center gap-2 rounded-field px-1 py-1 text-left text-base-content transition-opacity hover:opacity-85 sm:gap-2.5 sm:px-1.5"
        onclick={() => navigate('/')}
      >
        <img
          src="/icons/icon-192.png?v=3"
          alt=""
          width="36"
          height="36"
          class="h-[36px] w-[36px] shrink-0 object-contain drop-shadow-xs"
          decoding="async"
        />
        <span class="font-display text-lg font-bold tracking-tight">Petepete</span>
      </button>

      <div class="flex min-w-0 shrink-0 items-center gap-1 sm:gap-1.5">
        <button
          type="button"
          class="btn btn-sm min-h-11 min-w-11 rounded-full border-0 bg-base-300/60 px-2.5 text-base-content hover:bg-base-300 gap-1.5 sm:px-3"
          aria-pressed={themeStore.mode === 'dark'}
          aria-label={themeStore.mode === 'dark' ? 'Ganti ke tema terang' : 'Ganti ke tema malam'}
          onclick={() => themeStore.toggle()}
        >
          <Icon name={themeStore.mode === 'dark' ? 'sun' : 'moon'} size={15} />
          <span class="hidden sm:inline text-xs font-semibold">
            {themeStore.mode === 'dark' ? 'Terang' : 'Malam'}
          </span>
        </button>

        {#if me}
          {#if me.is_admin}
            <button
              type="button"
              class={pathname === '/admin'
                ? 'btn btn-sm min-h-11 rounded-full border border-primary/45 bg-base-100 px-2.5 font-semibold text-primary hover:bg-base-300/50 gap-1.5 sm:px-3.5'
                : 'btn btn-sm min-h-11 rounded-full border-0 bg-base-100 px-2.5 text-base-content hover:bg-base-300/60 gap-1.5 sm:px-3.5'}
              aria-current={pathname === '/admin' ? 'page' : undefined}
              aria-label="Pengaturan Admin"
              onclick={() => navigate('/admin')}
            >
              <Icon name="sliders" size={14} />
              <span class="hidden sm:inline text-xs font-semibold">Admin</span>
            </button>
          {/if}
          <button
            type="button"
            class={pathname === '/account'
              ? 'btn btn-sm min-h-11 rounded-full border border-primary/45 bg-base-100 px-2.5 font-semibold text-primary hover:bg-base-300/50 gap-1.5 sm:px-3.5'
              : 'btn btn-sm min-h-11 rounded-full border-0 bg-base-100 px-2.5 text-base-content hover:bg-base-300/60 gap-1.5 sm:px-3.5'}
            aria-current={pathname === '/account' ? 'page' : undefined}
            aria-label={`Pengaturan akun ${me.display_name}`}
            onclick={() => navigate('/account')}
          >
            <Icon name="user" size={14} />
            <span class="max-w-22 truncate sm:max-w-36">{me.display_name}</span>
          </button>
          <button
            type="button"
            class="btn btn-sm min-h-11 min-w-11 btn-ghost rounded-full px-2.5 text-base-content/75 hover:bg-base-300/50 hover:text-base-content gap-1.5 sm:px-3"
            aria-label="Keluar dari akun"
            onclick={() => (showLogoutConfirm = true)}
          >
            <Icon name="logout" size={14} />
            <span class="hidden sm:inline">Keluar</span>
          </button>
        {:else if !isPublicPage && pathname !== '/login'}
          <button
            type="button"
            class={pathname === '/'
              ? 'btn btn-sm min-h-11 rounded-full border border-base-300 bg-base-100 px-4 font-semibold text-base-content hover:bg-base-300/50'
              : 'btn btn-sm min-h-11 rounded-full btn-primary px-4 font-semibold'}
            onclick={() => navigate('/login')}
          >
            Masuk
          </button>
        {:else if isPublicPage}
          <span class="inline-flex items-center gap-1.5 px-1.5 text-xs font-medium text-base-content/70">
            <Icon name="eye" size={14} />
            <span>Tanpa Login</span>
          </span>
        {/if}
      </div>
    </div>
  </header>

  <main id="main-content" tabindex="-1" class="mx-auto flex w-full min-w-0 max-w-5xl flex-1 flex-col overflow-x-clip px-4 py-6 focus:outline-none">
    {#if rsvpTokenMatch}
      <PublicRsvpPage rsvpToken={rsvpTokenMatch} />
    {:else if billTokenMatch}
      <PublicBillPage billToken={billTokenMatch} />
    {:else if shareTokenMatch}
      <PublicSharePage shareToken={shareTokenMatch} onNavigate={navigate} />
    {:else if pathname === '/privacy'}
      <PrivacyPage isLoggedIn={Boolean(me)} onNavigate={navigate} />
    {:else if pathname === '/terms'}
      <TermsPage onNavigate={navigate} />
    {:else if pathname === '/login'}
      <LoginPage
        onAuthenticated={async (needsName) => {
          isNewHostSetup = needsName;
          await refreshSession();
          navigate(needsName ? '/account' : '/');
        }}
        onNavigate={navigate}
      />
    {:else if loading}
      <div
        class="mx-auto flex w-full min-w-0 max-w-3xl flex-col gap-4 py-4"
        role="status"
        aria-busy="true"
        aria-label="Memuat halaman"
      >
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div class="skeleton h-24 w-full rounded-box"></div>
          <div class="skeleton h-24 w-full rounded-box"></div>
          <div class="skeleton h-24 w-full rounded-box"></div>
        </div>
        <div class="skeleton h-48 w-full rounded-box"></div>
      </div>
    {:else if pathname === '/admin' && me}
      <AdminPage {me} onPlanChanged={refreshSession} onNavigate={navigate} />
    {:else if pathname === '/account' && me}
      <AccountPage
        {me}
        {groups}
        {isNewHostSetup}
        onUpdated={refreshSession}
        onDismissSetup={() => (isNewHostSetup = false)}
        onRequestLogout={() => (showLogoutConfirm = true)}
        onDeleted={() => {
          isNewHostSetup = false;
          me = null;
          groups = [];
          navigate('/');
          showAppToast('Akun dan data pribadimu berhasil dihapus permanen.', 7000);
        }}
        onNavigate={navigate}
      />
    {:else if sessionMatch && me}
      <SessionWorkspacePage
        groupId={sessionMatch[1]}
        sessionId={sessionMatch[2]}
        onNavigate={navigate}
      />
    {:else if groupIdMatch && me}
      <GroupDetailPage
        groupId={groupIdMatch}
        onNavigate={navigate}
        onGroupsChanged={refreshSession}
      />
    {:else}
      <HomePage {me} {groups} {groupsError} onRefresh={refreshSession} onNavigate={navigate} />
    {/if}
  </main>

  <footer class="border-t border-base-300/70 bg-base-100/70 pt-4 pb-[max(1rem,env(safe-area-inset-bottom))] text-xs text-base-content/70">
    <div class="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-2 px-4">
      <p>Petepete · Patungan bareng, urusan uang nggak perlu ribet. · petepete.zaycho.id</p>
      <div class="flex items-center gap-4">
        <button type="button" class="link link-hover inline-flex min-h-11 items-center" onclick={() => navigate('/privacy')}>
          Kebijakan Privasi
        </button>
        <button type="button" class="link link-hover inline-flex min-h-11 items-center" onclick={() => navigate('/terms')}>
          Syarat &amp; Ketentuan
        </button>
      </div>
    </div>
  </footer>

  <!-- Konfirmasi Keluar Akun (mencegah logout tak sengaja 1-tap di mobile) -->
  <Modal open={showLogoutConfirm} label="Konfirmasi keluar akun" onClose={() => (showLogoutConfirm = false)}>
    <h2 class="font-display text-lg font-bold text-base-content">Keluar dari akun Host?</h2>
    <p class="mt-1.5 text-sm text-base-content/75">
      Anda perlu masuk kembali lewat Google atau Kode Email untuk mengelola grup dan mencatat pembayaran.
    </p>
    <div class="modal-action">
      <button
        type="button"
        class="btn btn-ghost min-h-11 rounded-xl"
        disabled={loggingOut}
        onclick={() => (showLogoutConfirm = false)}
      >
        Batal
      </button>
      <button
        type="button"
        class="btn btn-error min-h-11 rounded-xl"
        disabled={loggingOut}
        onclick={handleLogout}
      >
        {loggingOut ? 'Keluar…' : 'Ya, Keluar'}
      </button>
    </div>
  </Modal>

  <Toast message={appToast} />
</div>
