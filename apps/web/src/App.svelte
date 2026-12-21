<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    formatRupiah,
    type DashboardPayload,
    type GroupSummary,
    type MeProfile,
  } from './lib/api';
  import { themeStore } from './lib/theme.svelte';
  import { buildPersonalBillMessage, buildWaUrl } from './lib/whatsapp';
  import Icon from './components/Icon.svelte';
  import Modal from './components/Modal.svelte';
  import Toast from './components/Toast.svelte';
  import HomePage from './pages/HomePage.svelte';
  import GlobalKasPage from './pages/GlobalKasPage.svelte';
  import GlobalActivityPage from './pages/GlobalActivityPage.svelte';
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
  let dashboard = $state<DashboardPayload | null>(null);
  let groupsError = $state<string | null>(null);
  let showLogoutConfirm = $state(false);
  let showRemindersModal = $state(false);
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

  const showHostNav = $derived(
    Boolean(
      me &&
        !isPublicPage &&
        pathname !== '/login' &&
        pathname !== '/privacy' &&
        pathname !== '/terms',
    ),
  );

  // Sembunyikan Bottom Nav di halaman publik, auth/legal, dan Ruang Kerja Sesi
  const showBottomDock = $derived(Boolean(showHostNav && !sessionMatch));
  const isLandingSurface = $derived(
    Boolean(
      !loading &&
        !me &&
        !isPublicPage &&
        pathname !== '/login' &&
        pathname !== '/privacy' &&
        pathname !== '/terms',
    ),
  );

  const overdueReminders = $derived(dashboard?.overdue_reminders ?? []);
  const overdueCount = $derived(dashboard?.totals.overdue_reminders_count ?? 0);

  const HOST_TABS = [
    { id: 'home', path: '/', label: 'Beranda', icon: 'home' as const },
    { id: 'groups', path: '/groups', label: 'Grup Saya', icon: 'users' as const },
    { id: 'kas', path: '/kas', label: 'Buku Kas', icon: 'wallet' as const },
    { id: 'activity', path: '/activity', label: 'Aktivitas', icon: 'clock' as const },
  ] as const;

  function isTabActive(tabPath: string): boolean {
    if (tabPath === '/') return pathname === '/';
    if (tabPath === '/groups') return pathname === '/groups' || Boolean(groupIdMatch && !sessionMatch);
    return pathname === tabPath;
  }

  function userInitials(name: string): string {
    const parts = name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) return 'P';
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }

  $effect(() => {
    if (typeof document === 'undefined') return;
    if (rsvpTokenMatch) {
      document.title = 'Konfirmasi RSVP · petepete';
    } else if (billTokenMatch) {
      document.title = 'Tagihan Patungan · petepete';
    } else if (shareTokenMatch) {
      document.title = 'Ringkasan Grup & Kas · petepete';
    } else if (pathname === '/login') {
      document.title = 'Masuk Host · petepete';
    } else if (pathname === '/groups') {
      document.title = 'Grup Saya · petepete';
    } else if (pathname === '/kas') {
      document.title = 'Buku Kas · petepete';
    } else if (pathname === '/activity') {
      document.title = 'Aktivitas · petepete';
    } else if (pathname === '/account') {
      document.title = 'Akun & Privasi · petepete';
    } else if (pathname === '/admin') {
      document.title = 'Pengaturan Admin · petepete';
    } else if (pathname === '/privacy') {
      document.title = 'Kebijakan Privasi · petepete';
    } else if (pathname === '/terms') {
      document.title = 'Syarat & Ketentuan · petepete';
    } else if (sessionMatch) {
      document.title = 'Ruang Kerja Sesi · petepete';
    } else if (groupIdMatch) {
      document.title = 'Beranda Grup · petepete';
    } else {
      document.title = 'petepete · Patungan bareng, urusan uang nggak perlu ribet.';
    }
  });

  function navigate(path: string) {
    const cleanPathname = path.split('?')[0] || '/';
    if (typeof window !== 'undefined' && `${window.location.pathname}${window.location.search}` !== path) {
      window.history.pushState({}, '', path);
    }
    pathname = cleanPathname;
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
      dashboard = null;
      loading = false;
      return;
    }

    try {
      const dash = await apiRequest<DashboardPayload>('/api/dashboard');
      dashboard = dash;
      groups = dash.groups;
    } catch {
      try {
        groups = await apiRequest<GroupSummary[]>('/api/groups');
        dashboard = null;
      } catch {
        groupsError = 'Gagal memuat daftar grup. Periksa koneksi Anda lalu coba lagi.';
      }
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
      dashboard = null;
      navigate('/');
    }
  }

  function reminderWaHref(item: DashboardPayload['overdue_reminders'][number]): string {
    const origin = typeof window !== 'undefined' ? window.location.origin : 'https://petepete.zaycho.id';
    const msg = buildPersonalBillMessage(
      item.group_name,
      item.session_title,
      item.display_name,
      item.remaining_due,
      `${origin}/bill/${item.bill_token}`,
    );
    return buildWaUrl(msg, item.phone);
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

  <!-- Translucent Floating Top Chrome -->
  <header class="pt-chrome sticky top-0 z-30 pt-[env(safe-area-inset-top)]">
    <div class="mx-auto flex min-h-16 max-w-6xl items-center justify-between gap-1.5 px-3 py-2 sm:gap-2 sm:px-6">
      <!-- Brand Wordmark -->
      <button
        type="button"
        class="inline-flex min-h-11 min-w-0 shrink-0 items-center gap-1.5 rounded-field px-0.5 py-1 text-left transition-opacity hover:opacity-85 sm:gap-2.5 sm:px-1.5"
        onclick={() => navigate('/')}
      >
        <img
          src="/brand/logo.webp"
          alt=""
          width="36"
          height="36"
          class="h-8 w-8 shrink-0 object-contain drop-shadow-xs sm:h-[36px] sm:w-[36px]"
          decoding="async"
        />
        <span class="font-display text-lg font-extrabold tracking-tight text-secondary sm:text-xl">petepete</span>
      </button>

      <!-- Desktop 4-Tab Nav (>= 920px) single-line berikon SVG + pill aktif coral -->
      {#if showHostNav}
        <nav aria-label="Navigasi utama" class="hidden min-[920px]:flex shrink-0 items-center gap-1">
          {#each HOST_TABS as t (t.id)}
            {@const active = isTabActive(t.path)}
            <button
              type="button"
              class={active
                ? 'pt-nav-pill-active inline-flex min-h-11 shrink-0 whitespace-nowrap items-center gap-2 rounded-full px-3.5 text-xs font-bold transition-colors'
                : 'inline-flex min-h-11 shrink-0 whitespace-nowrap items-center gap-2 rounded-full px-3.5 text-xs font-semibold text-base-content/75 transition-colors hover:bg-base-300/50 hover:text-base-content'}
              aria-current={active ? 'page' : undefined}
              onclick={() => navigate(t.path)}
            >
              <Icon name={t.icon} size={16} class="shrink-0" />
              <span>{t.label}</span>
            </button>
          {/each}
        </nav>
      {/if}

      <!-- Right Action Controls -->
      <div class="flex min-w-0 shrink-0 items-center gap-1 sm:gap-1.5">
        <button
          type="button"
          class="btn btn-sm min-h-11 min-w-11 rounded-full border-0 bg-base-300/60 px-2.5 text-base-content hover:bg-base-300 gap-1.5"
          aria-pressed={themeStore.mode === 'dark'}
          aria-label={themeStore.mode === 'dark' ? 'Ganti ke tema terang' : 'Ganti ke tema malam'}
          title={themeStore.mode === 'dark' ? 'Tema Terang' : 'Tema Malam'}
          onclick={() => themeStore.toggle()}
        >
          <Icon name={themeStore.mode === 'dark' ? 'sun' : 'moon'} size={15} />
          {#if !showHostNav}
            <span class="hidden sm:inline text-xs font-semibold">
              {themeStore.mode === 'dark' ? 'Terang' : 'Malam'}
            </span>
          {/if}
        </button>

        {#if me}
          <!-- Lonceng Pengingat H+1 -->
          <button
            type="button"
            class="btn btn-sm relative min-h-11 min-w-11 rounded-full border-0 bg-base-100 px-2.5 text-base-content hover:bg-base-300/60"
            aria-label={overdueCount > 0
              ? `Pengingat tagihan terlambat (${overdueCount} orang)`
              : 'Pengingat tagihan H+1'}
            title={overdueCount > 0 ? `${overdueCount} tagihan lewat 24 jam` : 'Pengingat H+1'}
            onclick={() => (showRemindersModal = true)}
          >
            <Icon name="bell" size={16} />
            {#if overdueCount > 0}
              <span
                class="absolute right-2 top-2 h-2.5 w-2.5 rounded-full bg-[#EF5516] ring-2 ring-base-100"
                aria-hidden="true"
              ></span>
            {/if}
          </button>

          {#if me.is_admin}
            <button
              type="button"
              class={pathname === '/admin'
                ? 'btn btn-sm min-h-11 min-w-11 rounded-full border border-primary/45 bg-base-100 px-2.5 font-semibold text-primary hover:bg-base-300/50 gap-1.5 sm:px-3'
                : 'btn btn-sm min-h-11 min-w-11 rounded-full border-0 bg-base-100 px-2.5 text-base-content hover:bg-base-300/60 gap-1.5 sm:px-3'}
              aria-current={pathname === '/admin' ? 'page' : undefined}
              aria-label="Pengaturan Admin"
              onclick={() => navigate('/admin')}
            >
              <Icon name="sliders" size={14} />
              <span class="hidden xl:inline text-xs font-semibold">Admin</span>
            </button>
          {/if}

          <!-- Account Pill dengan avatar inisial & chevron -->
          <button
            type="button"
            class={pathname === '/account'
              ? 'btn btn-sm h-11 min-h-11 w-11 rounded-full border border-primary/45 bg-base-100 p-0 font-semibold text-primary hover:bg-base-300/50 gap-1.5 sm:w-auto sm:px-2 sm:pr-3'
              : 'btn btn-sm h-11 min-h-11 w-11 rounded-full border-0 bg-base-100 p-0 text-base-content hover:bg-base-300/60 gap-1.5 sm:w-auto sm:px-2 sm:pr-3'}
            aria-current={pathname === '/account' ? 'page' : undefined}
            aria-label={`Pengaturan akun ${me.display_name}`}
            onclick={() => navigate('/account')}
          >
            <span class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-primary/15 text-[11px] font-bold text-primary">
              {userInitials(me.display_name)}
            </span>
            <span class="hidden max-w-24 truncate text-xs font-semibold sm:inline">{me.display_name}</span>
            <Icon name="chevron-down" size={13} class="hidden text-base-content/60 sm:inline" />
          </button>

          <button
            type="button"
            class="btn btn-sm min-h-11 min-w-11 btn-ghost rounded-full px-2.5 text-base-content/75 hover:bg-base-300/50 hover:text-base-content"
            aria-label="Keluar dari akun"
            onclick={() => (showLogoutConfirm = true)}
          >
            <Icon name="logout" size={15} />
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

  <main
    id="main-content"
    tabindex="-1"
    class={isLandingSurface
      ? 'flex w-full min-w-0 flex-1 flex-col overflow-x-clip focus:outline-none'
      : `mx-auto flex w-full min-w-0 max-w-6xl flex-1 flex-col overflow-x-clip px-4 py-6 sm:px-6 focus:outline-none ${
          showBottomDock ? 'pb-24 min-[920px]:pb-6' : ''
        }`}
  >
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
        <div class="skeleton h-32 w-full rounded-box"></div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div class="skeleton h-28 w-full rounded-box"></div>
          <div class="skeleton h-28 w-full rounded-box"></div>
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
          dashboard = null;
          navigate('/');
          showAppToast('Akun dan data pribadimu berhasil dihapus permanen.', 7000);
        }}
        onNavigate={navigate}
      />
    {:else if pathname === '/kas' && me}
      <GlobalKasPage
        {dashboard}
        onRefresh={refreshSession}
        onNavigate={navigate}
        onNotify={(msg) => showAppToast(msg)}
      />
    {:else if pathname === '/activity' && me}
      <GlobalActivityPage {dashboard} onNavigate={navigate} />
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
      <HomePage
        {me}
        {groups}
        {dashboard}
        viewMode={pathname === '/groups' ? 'groups' : 'home'}
        {groupsError}
        onRefresh={refreshSession}
        onNavigate={navigate}
        onOpenReminders={() => (showRemindersModal = true)}
      />
    {/if}
  </main>

  <footer
    class="border-t border-base-300/70 bg-base-100/70 pt-4 text-xs text-base-content/70 {showBottomDock
      ? 'pb-24 min-[920px]:pb-[max(1rem,env(safe-area-inset-bottom))]'
      : 'pb-[max(1rem,env(safe-area-inset-bottom))]'}"
  >
    <div class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-2 px-4 sm:px-6">
      <p>petepete · Patungan bareng, urusan uang nggak perlu ribet. · petepete.zaycho.id</p>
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

  <!-- Mobile Bottom Navigation Bar (< 920px, disembunyikan di halaman publik & Ruang Kerja Sesi) -->
  {#if showBottomDock}
    <nav
      aria-label="Navigasi bawah"
      class="pt-bottom-dock fixed inset-x-0 bottom-0 z-30 border-t border-base-300/80 bg-base-100/95 backdrop-blur-md pb-[env(safe-area-inset-bottom)] min-[920px]:hidden"
    >
      <div class="mx-auto grid max-w-md grid-cols-4 px-2 py-1">
        {#each HOST_TABS as t (t.id)}
          {@const active = isTabActive(t.path)}
          <button
            type="button"
            class="flex min-h-13 flex-col items-center justify-center gap-1 rounded-xl px-1 py-1.5 text-[11px] transition-colors {active
              ? 'font-bold text-primary'
              : 'font-medium text-base-content/65 hover:text-base-content'}"
            aria-current={active ? 'page' : undefined}
            onclick={() => navigate(t.path)}
          >
            <Icon name={t.icon} size={20} />
            <span class="truncate">{t.label}</span>
          </button>
        {/each}
      </div>
    </nav>
  {/if}

  <!-- Modal Pengingat Tagihan H+1 Lintas Grup -->
  <Modal open={showRemindersModal} label="Pengingat tagihan H+1" onClose={() => (showRemindersModal = false)}>
    <div class="flex flex-col gap-4">
      <div class="flex items-center gap-3">
        <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-warning/20 text-warning">
          <Icon name="bell" size={18} />
        </span>
        <div>
          <h2 class="font-display text-base font-bold text-base-content">
            Pengingat Tagihan H+1 ({overdueCount})
          </h2>
          <p class="text-xs text-base-content/70">
            Tagihan yang masih terbuka lebih dari 24 jam di seluruh grup aktif.
          </p>
        </div>
      </div>

      {#if overdueReminders.length === 0}
        <div class="flex flex-col items-center gap-2.5 rounded-2xl border border-base-300/70 bg-base-200/50 p-6 text-center">
          <img src="/brand/sukses.webp" alt="Piko" width="60" height="60" class="h-15 w-15 object-contain" />
          <p class="text-sm font-semibold text-base-content">Semua tagihan aman terkendali!</p>
          <p class="text-xs text-base-content/70">
            Tidak ada tagihan yang lewat 24 jam saat ini.
          </p>
        </div>
      {:else}
        <div class="pt-scroll-list divide-y divide-base-300/70 rounded-xl border border-base-300/80">
          {#each overdueReminders as item (item.bill_id)}
            <div class="flex flex-wrap items-center justify-between gap-2.5 px-3.5 py-3">
              <div class="min-w-0">
                <p class="truncate text-sm font-semibold text-base-content">{item.display_name}</p>
                <p class="truncate text-xs text-base-content/70">
                  {item.group_name} · {item.session_title}
                </p>
                <p class="mt-0.5 text-[11px] font-medium text-warning">
                  Sisa <span class="num font-bold">{formatRupiah(item.remaining_due)}</span> · Lewat {item.hours_overdue} jam
                </p>
              </div>
              <div class="flex items-center gap-1.5">
                <a
                  href={reminderWaHref(item)}
                  target="_blank"
                  rel="noopener noreferrer"
                  class="btn btn-success btn-sm min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1"
                >
                  <Icon name="message" size={13} />
                  <span>WA</span>
                </a>
                <button
                  type="button"
                  class="btn btn-outline btn-sm min-h-11 rounded-xl px-3.5 text-xs"
                  onclick={() => {
                    showRemindersModal = false;
                    navigate(`/g/${item.group_id}/s/${item.session_id}`);
                  }}
                >
                  Sesi
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}

      <div class="modal-action mt-1">
        <button type="button" class="btn btn-ghost min-h-11 rounded-xl" onclick={() => (showRemindersModal = false)}>
          Tutup
        </button>
      </div>
    </div>
  </Modal>

  <!-- Konfirmasi Keluar Akun -->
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
