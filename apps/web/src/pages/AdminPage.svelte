<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateId,
    formatDateTimeId,
    type AdminGroupItem,
    type AdminHostItem,
    type AdminOverviewPayload,
    type AdminSettingsPayload,
    type MeProfile,
  } from '../lib/api';
  import GroupCategoryIcon from '../components/GroupCategoryIcon.svelte';
  import Icon from '../components/Icon.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import Toast from '../components/Toast.svelte';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    me: MeProfile;
    onPlanChanged: () => Promise<void>;
    onNavigate: (path: string) => void;
  }

  let { me, onPlanChanged, onNavigate }: Props = $props();

  type AdminTab = 'quota' | 'accounts';
  let tab = $state<AdminTab>('quota');

  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let settingsData = $state<AdminSettingsPayload | null>(null);
  let overview = $state<AdminOverviewPayload>({ hosts: [], groups: [] });

  // Form kuota paket
  let freeMaxActiveGroups = $state(1);
  let freeMaxActiveSchedules = $state(1);
  let freeMaxParticipants = $state(20);
  let proMaxParticipants = $state(60);
  let savingSettings = $state(false);
  let settingsErr = $state<string | null>(null);
  let settingsNotice = $state<string | null>(null);

  // Filter & aksi Host/Grup
  let searchQuery = $state('');
  let planFilter = $state<'all' | 'pro' | 'free'>('all');
  let hostsPage = $state(1);
  let hostsPageSize = $state(10);
  let busyTargetId = $state<string | null>(null);
  let accountErr = $state<string | null>(null);

  let toastMsg = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  function showToast(msg: string) {
    if (toastTimer) clearTimeout(toastTimer);
    toastMsg = msg;
    toastTimer = setTimeout(() => {
      if (toastMsg === msg) toastMsg = null;
    }, 3500);
  }

  onDestroy(() => {
    if (toastTimer) clearTimeout(toastTimer);
  });

  function hostInitials(name: string): string {
    const parts = name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) return 'H';
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }

  function syncFormFromSettings(data: AdminSettingsPayload) {
    freeMaxActiveGroups = data.settings.free_max_active_groups;
    freeMaxActiveSchedules = data.settings.free_max_active_schedules;
    freeMaxParticipants = data.settings.free_max_participants_per_session;
    proMaxParticipants = data.settings.pro_max_participants_per_session;
  }

  const hasQuotaChanges = $derived.by(() => {
    if (!settingsData) return false;
    return (
      Number(freeMaxActiveGroups) !== settingsData.settings.free_max_active_groups ||
      Number(freeMaxActiveSchedules) !== settingsData.settings.free_max_active_schedules ||
      Number(freeMaxParticipants) !== settingsData.settings.free_max_participants_per_session ||
      Number(proMaxParticipants) !== settingsData.settings.pro_max_participants_per_session
    );
  });

  async function loadAll(silent = false) {
    if (!me.is_admin) {
      loading = false;
      return;
    }
    if (!silent) {
      loading = true;
      loadError = null;
    }
    try {
      const [sRes, oRes] = await Promise.all([
        apiRequest<AdminSettingsPayload>('/api/admin/settings'),
        apiRequest<AdminOverviewPayload>('/api/admin/overview'),
      ]);
      settingsData = sRes;
      overview = oRes;
      if (!silent) {
        syncFormFromSettings(sRes);
      }
      loadError = null;
    } catch (err) {
      loadError =
        err instanceof ApiClientError
          ? err.message
          : 'Gagal memuat data pengaturan admin. Periksa koneksi Anda.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadAll(false);
  });

  async function saveQuotaSettings(e: Event) {
    e.preventDefault();
    if (savingSettings) return;
    settingsErr = null;
    settingsNotice = null;

    const gMax = Math.floor(Number(freeMaxActiveGroups));
    const sMax = Math.floor(Number(freeMaxActiveSchedules));
    const fPart = Math.floor(Number(freeMaxParticipants));
    const pPart = Math.floor(Number(proMaxParticipants));

    if (!Number.isFinite(gMax) || gMax < 1 || gMax > 1000) {
      settingsErr = 'Maksimal grup aktif (Paket Gratis) harus antara 1 sampai 1.000.';
      return;
    }
    if (!Number.isFinite(sMax) || sMax < 1 || sMax > 100) {
      settingsErr = 'Maksimal jadwal rutin aktif per grup harus antara 1 sampai 100.';
      return;
    }
    if (!Number.isFinite(fPart) || fPart < 2 || fPart > 500) {
      settingsErr = 'Maksimal peserta per sesi (Paket Gratis) harus antara 2 sampai 500.';
      return;
    }
    if (!Number.isFinite(pPart) || pPart < 2 || pPart > 1000) {
      settingsErr = 'Maksimal peserta per sesi (Host Pro) harus antara 2 sampai 1.000.';
      return;
    }
    if (pPart < fPart) {
      settingsErr = 'Batas peserta Host Pro tidak boleh lebih kecil dari batas Paket Gratis.';
      return;
    }

    savingSettings = true;
    try {
      const res = await apiRequest<{
        settings: AdminSettingsPayload['settings'];
        updated_at: string;
      }>('/api/admin/settings', {
        method: 'PATCH',
        body: JSON.stringify({
          free_max_active_groups: gMax,
          free_max_active_schedules: sMax,
          free_max_participants_per_session: fPart,
          pro_max_participants_per_session: pPart,
        }),
      });
      if (settingsData) {
        settingsData = {
          ...settingsData,
          settings: res.settings,
          updated_at: res.updated_at,
        };
      }
      settingsNotice = 'Pengaturan kuota paket berhasil disimpan dan langsung berlaku.';
      showToast('Pengaturan kuota paket disimpan.');
    } catch (err) {
      settingsErr =
        err instanceof ApiClientError ? err.message : 'Gagal menyimpan pengaturan kuota paket.';
    } finally {
      savingSettings = false;
    }
  }

  function resetToDefaults() {
    if (!settingsData) return;
    freeMaxActiveGroups = settingsData.defaults.free_max_active_groups;
    freeMaxActiveSchedules = settingsData.defaults.free_max_active_schedules;
    freeMaxParticipants = settingsData.defaults.free_max_participants_per_session;
    proMaxParticipants = settingsData.defaults.pro_max_participants_per_session;
    settingsErr = null;
    settingsNotice = null;
  }

  async function toggleUserPlan(host: AdminHostItem, nextPlan: 'free' | 'pro') {
    if (busyTargetId) return;
    busyTargetId = `user:${host.id}`;
    accountErr = null;
    try {
      const res = await apiRequest<{ updated_groups_count: number; plan: 'free' | 'pro' }>(
        `/api/admin/users/${host.id}/plan`,
        {
          method: 'PATCH',
          body: JSON.stringify({ plan: nextPlan }),
        },
      );
      showToast(
        nextPlan === 'pro'
          ? `${host.display_name} diaktifkan ke Host Pro (${res.updated_groups_count} grup).`
          : `${host.display_name} diturunkan ke Gratis (${res.updated_groups_count} grup).`,
      );
      await loadAll(true);
      await onPlanChanged();
    } catch (err) {
      accountErr =
        err instanceof ApiClientError ? err.message : 'Gagal memperbarui paket akun Host.';
    } finally {
      busyTargetId = null;
    }
  }

  async function toggleGroupPlan(group: AdminGroupItem, nextPlan: 'free' | 'pro') {
    if (busyTargetId) return;
    busyTargetId = `group:${group.id}`;
    accountErr = null;
    try {
      await apiRequest(`/api/admin/groups/${group.id}/plan`, {
        method: 'PATCH',
        body: JSON.stringify({ plan: nextPlan }),
      });
      showToast(
        nextPlan === 'pro'
          ? `Grup "${group.name}" diaktifkan ke Host Pro.`
          : `Grup "${group.name}" diubah ke paket Gratis.`,
      );
      await loadAll(true);
      await onPlanChanged();
    } catch (err) {
      accountErr =
        err instanceof ApiClientError ? err.message : 'Gagal memperbarui paket grup.';
    } finally {
      busyTargetId = null;
    }
  }

  const groupsByHostId = $derived.by(() => {
    const map = new Map<string, AdminGroupItem[]>();
    for (const g of overview.groups) {
      if (!g.host_user_id) continue;
      const list = map.get(g.host_user_id) ?? [];
      list.push(g);
      map.set(g.host_user_id, list);
    }
    return map;
  });

  const filteredHosts = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return overview.hosts.filter((h) => {
      const hostGroups = groupsByHostId.get(h.id) ?? [];
      const isPro = h.pro_group_count > 0;
      if (planFilter === 'pro' && !isPro) return false;
      if (planFilter === 'free' && isPro) return false;
      if (!q) return true;
      return (
        h.display_name.toLowerCase().includes(q) ||
        (h.email?.toLowerCase().includes(q) ?? false) ||
        hostGroups.some((g) => g.name.toLowerCase().includes(q))
      );
    });
  });

  const pagedHosts = $derived(paginateItems(filteredHosts, hostsPage, hostsPageSize));
</script>

<section class="flex w-full min-w-0 flex-col gap-5 sm:gap-6">
  <!-- Header Bar Selaras Rel Operate (max-w-6xl) -->
  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div class="min-w-0 space-y-1">
      <button
        type="button"
        class="btn btn-ghost min-h-11 -ml-2.5 gap-1.5 rounded-xl px-2.5 text-xs font-semibold text-base-content/75 hover:text-base-content"
        onclick={() => onNavigate('/')}
      >
        <Icon name="arrow-left" size={15} />
        <span>Beranda</span>
      </button>
      <h1 class="font-display text-2xl font-bold tracking-tight text-base-content sm:text-3xl">
        Pengaturan Admin
      </h1>
      <p class="text-sm text-base-content/75">
        Atur batas kuota Paket Gratis &amp; Host Pro serta kelola status paket setiap Host dan grup secara real-time.
      </p>
    </div>

    {#if me.is_admin && !loading}
      <button
        type="button"
        class="btn btn-outline min-h-11 shrink-0 gap-1.5 rounded-xl px-4 text-xs font-semibold"
        onclick={() => loadAll(false)}
      >
        <Icon name="refresh" size={14} />
        <span>Muat Ulang</span>
      </button>
    {/if}
  </div>

  {#if !me.is_admin}
    <div role="alert" class="pt-inset-group p-6 flex flex-col gap-3 max-w-2xl">
      <div class="flex items-start gap-3">
        <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-error/12 text-error">
          <Icon name="shield" size={18} />
        </span>
        <div class="space-y-1">
          <h2 class="font-display text-lg font-bold text-base-content">Akses Admin Dibatasi</h2>
          <p class="text-sm text-base-content/75">
            Halaman ini hanya dapat diakses oleh email admin yang terdaftar di variabel lingkungan <code>ADMIN_EMAILS</code>.
          </p>
        </div>
      </div>
      <div class="flex justify-end">
        <button
          type="button"
          class="btn btn-primary min-h-11 rounded-xl px-5 text-xs font-semibold"
          onclick={() => onNavigate('/')}
        >
          Kembali ke Beranda
        </button>
      </div>
    </div>
  {:else if loading}
    <div class="flex flex-col gap-4" role="status" aria-busy="true" aria-label="Memuat pengaturan admin">
      <div class="skeleton h-28 w-full rounded-box"></div>
      <div class="skeleton h-12 w-72 rounded-box"></div>
      <div class="skeleton h-72 w-full rounded-box"></div>
    </div>
  {:else if loadError || !settingsData}
    <div role="alert" class="pt-inset-group p-5 flex flex-wrap items-center justify-between gap-3 text-sm">
      <div class="flex items-start gap-2.5 min-w-0">
        <Icon name="alert" size={18} class="text-error mt-0.5 shrink-0" />
        <span>{loadError ?? 'Gagal memuat data admin.'}</span>
      </div>
      <button
        type="button"
        class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
        onclick={() => loadAll(false)}
      >
        <Icon name="refresh" size={14} />
        <span>Coba Lagi</span>
      </button>
    </div>
  {:else}
    <!-- Strip Ringkasan Platform dengan Ikon Semantik Petepete v2 -->
    <div class="pt-inset-group overflow-hidden">
      <div class="pt-cash-strip !border-t-0 !border-b-0">
        <div class="pt-cash-cell">
          <div class="flex items-center gap-2.5">
            <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-secondary/12 text-secondary">
              <Icon name="users" size={17} />
            </span>
            <div class="min-w-0">
              <span class="block text-xs font-semibold text-base-content/70">Total Host</span>
              <strong class="num font-display text-xl font-extrabold text-base-content">
                {settingsData.summary.total_users}
              </strong>
            </div>
          </div>
          <span class="mt-1 text-xs text-base-content/70">Akun terdaftar aktif</span>
        </div>

        <div class="pt-cash-cell">
          <div class="flex items-center gap-2.5">
            <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-primary/12 text-primary">
              <Icon name="calendar" size={17} />
            </span>
            <div class="min-w-0">
              <span class="block text-xs font-semibold text-base-content/70">Grup Aktif</span>
              <strong class="num font-display text-xl font-extrabold text-primary">
                {settingsData.summary.active_groups}
              </strong>
            </div>
          </div>
          <span class="mt-1 text-xs text-base-content/70">
            Dari <span class="num font-medium text-base-content/85">{settingsData.summary.total_groups}</span> total grup
          </span>
        </div>

        <div class="pt-cash-cell">
          <div class="flex items-center gap-2.5">
            <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-success/14 text-success">
              <Icon name="star" size={17} />
            </span>
            <div class="min-w-0">
              <span class="block text-xs font-semibold text-base-content/70">Grup Host Pro</span>
              <strong class="num font-display text-xl font-extrabold text-success">
                {settingsData.summary.pro_groups}
              </strong>
            </div>
          </div>
          <span class="mt-1 text-xs text-base-content/70">Kuota Pro aktif</span>
        </div>

        <div class="pt-cash-cell">
          <div class="flex items-center gap-2.5">
            <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-info/14 text-info">
              <Icon name="sliders" size={17} />
            </span>
            <div class="min-w-0">
              <span class="block text-xs font-semibold text-base-content/70">Grup Gratis</span>
              <strong class="num font-display text-xl font-extrabold text-base-content">
                {settingsData.summary.free_groups}
              </strong>
            </div>
          </div>
          <span class="mt-1 text-xs text-base-content/70">
            Batas maks <span class="num font-medium text-base-content/85">{settingsData.settings.free_max_active_groups}</span> grup/Host
          </span>
        </div>
      </div>
    </div>

    <!-- Bilah Tab Segmented -->
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="max-w-full overflow-x-auto pb-0.5">
        <div role="tablist" aria-label="Bagian pengaturan admin" class="pt-segmented">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'quota'}
            class="pt-seg-btn"
            onclick={() => (tab = 'quota')}
          >
            Kuota Paket
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'accounts'}
            class="pt-seg-btn"
            onclick={() => (tab = 'accounts')}
          >
            Host &amp; Grup ({overview.hosts.length})
          </button>
        </div>
      </div>

      {#if tab === 'quota' && hasQuotaChanges}
        <span class="badge badge-warning badge-soft badge-sm font-semibold">
          Ada perubahan belum disimpan
        </span>
      {/if}
    </div>

    <!-- TAB 1: PENGATURAN KUOTA PAKET (Grid 7/5: Form Terkelompok + Pratinjau Real-Time) -->
    {#if tab === 'quota'}
      <form class="grid grid-cols-1 items-start gap-5 lg:grid-cols-12 lg:gap-6" onsubmit={saveQuotaSettings} novalidate>
        <!-- Kolom Kiri (7/12): Kontrol Kuota Terkelompok (Gratis vs Host Pro) -->
        <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70 lg:col-span-7">
          <!-- Seksi Paket Gratis -->
          <div class="p-5 sm:p-6 flex flex-col gap-4">
            <div class="space-y-1">
              <div class="flex items-center justify-between gap-2">
                <h2 class="font-display text-base font-bold text-base-content">Batas Paket Gratis</h2>
                <span class="badge badge-neutral badge-soft badge-sm shrink-0 font-semibold">Gratis</span>
              </div>
              <p class="text-xs text-base-content/75">
                Berlaku untuk seluruh Host tanpa paket Pro pada pengecekan API secara real-time.
              </p>
            </div>

            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Maks. Grup Aktif</span>
                <div class="input flex min-h-11 w-full items-center gap-2 rounded-xl">
                  <input
                    type="number"
                    min="1"
                    max="1000"
                    step="1"
                    class="num grow min-w-0 bg-transparent outline-none"
                    bind:value={freeMaxActiveGroups}
                    oninput={() => {
                      settingsErr = null;
                      settingsNotice = null;
                    }}
                  />
                  <span class="shrink-0 text-xs font-medium text-base-content/65">grup</span>
                </div>
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.free_max_active_groups} grup aktif per Host.
                </span>
              </label>

              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Maks. Jadwal Rutin Aktif / Grup</span>
                <div class="input flex min-h-11 w-full items-center gap-2 rounded-xl">
                  <input
                    type="number"
                    min="1"
                    max="100"
                    step="1"
                    class="num grow min-w-0 bg-transparent outline-none"
                    bind:value={freeMaxActiveSchedules}
                    oninput={() => {
                      settingsErr = null;
                      settingsNotice = null;
                    }}
                  />
                  <span class="shrink-0 text-xs font-medium text-base-content/65">jadwal</span>
                </div>
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.free_max_active_schedules} jadwal aktif per grup.
                </span>
              </label>

              <label class="flex flex-col gap-1.5 text-xs sm:col-span-2">
                <span class="font-semibold text-base-content/85">Maks. Peserta per Sesi</span>
                <div class="input flex min-h-11 w-full items-center gap-2 rounded-xl sm:max-w-xs">
                  <input
                    type="number"
                    min="2"
                    max="500"
                    step="1"
                    class="num grow min-w-0 bg-transparent outline-none"
                    bind:value={freeMaxParticipants}
                    oninput={() => {
                      settingsErr = null;
                      settingsNotice = null;
                    }}
                  />
                  <span class="shrink-0 text-xs font-medium text-base-content/65">peserta</span>
                </div>
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.free_max_participants_per_session} peserta per sesi untuk Paket Gratis.
                </span>
              </label>
            </div>
          </div>

          <!-- Seksi Host Pro -->
          <div class="p-5 sm:p-6 flex flex-col gap-4">
            <div class="space-y-1">
              <div class="flex items-center justify-between gap-2">
                <h2 class="font-display text-base font-bold text-base-content">Kapasitas Host Pro</h2>
                <span class="pt-gold-badge inline-flex shrink-0 items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-bold">
                  <Icon name="star" size={11} />
                  Host Pro
                </span>
              </div>
              <p class="text-xs text-base-content/75">
                Grup aktif dan jadwal rutin tidak dibatasi; hanya kapasitas peserta per sesi yang diatur.
              </p>
            </div>

            <label class="flex flex-col gap-1.5 text-xs">
              <span class="font-semibold text-base-content/85">Maks. Peserta per Sesi (Host Pro)</span>
              <div class="input flex min-h-11 w-full items-center gap-2 rounded-xl sm:max-w-xs">
                <input
                  type="number"
                  min="2"
                  max="1000"
                  step="1"
                  class="num grow min-w-0 bg-transparent outline-none"
                  bind:value={proMaxParticipants}
                  oninput={() => {
                    settingsErr = null;
                    settingsNotice = null;
                  }}
                />
                <span class="shrink-0 text-xs font-medium text-base-content/65">peserta</span>
              </div>
              <span class="text-base-content/70">
                Bawaan: {settingsData.defaults.pro_max_participants_per_session} peserta per sesi.
              </span>
            </label>
          </div>
        </div>

        <!-- Kolom Kanan (5/12): Pratinjau Pesan Batas + Aksi Simpan -->
        <div class="flex flex-col gap-5 lg:col-span-5">
          <div class="pt-inset-group p-5 sm:p-6 flex flex-col gap-4">
            <div class="space-y-1">
              <h2 class="font-display text-base font-bold text-base-content">Pratinjau Pesan Batas</h2>
              <p class="text-xs text-base-content/75">
                Pesan yang tampil saat Host Gratis mencoba membuat grup melebihi kuota aktif.
              </p>
            </div>

            <div class="rounded-xl bg-info/10 px-4 py-3.5 text-xs leading-relaxed text-base-content/90 flex items-start gap-2.5">
              <Icon name="info" size={16} class="text-info mt-0.5 shrink-0" />
              <p>
                "Paket Gratis dibatasi maksimal <strong class="num text-base-content">{Math.max(1, Math.floor(Number(freeMaxActiveGroups) || 1))}</strong> grup aktif. Arsipkan grup yang sudah selesai terlebih dahulu atau aktifkan Host Pro."
              </p>
            </div>

            {#if settingsNotice}
              <div role="status" aria-live="polite" class="alert alert-success alert-soft text-xs">
                <Icon name="check-circle" size={16} class="shrink-0" />
                <span>{settingsNotice}</span>
              </div>
            {/if}
            {#if settingsErr}
              <div role="alert" class="alert alert-error alert-soft text-xs">
                <Icon name="alert" size={16} class="shrink-0" />
                <span>{settingsErr}</span>
              </div>
            {/if}

            <div class="flex flex-col gap-2 pt-1">
              <button
                type="submit"
                class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-sm font-semibold"
                disabled={savingSettings}
              >
                {savingSettings ? 'Menyimpan…' : 'Simpan Pengaturan Kuota'}
              </button>
              <button
                type="button"
                class="btn btn-ghost min-h-11 w-full rounded-xl text-xs font-semibold text-base-content/75"
                disabled={savingSettings}
                onclick={resetToDefaults}
              >
                Reset ke Bawaan
              </button>
            </div>

            {#if settingsData.updated_at}
              <p class="border-t border-base-300/70 pt-3 text-xs text-base-content/65">
                Terakhir diperbarui pada <strong class="font-medium text-base-content/85">{formatDateTimeId(settingsData.updated_at)}</strong>.
              </p>
            {/if}
          </div>
        </div>
      </form>

    <!-- TAB 2: DIREKTORI HOST & GRUP (Satu Inset Group Terpadu Tanpa Nested Box) -->
    {:else}
      <div class="flex flex-col gap-4">
        {#if accountErr}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{accountErr}</span>
          </div>
        {/if}

        <div class="pt-inset-group overflow-hidden">
          <!-- Toolbar Pencarian & Filter Paket -->
          <div class="flex flex-col gap-3 border-b border-base-300/70 p-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
            <div class="max-w-full overflow-x-auto pb-0.5">
              <div class="pt-segmented" role="group" aria-label="Filter paket Host">
                <button
                  type="button"
                  class="pt-seg-btn text-xs"
                  aria-pressed={planFilter === 'all'}
                  onclick={() => {
                    planFilter = 'all';
                    hostsPage = 1;
                  }}
                >
                  Semua ({overview.hosts.length})
                </button>
                <button
                  type="button"
                  class="pt-seg-btn text-xs"
                  aria-pressed={planFilter === 'pro'}
                  onclick={() => {
                    planFilter = 'pro';
                    hostsPage = 1;
                  }}
                >
                  Host Pro
                </button>
                <button
                  type="button"
                  class="pt-seg-btn text-xs"
                  aria-pressed={planFilter === 'free'}
                  onclick={() => {
                    planFilter = 'free';
                    hostsPage = 1;
                  }}
                >
                  Gratis
                </button>
              </div>
            </div>

            <label class="input flex min-h-11 w-full items-center gap-2 rounded-xl bg-base-200/55 sm:w-80">
              <Icon name="search" size={15} class="text-base-content/60 shrink-0" />
              <input
                type="search"
                class="grow min-w-0 bg-transparent text-xs outline-none"
                placeholder="Cari nama Host, email, atau nama grup…"
                aria-label="Cari Host atau grup"
                bind:value={searchQuery}
                oninput={() => (hostsPage = 1)}
              />
            </label>
          </div>

          {#if filteredHosts.length === 0}
            <div class="flex flex-col items-center gap-2.5 p-8 text-center">
              <img src="/brand/piko.webp" alt="Piko" width="56" height="56" class="h-14 w-14 object-contain" />
              <p class="text-sm font-semibold text-base-content">Tidak ada akun Host yang cocok</p>
              <p class="text-xs text-base-content/70">
                Ubah kata kunci pencarian atau pilih filter paket lain di atas.
              </p>
            </div>
          {:else}
            <div class="pt-scroll-list divide-y divide-base-300/75">
              {#each pagedHosts.items as host (host.id)}
                {@const hostGroups = groupsByHostId.get(host.id) ?? []}
                {@const isHostPro = host.pro_group_count > 0}
                <div class="flex flex-col">
                  <!-- Baris Utama Host -->
                  <div class="flex flex-col gap-3 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
                    <div class="flex min-w-0 items-center gap-3">
                      <span
                        class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-primary/14 font-display text-xs font-bold text-primary"
                        aria-hidden="true"
                      >
                        {hostInitials(host.display_name)}
                      </span>
                      <div class="min-w-0 flex-1">
                        <div class="flex flex-wrap items-center gap-1.5">
                          <span class="font-display text-sm font-bold text-base-content">{host.display_name}</span>
                          {#if isHostPro}
                            <span class="pt-gold-badge inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold">
                              <Icon name="star" size={10} />
                              Host Pro
                            </span>
                          {:else}
                            <span class="badge badge-neutral badge-soft badge-xs font-medium">Gratis</span>
                          {/if}
                        </div>
                        <p class="mt-0.5 truncate text-xs text-base-content/70">
                          {host.email ?? 'Tanpa email'}{' · '}<span class="num">{host.active_group_count} grup aktif</span>{' · '}Gabung {formatDateId(host.created_at)}
                        </p>
                      </div>
                    </div>

                    {#if hostGroups.length > 0}
                      <button
                        type="button"
                        class={isHostPro
                          ? 'btn btn-outline min-h-11 shrink-0 rounded-xl px-4 text-xs font-semibold'
                          : 'btn btn-primary min-h-11 shrink-0 rounded-xl px-4 text-xs font-semibold gap-1.5'}
                        disabled={busyTargetId !== null}
                        onclick={() => toggleUserPlan(host, isHostPro ? 'free' : 'pro')}
                      >
                        {#if busyTargetId === `user:${host.id}`}
                          Memproses…
                        {:else if isHostPro}
                          Turunkan ke Gratis
                        {:else}
                          Aktifkan Host Pro
                        {/if}
                      </button>
                    {:else}
                      <span class="text-xs text-base-content/70">Belum punya grup</span>
                    {/if}
                  </div>

                  <!-- Sub-baris Grup Milik Host -->
                  {#if hostGroups.length > 0}
                    <div class="divide-y divide-base-300/60 border-t border-base-300/60 bg-base-200/40">
                      {#each hostGroups as g (g.id)}
                        <div class="flex flex-wrap items-center justify-between gap-2.5 py-2.5 pl-6 pr-4 text-xs sm:pl-16 sm:pr-5">
                          <div class="flex min-w-0 flex-1 items-center gap-2.5">
                            <GroupCategoryIcon template={g.template} size="sm" />
                            <div class="min-w-0">
                              <div class="flex flex-wrap items-center gap-1.5">
                                <span class="truncate font-semibold text-base-content">{g.name}</span>
                                <span class={g.status === 'active' ? 'badge badge-info badge-soft badge-xs' : 'badge badge-ghost badge-xs'}>
                                  {g.status === 'active' ? 'Aktif' : 'Arsip'}
                                </span>
                                {#if g.plan === 'pro'}
                                  <span class="badge badge-success badge-soft badge-xs font-semibold">Pro</span>
                                {:else}
                                  <span class="badge badge-neutral badge-soft badge-xs">Gratis</span>
                                {/if}
                              </div>
                              <p class="mt-0.5 text-base-content/70 num">
                                {g.session_count} sesi{' · '}{g.active_schedules_count} jadwal aktif
                              </p>
                            </div>
                          </div>

                          <button
                            type="button"
                            class="btn btn-ghost min-h-11 shrink-0 rounded-xl px-3.5 text-xs font-semibold text-primary hover:bg-base-100/80"
                            disabled={busyTargetId !== null}
                            onclick={() => toggleGroupPlan(g, g.plan === 'pro' ? 'free' : 'pro')}
                          >
                            {#if busyTargetId === `group:${g.id}`}
                              Memproses…
                            {:else if g.plan === 'pro'}
                              Ubah ke Gratis
                            {:else}
                              Jadikan Pro
                            {/if}
                          </button>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>

            <PaginationBar
              totalItems={filteredHosts.length}
              bind:page={hostsPage}
              bind:pageSize={hostsPageSize}
              itemLabel="akun host"
            />
          {/if}
        </div>
      </div>
    {/if}
  {/if}

  <Toast message={toastMsg} />
</section>
