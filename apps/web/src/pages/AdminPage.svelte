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

  function syncFormFromSettings(data: AdminSettingsPayload) {
    freeMaxActiveGroups = data.settings.free_max_active_groups;
    freeMaxActiveSchedules = data.settings.free_max_active_schedules;
    freeMaxParticipants = data.settings.free_max_participants_per_session;
    proMaxParticipants = data.settings.pro_max_participants_per_session;
  }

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
</script>

<section class="mx-auto flex w-full min-w-0 max-w-3xl flex-col gap-5 py-1 sm:py-3">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button
      type="button"
      class="btn btn-ghost min-h-11 -ml-2 gap-1.5 rounded-xl px-2.5 text-sm font-medium text-base-content/80"
      onclick={() => onNavigate('/')}
    >
      <Icon name="arrow-left" size={16} />
      <span>Beranda</span>
    </button>
    {#if me.is_admin && !loading}
      <button
        type="button"
        class="btn btn-ghost min-h-11 gap-1.5 rounded-xl px-3 text-xs font-semibold text-primary"
        onclick={() => loadAll(false)}
      >
        <Icon name="refresh" size={14} />
        <span>Muat Ulang</span>
      </button>
    {/if}
  </div>

  {#if !me.is_admin}
    <div role="alert" class="pt-inset-group p-6 flex flex-col gap-3">
      <div class="flex items-start gap-3">
        <Icon name="shield" size={20} class="text-error mt-0.5 shrink-0" />
        <div class="space-y-1">
          <h1 class="font-display text-lg font-bold text-base-content">Akses Admin Dibatasi</h1>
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
  {:else}
    <div class="space-y-1">
      <div class="flex flex-wrap items-center gap-2">
        <h1 class="font-display text-2xl font-bold tracking-tight text-base-content sm:text-3xl">
          Pengaturan Admin
        </h1>
        <span class="badge badge-primary badge-soft badge-sm font-semibold">Admin</span>
      </div>
      <p class="text-sm text-base-content/75">
        Atur batas kuota Paket Gratis &amp; Host Pro serta kelola status paket setiap Host dan grup.
      </p>
    </div>

    {#if loading}
      <div class="flex flex-col gap-4" role="status" aria-busy="true" aria-label="Memuat pengaturan admin">
        <div class="skeleton h-24 w-full rounded-box"></div>
        <div class="skeleton h-12 w-full rounded-box"></div>
        <div class="skeleton h-64 w-full rounded-box"></div>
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
      <!-- Ringkasan Platform -->
      <div class="pt-inset-group overflow-hidden">
        <div class="pt-cash-strip !border-b-0">
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Total Host</span>
            <strong class="num text-lg sm:text-xl font-bold text-base-content">
              {settingsData.summary.total_users}
            </strong>
            <span class="text-xs text-base-content/70">Akun terdaftar aktif</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Grup Aktif</span>
            <strong class="num text-lg sm:text-xl font-bold text-primary">
              {settingsData.summary.active_groups}
            </strong>
            <span class="text-xs text-base-content/70">Dari {settingsData.summary.total_groups} total grup</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Grup Host Pro</span>
            <strong class="num text-lg sm:text-xl font-bold text-success">
              {settingsData.summary.pro_groups}
            </strong>
            <span class="text-xs text-base-content/70">Kuota Pro aktif</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold uppercase tracking-wide text-base-content/70">Grup Gratis</span>
            <strong class="num text-lg sm:text-xl font-bold text-base-content">
              {settingsData.summary.free_groups}
            </strong>
            <span class="text-xs text-base-content/70">Batas maks {settingsData.settings.free_max_active_groups} grup/Host</span>
          </div>
        </div>
      </div>

      <!-- Segmented Tabs -->
      <div class="w-full min-w-0 overflow-x-auto pb-0.5">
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

      <!-- TAB 1: PENGATURAN KUOTA PAKET -->
      {#if tab === 'quota'}
        <div class="pt-inset-group p-5">
          <form class="flex flex-col gap-4" onsubmit={saveQuotaSettings} novalidate>
            <div class="flex flex-wrap items-start justify-between gap-2">
              <div class="space-y-0.5">
                <h2 class="font-display text-base font-bold text-base-content">
                  Batas Kuota Paket Gratis &amp; Host Pro
                </h2>
                <p class="text-xs text-base-content/75">
                  Perubahan langsung berlaku secara real-time di seluruh pengecekan API tanpa perlu deploy ulang.
                </p>
              </div>
              {#if settingsData.updated_at}
                <span class="text-xs text-base-content/65">
                  Diperbarui {formatDateTimeId(settingsData.updated_at)}
                </span>
              {/if}
            </div>

            <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">
                  Maks. Grup Aktif (Paket Gratis)
                </span>
                <input
                  type="number"
                  min="1"
                  max="1000"
                  step="1"
                  class="input num min-h-11 w-full rounded-xl"
                  bind:value={freeMaxActiveGroups}
                  oninput={() => {
                    settingsErr = null;
                    settingsNotice = null;
                  }}
                />
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.free_max_active_groups} grup aktif per Host Gratis.
                </span>
              </label>

              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">
                  Maks. Jadwal Rutin Aktif / Grup (Paket Gratis)
                </span>
                <input
                  type="number"
                  min="1"
                  max="100"
                  step="1"
                  class="input num min-h-11 w-full rounded-xl"
                  bind:value={freeMaxActiveSchedules}
                  oninput={() => {
                    settingsErr = null;
                    settingsNotice = null;
                  }}
                />
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.free_max_active_schedules} jadwal aktif per grup Gratis.
                </span>
              </label>

              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">
                  Maks. Peserta / Sesi (Paket Gratis)
                </span>
                <input
                  type="number"
                  min="2"
                  max="500"
                  step="1"
                  class="input num min-h-11 w-full rounded-xl"
                  bind:value={freeMaxParticipants}
                  oninput={() => {
                    settingsErr = null;
                    settingsNotice = null;
                  }}
                />
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.free_max_participants_per_session} peserta per sesi.
                </span>
              </label>

              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">
                  Maks. Peserta / Sesi (Host Pro)
                </span>
                <input
                  type="number"
                  min="2"
                  max="1000"
                  step="1"
                  class="input num min-h-11 w-full rounded-xl"
                  bind:value={proMaxParticipants}
                  oninput={() => {
                    settingsErr = null;
                    settingsNotice = null;
                  }}
                />
                <span class="text-base-content/70">
                  Bawaan: {settingsData.defaults.pro_max_participants_per_session} peserta per sesi.
                </span>
              </label>
            </div>

            <!-- Pratinjau Pesan Batas Paket Gratis -->
            <div class="rounded-xl border border-info/30 bg-info/10 px-4 py-3 text-xs text-base-content/85 flex items-start gap-2.5">
              <Icon name="info" size={15} class="text-info mt-0.5 shrink-0" />
              <div class="space-y-0.5">
                <p class="font-semibold text-base-content">Pratinjau pesan saat Host Gratis mencapai batas:</p>
                <p>
                  "Paket Gratis dibatasi maksimal <strong>{Math.max(1, Math.floor(Number(freeMaxActiveGroups) || 1))}</strong> grup aktif. Arsipkan grup yang sudah selesai terlebih dahulu atau aktifkan Host Pro."
                </p>
              </div>
            </div>

            {#if settingsNotice}
              <div role="status" aria-live="polite" class="alert alert-success alert-soft text-sm">
                <Icon name="check-circle" size={16} class="shrink-0" />
                <span>{settingsNotice}</span>
              </div>
            {/if}
            {#if settingsErr}
              <div role="alert" class="alert alert-error alert-soft text-sm">
                <Icon name="alert" size={16} class="shrink-0" />
                <span>{settingsErr}</span>
              </div>
            {/if}

            <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
              <button
                type="button"
                class="btn btn-ghost min-h-11 w-full rounded-xl text-xs font-semibold sm:w-auto"
                disabled={savingSettings}
                onclick={resetToDefaults}
              >
                Reset ke Bawaan
              </button>
              <button
                type="submit"
                class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold sm:w-auto"
                disabled={savingSettings}
              >
                {savingSettings ? 'Menyimpan…' : 'Simpan Pengaturan Kuota'}
              </button>
            </div>
          </form>
        </div>

      <!-- TAB 2: KELOLA HOST & GRUP (FREE <-> HOST PRO) -->
      {:else}
        <div class="flex flex-col gap-4">
          <div class="pt-inset-group p-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <label class="input flex min-h-11 w-full flex-1 items-center gap-2 rounded-xl bg-base-200/60">
              <Icon name="search" size={14} class="text-base-content/65 shrink-0" />
              <input
                type="search"
                class="grow min-w-0 bg-transparent text-xs outline-none"
                placeholder="Cari nama Host, email, atau nama grup…"
                aria-label="Cari Host atau grup"
                bind:value={searchQuery}
              />
            </label>
            <div class="w-full min-w-0 overflow-x-auto pb-0.5 sm:w-auto">
              <div class="pt-segmented" role="group" aria-label="Filter paket Host">
                <button
                  type="button"
                  class="pt-seg-btn text-xs"
                  aria-pressed={planFilter === 'all'}
                  onclick={() => (planFilter = 'all')}
                >
                  Semua
                </button>
                <button
                  type="button"
                  class="pt-seg-btn text-xs"
                  aria-pressed={planFilter === 'pro'}
                  onclick={() => (planFilter = 'pro')}
                >
                  Host Pro
                </button>
                <button
                  type="button"
                  class="pt-seg-btn text-xs"
                  aria-pressed={planFilter === 'free'}
                  onclick={() => (planFilter = 'free')}
                >
                  Gratis
                </button>
              </div>
            </div>
          </div>

          {#if accountErr}
            <div role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} class="shrink-0" />
              <span>{accountErr}</span>
            </div>
          {/if}

          {#if filteredHosts.length === 0}
            <div class="pt-inset-group border-dashed p-6 text-center text-sm text-base-content/75">
              Tidak ada akun Host yang cocok dengan filter pencarian.
            </div>
          {:else}
            {@const pagedHosts = paginateItems(filteredHosts, hostsPage, hostsPageSize)}
            <div class="pt-scroll-list flex flex-col gap-3 pr-0.5">
              {#each pagedHosts.items as host (host.id)}
                {@const hostGroups = groupsByHostId.get(host.id) ?? []}
                {@const isHostPro = host.pro_group_count > 0}
                <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
                  <div class="px-4 py-3.5 sm:px-5 flex flex-wrap items-center justify-between gap-3">
                    <div class="min-w-0 flex-1">
                      <div class="flex flex-wrap items-center gap-1.5">
                        <span class="font-semibold text-sm text-base-content">{host.display_name}</span>
                        {#if isHostPro}
                          <span class="badge badge-success badge-soft badge-xs font-semibold gap-1">
                            <Icon name="star" size={10} />
                            Host Pro
                          </span>
                        {:else}
                          <span class="badge badge-ghost badge-xs">Gratis</span>
                        {/if}
                      </div>
                      <p class="mt-0.5 text-xs text-base-content/70 truncate">
                        {host.email ?? 'Tanpa email'} · {host.active_group_count} grup aktif · Gabung {formatDateId(host.created_at)}
                      </p>
                    </div>
                    {#if hostGroups.length > 0}
                      <button
                        type="button"
                        class={isHostPro
                          ? 'btn btn-outline min-h-11 shrink-0 rounded-xl px-3.5 text-xs font-semibold'
                          : 'btn btn-primary min-h-11 shrink-0 rounded-xl px-3.5 text-xs font-semibold gap-1.5'}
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
                      <span class="text-xs text-base-content/60">Belum punya grup</span>
                    {/if}
                  </div>

                  {#if hostGroups.length > 0}
                    <div class="divide-y divide-base-300/60 bg-base-200/35">
                      {#each hostGroups as g (g.id)}
                        <div class="px-4 py-2.5 sm:px-5 flex flex-wrap items-center justify-between gap-2 text-xs">
                          <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-center gap-1.5">
                              <span class="font-medium text-base-content">{g.name}</span>
                              <span class={g.status === 'active' ? 'badge badge-info badge-soft badge-xs' : 'badge badge-ghost badge-xs'}>
                                {g.status === 'active' ? 'Aktif' : 'Arsip'}
                              </span>
                              <span class={g.plan === 'pro' ? 'badge badge-success badge-soft badge-xs font-semibold' : 'badge badge-neutral badge-soft badge-xs'}>
                                {g.plan === 'pro' ? 'Pro' : 'Gratis'}
                              </span>
                            </div>
                            <p class="mt-0.5 text-base-content/70 num">
                              {g.session_count} sesi · {g.active_schedules_count} jadwal aktif
                            </p>
                          </div>
                          <button
                            type="button"
                            class="btn btn-ghost min-h-10 shrink-0 rounded-xl px-3 text-xs font-semibold text-primary"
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
            <div class="pt-inset-group overflow-hidden">
              <PaginationBar
                totalItems={filteredHosts.length}
                bind:page={hostsPage}
                bind:pageSize={hostsPageSize}
                itemLabel="akun host"
              />
            </div>
          {/if}
        </div>
      {/if}
    {/if}
  {/if}

  <Toast message={toastMsg} />
</section>
