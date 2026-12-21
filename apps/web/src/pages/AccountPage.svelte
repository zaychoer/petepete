<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { apiRequest, ApiClientError, type GroupSummary, type MeProfile } from '../lib/api';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import Toast from '../components/Toast.svelte';

  interface Props {
    me: MeProfile;
    groups: GroupSummary[];
    isNewHostSetup?: boolean;
    onUpdated: () => Promise<void>;
    onDismissSetup?: () => void;
    onRequestLogout: () => void;
    onDeleted: () => void;
    onNavigate: (path: string) => void;
  }

  let {
    me,
    groups,
    isNewHostSetup = false,
    onUpdated,
    onDismissSetup,
    onRequestLogout,
    onDeleted,
    onNavigate,
  }: Props = $props();

  let displayName = $state(untrack(() => me.display_name));
  let syncedName = $state(untrack(() => me.display_name));
  let isDirtyName = $state(false);
  let savingName = $state(false);
  let setupCompleted = $state(false);
  let nameNotice = $state<string | null>(null);
  let nameError = $state<string | null>(null);

  let showDeleteModal = $state(false);
  let archiveActiveGroups = $state(false);
  let archiveError = $state(false);
  let confirmWord = $state('');
  let confirmWordError = $state(false);
  let deleting = $state(false);
  let deleteError = $state<string | null>(null);

  let toastMsg = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  const hasProGroup = $derived(groups.some((g) => g.plan === 'pro'));
  const archivedGroupCount = $derived(groups.filter((g) => g.status !== 'active').length);
  const avatarInitials = $derived.by(() => {
    const parts = me.display_name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) return 'H';
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  });
  const hasUnsavedName = $derived(displayName.trim() !== me.display_name.trim());

  $effect(() => {
    const serverName = me.display_name;
    if (serverName !== syncedName) {
      syncedName = serverName;
      if (!isDirtyName) {
        displayName = serverName;
      }
    }
  });

  function showToast(msg: string) {
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    toastMsg = msg;
    toastTimer = setTimeout(() => {
      toastMsg = null;
      toastTimer = null;
    }, 4500);
  }

  onDestroy(() => {
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
  });

  async function saveProfile(e: Event) {
    e.preventDefault();
    if (savingName) return;

    const trimmed = displayName.trim();
    nameNotice = null;
    nameError = null;

    if (!trimmed) {
      nameError = 'Nama tampilan wajib diisi.';
      return;
    }
    if (trimmed.length < 2) {
      nameError = 'Nama tampilan minimal 2 karakter.';
      return;
    }
    if (trimmed === me.display_name.trim()) {
      displayName = trimmed;
      isDirtyName = false;
      nameNotice = 'Nama tampilan sudah sesuai dengan yang tersimpan.';
      if (isNewHostSetup) {
        setupCompleted = true;
      }
      return;
    }

    savingName = true;
    try {
      await apiRequest('/api/me', {
        method: 'PATCH',
        body: JSON.stringify({ display_name: trimmed }),
      });
      await onUpdated();
      syncedName = trimmed;
      displayName = trimmed;
      isDirtyName = false;
      nameNotice = 'Nama tampilan berhasil diperbarui.';
      if (isNewHostSetup) {
        setupCompleted = true;
      }
      showToast('Nama tampilan diperbarui.');
    } catch (err) {
      nameError = err instanceof ApiClientError ? err.message : 'Gagal menyimpan nama tampilan.';
    } finally {
      savingName = false;
    }
  }

  function exportAccountSummary() {
    if (typeof window === 'undefined' || typeof document === 'undefined') return;
    const today = new Date().toISOString().slice(0, 10);
    const payload = {
      exported_at: new Date().toISOString(),
      source: 'petepete.zaycho.id',
      note: 'Ringkasan data akun dan daftar grup milik Host sesuai hak portabilitas UU PDP.',
      profile: {
        id: me.id,
        email: me.email,
        display_name: me.display_name,
        active_group_count: me.active_group_count,
        billed_session_count: me.billed_session_count,
      },
      groups: groups.map((g) => ({
        id: g.id,
        name: g.name,
        template: g.template,
        status: g.status,
        plan: g.plan,
        rounding_unit: g.rounding_unit,
        created_at: g.created_at,
      })),
    };

    try {
      const blob = new Blob([JSON.stringify(payload, null, 2)], {
        type: 'application/json;charset=utf-8',
      });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `petepete-data-akun-${today}.json`;
      document.body.appendChild(link);
      link.click();
      link.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      showToast('Ringkasan data akun (JSON) berhasil diunduh.');
    } catch {
      showToast('Gagal menyiapkan berkas unduhan di peramban ini.');
    }
  }

  function openDeleteModal() {
    archiveActiveGroups = false;
    archiveError = false;
    confirmWord = '';
    confirmWordError = false;
    deleteError = null;
    showDeleteModal = true;
  }

  function closeDeleteModal() {
    if (deleting) return;
    showDeleteModal = false;
  }

  async function handleDeleteAccount(e: Event) {
    e.preventDefault();
    if (deleting || me.billed_session_count > 0) return;

    archiveError = false;
    confirmWordError = false;
    deleteError = null;

    if (me.active_group_count > 0 && !archiveActiveGroups) {
      archiveError = true;
      deleteError = 'Centang persetujuan pengarsipan grup aktif terlebih dahulu.';
      return;
    }

    if (confirmWord.trim().toUpperCase() !== 'HAPUS') {
      confirmWordError = true;
      deleteError = 'Ketik kata HAPUS dengan benar untuk mengonfirmasi penghapusan akun.';
      return;
    }

    deleting = true;
    try {
      await apiRequest('/api/me', {
        method: 'DELETE',
        body: JSON.stringify({ archive_active_groups: archiveActiveGroups }),
      });
      showDeleteModal = false;
      onDeleted();
    } catch (err) {
      deleteError = err instanceof ApiClientError ? err.message : 'Gagal menghapus akun.';
    } finally {
      deleting = false;
    }
  }

  function finishSetup() {
    onDismissSetup?.();
    onNavigate('/');
  }
</script>

<section class="flex w-full min-w-0 flex-col gap-5 sm:gap-6">
  <!-- Header Bar Selaras Rel Operate (max-w-6xl) -->
  <div class="flex flex-col items-start gap-1">
    <button
      type="button"
      class="btn btn-ghost min-h-11 -ml-2.5 gap-1.5 rounded-xl px-2.5 text-xs font-semibold text-base-content/75 hover:text-base-content"
      onclick={() => {
        onDismissSetup?.();
        onNavigate('/');
      }}
    >
      <Icon name="arrow-left" size={15} />
      <span>Beranda</span>
    </button>
    <h1 class="font-display text-2xl font-bold tracking-tight text-base-content sm:text-3xl">
      Pengaturan Akun &amp; Privasi
    </h1>
    <p class="text-sm text-base-content/75">
      Kelola identitas Host, portabilitas data pribadi UU PDP, dan sesi perangkatmu.
    </p>
  </div>

  {#if isNewHostSetup}
    <div
      role="status"
      aria-live="polite"
      class="pt-piko-banner flex flex-col gap-3 rounded-box border border-base-300/70 px-5 py-4 sm:flex-row sm:items-center sm:justify-between"
    >
      <div class="flex items-center gap-3.5 min-w-0">
        <img
          src="/brand/piko.webp"
          alt="Maskot Piko"
          width="52"
          height="52"
          class="h-13 w-13 shrink-0 object-contain"
          decoding="async"
        />
        <div class="min-w-0 space-y-0.5">
          <p class="font-display text-sm font-bold text-[var(--pt-piko-ink)]">Selamat datang di petepete!</p>
          <p class="text-xs leading-relaxed text-[var(--pt-piko-ink)]/85">
            Lengkapi nama tampilanmu dulu agar peserta grup langsung mengenalimu di catatan patungan.
          </p>
        </div>
      </div>
      {#if setupCompleted}
        <button
          type="button"
          class="btn btn-primary min-h-11 shrink-0 gap-1.5 rounded-xl px-4 text-xs font-semibold"
          onclick={finishSetup}
        >
          <span>Lanjut ke Beranda</span>
          <Icon name="arrow-right" size={15} />
        </button>
      {/if}
    </div>
  {/if}

  <!-- Tata Letak 2 Kolom Asimetris (5/7) Selaras Beranda -->
  <div class="grid grid-cols-1 items-start gap-5 lg:grid-cols-12 lg:gap-6">
    <!-- Kolom Kiri (5/12): Kartu Identitas Host & Ringkasan Paket -->
    <div class="flex flex-col gap-5 lg:col-span-5">
      <div class="pt-hero-saldo">
        <div class="flex items-center gap-4 p-5 sm:p-6">
          <div
            class="flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl bg-secondary font-display text-lg font-extrabold text-secondary-content shadow-xs"
            aria-hidden="true"
          >
            {avatarInitials}
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <p class="truncate font-display text-lg font-bold text-base-content">{me.display_name}</p>
              {#if hasProGroup}
                <span class="pt-gold-badge inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-bold">
                  <Icon name="star" size={11} />
                  Host Pro
                </span>
              {:else}
                <span class="badge badge-neutral badge-soft badge-sm font-semibold">Paket Gratis</span>
              {/if}
            </div>
            <p class="mt-0.5 truncate text-xs font-medium pt-hero-sub">
              {me.email ?? 'Email akun belum tersedia'}
            </p>
            {#if me.is_admin}
              <p class="mt-1 inline-flex items-center gap-1 text-[11px] font-semibold text-secondary">
                <Icon name="shield" size={12} />
                <span>Akses Admin Platform aktif</span>
              </p>
            {/if}
          </div>
        </div>

        <!-- Strip Metrik Akun Flush (Zero Nested Cards) -->
        <div class="pt-hero-strip grid grid-cols-3 divide-x divide-base-content/10">
          <button
            type="button"
            class="flex min-h-16 flex-col justify-center gap-0.5 px-4 py-3 text-left transition-colors hover:bg-base-100/45"
            onclick={() => onNavigate('/groups')}
          >
            <span class="text-[11px] font-medium text-base-content/70">Grup Aktif</span>
            <strong class="num font-display text-lg font-extrabold text-base-content">
              {me.active_group_count}
            </strong>
          </button>

          <div class="flex min-h-16 flex-col justify-center gap-0.5 px-4 py-3">
            <span class="text-[11px] font-medium text-base-content/70">Sesi Ditagih</span>
            <strong
              class={`num font-display text-lg font-extrabold ${
                me.billed_session_count > 0 ? 'text-warning' : 'text-base-content'
              }`}
            >
              {me.billed_session_count}
            </strong>
          </div>

          <button
            type="button"
            class="flex min-h-16 flex-col justify-center gap-0.5 px-4 py-3 text-left transition-colors hover:bg-base-100/45"
            onclick={() => onNavigate('/groups')}
          >
            <span class="text-[11px] font-medium text-base-content/70">Diarsipkan</span>
            <strong class="num font-display text-lg font-extrabold text-base-content/80">
              {archivedGroupCount}
            </strong>
          </button>
        </div>
      </div>

      <!-- Ringkasan Perlindungan Data & Non-Kustodian (Tenang & Informatif) -->
      <div class="pt-inset-group p-5 flex flex-col gap-3">
        <div class="flex items-start gap-3">
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-secondary/12 text-secondary">
            <Icon name="shield" size={18} />
          </span>
          <div class="min-w-0 space-y-1">
            <h2 class="font-display text-sm font-bold text-base-content">
              Kepatuhan UU PDP &amp; Non-Kustodian
            </h2>
            <p class="text-xs leading-relaxed text-base-content/75">
              petepete hanya menyimpan catatan patungan dan buku kas tanpa menampung dana. Email serta nomor WA tidak pernah ditampilkan pada tautan publik.
            </p>
          </div>
        </div>
        <div class="flex flex-wrap gap-2 pt-0.5">
          <button
            type="button"
            class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
            onclick={() => onNavigate('/privacy')}
          >
            Kebijakan Privasi
          </button>
          <button
            type="button"
            class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
            onclick={() => onNavigate('/terms')}
          >
            Syarat &amp; Ketentuan
          </button>
        </div>
      </div>
    </div>

    <!-- Kolom Kanan (7/12): Profil Host, Privasi/Sesi, dan Zona Bahaya -->
    <div class="flex flex-col gap-5 lg:col-span-7">
      <!-- Formulir Profil Host (Inline Input + Simpan pada Desktop) -->
      <div class="pt-inset-group p-5 sm:p-6">
        <form class="flex flex-col gap-4" novalidate onsubmit={saveProfile}>
          <div class="space-y-0.5">
            <h2 class="font-display text-base font-bold text-base-content">Profil Host</h2>
            <p id="account-name-hint" class="text-xs text-base-content/75">
              Nama ini muncul di daftar anggota, pengingat WhatsApp, dan tautan bagikan grup.
            </p>
          </div>

          <div class="flex flex-col gap-2.5 sm:flex-row sm:items-end">
            <div class="flex min-w-0 flex-1 flex-col gap-1.5">
              <label for="account-display-name" class="text-xs font-semibold text-base-content/85">
                Nama tampilan
              </label>
              <input
                id="account-display-name"
                type="text"
                name="display_name"
                autocomplete="name"
                class="input min-h-11 w-full rounded-xl"
                class:input-error={Boolean(nameError)}
                aria-invalid={nameError ? 'true' : undefined}
                aria-describedby={nameError ? 'account-name-error' : 'account-name-hint'}
                bind:value={displayName}
                oninput={() => {
                  isDirtyName = true;
                  nameError = null;
                  nameNotice = null;
                }}
                maxlength="60"
                placeholder="Contoh: Raka Pratama"
              />
            </div>

            <button
              type="submit"
              class={`btn min-h-11 shrink-0 rounded-xl px-5 text-sm font-semibold ${
                hasUnsavedName || isNewHostSetup ? 'btn-primary' : 'btn-outline'
              }`}
              disabled={savingName}
            >
              {savingName ? 'Menyimpan…' : 'Simpan Nama'}
            </button>
          </div>

          {#if nameNotice}
            <div role="status" aria-live="polite" class="alert alert-success alert-soft text-xs">
              <Icon name="check-circle" size={16} class="shrink-0" />
              <span>{nameNotice}</span>
            </div>
          {/if}
          {#if nameError}
            <div id="account-name-error" role="alert" class="alert alert-error alert-soft text-xs">
              <Icon name="alert" size={16} class="shrink-0" />
              <span>{nameError}</span>
            </div>
          {/if}
        </form>
      </div>

      <!-- Portabilitas Data & Sesi -->
      <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
        <div class="px-5 py-4 sm:px-6">
          <h2 class="font-display text-base font-bold text-base-content">Data &amp; Sesi Perangkat</h2>
        </div>

        <button
          type="button"
          class="pt-row-interactive flex min-h-16 w-full items-center justify-between gap-3 px-5 py-3.5 text-left sm:px-6"
          onclick={exportAccountSummary}
        >
          <span class="flex min-w-0 items-center gap-3.5">
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-info/14 text-info">
              <Icon name="download" size={18} />
            </span>
            <span class="min-w-0">
              <span class="block text-sm font-semibold text-base-content">
                Unduh Ringkasan Data Akun (JSON)
              </span>
              <span class="block text-xs text-base-content/75">
                Salinan profil dan daftar grup sesuai hak portabilitas UU PDP
              </span>
            </span>
          </span>
          <Icon name="arrow-right" size={15} class="shrink-0 text-base-content/50" />
        </button>

        <button
          type="button"
          class="pt-row-interactive flex min-h-16 w-full items-center justify-between gap-3 px-5 py-3.5 text-left sm:px-6"
          onclick={onRequestLogout}
        >
          <span class="flex min-w-0 items-center gap-3.5">
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-base-300/60 text-base-content/80">
              <Icon name="logout" size={18} />
            </span>
            <span class="min-w-0">
              <span class="block text-sm font-semibold text-base-content">Keluar dari Akun</span>
              <span class="block text-xs text-base-content/75">
                Akhiri sesi Host di perangkat ini
              </span>
            </span>
          </span>
          <Icon name="arrow-right" size={15} class="shrink-0 text-base-content/50" />
        </button>
      </div>

      <!-- Zona Bahaya (Terkendali & Jelas, Tanpa Border Merah Mencolok) -->
      <div class="pt-inset-group overflow-hidden">
        <div class="flex items-start gap-3.5 p-5 sm:p-6">
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-error/12 text-error">
            <Icon name="trash" size={18} />
          </span>
          <div class="min-w-0 flex-1 space-y-3">
            <div class="space-y-1">
              <h2 class="font-display text-base font-bold text-error">Hapus Akun Permanen</h2>
              <p class="text-xs leading-relaxed text-base-content/80 sm:text-sm">
                Menghapus akun akan menghapus permanen email, pengenal Google, dan nomor WA Anda. Nama Anda pada riwayat buku kas grup akan diubah menjadi <strong>"Mantan anggota"</strong> agar saldo grup tetap seimbang.
              </p>
            </div>

            {#if me.billed_session_count > 0}
              <div role="status" class="rounded-xl bg-warning/12 px-4 py-3 text-xs leading-relaxed text-base-content flex items-start gap-2.5">
                <Icon name="alert" size={16} class="mt-0.5 shrink-0 text-warning" />
                <span>
                  Anda masih memiliki <strong>{me.billed_session_count} sesi berstatus Ditagih</strong>. Selesaikan atau batalkan tagihannya dulu sebelum menghapus akun.
                </span>
              </div>
              <div class="flex justify-end">
                <button
                  type="button"
                  class="btn btn-outline min-h-11 gap-1.5 rounded-xl px-4 text-xs font-semibold"
                  onclick={() => onNavigate('/groups')}
                >
                  <span>Lihat Grup Aktif</span>
                  <Icon name="arrow-right" size={14} />
                </button>
              </div>
            {:else}
              <div class="flex justify-end">
                <button
                  type="button"
                  class="btn btn-outline btn-error min-h-11 gap-1.5 rounded-xl px-4 text-xs font-semibold"
                  onclick={openDeleteModal}
                >
                  <Icon name="trash" size={15} />
                  <span>Hapus Akun Permanen…</span>
                </button>
              </div>
            {/if}
          </div>
        </div>
      </div>
    </div>
  </div>
</section>

<!-- Fluid Sheet Konfirmasi Hapus Akun Permanen -->
<Modal open={showDeleteModal} label="Konfirmasi hapus akun permanen" onClose={closeDeleteModal}>
  <form class="flex flex-col gap-3.5" novalidate onsubmit={handleDeleteAccount}>
    <div class="space-y-1">
      <h2 class="font-display text-lg font-bold text-error">Hapus Akun Permanen?</h2>
      <p class="text-sm text-base-content/80">
        Tindakan ini tidak dapat dibatalkan. Sebelum melanjutkan, pastikan Anda sudah mengunduh ringkasan data akun jika diperlukan.
      </p>
    </div>

    <ul class="list-disc space-y-1 rounded-xl bg-base-200/70 py-3 pr-4 pl-8 text-sm text-base-content/85">
      <li>Email, pengenal Google, dan nomor WA dihapus permanen tanpa pemetaan balik.</li>
      <li>Semua sesi login di seluruh perangkat langsung dicabut.</li>
      <li>Nama pada riwayat buku kas grup berubah menjadi <strong>"Mantan anggota"</strong>.</li>
      {#if me.active_group_count > 0}
        <li>
          Semua <strong>{me.active_group_count} grup aktif</strong> akan diarsipkan dan tautan berbaginya dinonaktifkan.
        </li>
      {/if}
    </ul>

    {#if me.active_group_count > 0}
      <label
        class={`flex min-h-11 cursor-pointer items-start gap-3 rounded-xl border px-3.5 py-2.5 text-sm ${
          archiveError
            ? 'border-error bg-error/8 text-base-content'
            : 'border-base-300 bg-base-100 text-base-content'
        }`}
      >
        <input
          type="checkbox"
          class="checkbox checkbox-error checkbox-sm mt-0.5 shrink-0"
          aria-invalid={archiveError ? 'true' : undefined}
          bind:checked={archiveActiveGroups}
          onchange={() => {
            archiveError = false;
            deleteError = null;
          }}
        />
        <span>
          Saya setuju mengarsipkan semua <strong>{me.active_group_count} grup aktif</strong> (jadwal rutin berhenti dan tautan berbagi dinonaktifkan) lalu menghapus akun.
        </span>
      </label>
    {/if}

    <div class="flex flex-col gap-1.5">
      <label for="confirm-delete-word" class="text-sm font-medium text-base-content">
        Ketik <strong>HAPUS</strong> untuk konfirmasi
      </label>
      <input
        id="confirm-delete-word"
        type="text"
        name="confirm_delete"
        autocomplete="off"
        spellcheck="false"
        class="input min-h-11 w-full rounded-xl font-mono tracking-wider"
        class:input-error={confirmWordError}
        aria-invalid={confirmWordError ? 'true' : undefined}
        aria-describedby={deleteError ? 'delete-account-error' : undefined}
        placeholder="HAPUS"
        bind:value={confirmWord}
        oninput={() => {
          confirmWordError = false;
          deleteError = null;
        }}
      />
    </div>

    {#if deleteError}
      <div id="delete-account-error" role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} />
        <span>{deleteError}</span>
      </div>
    {/if}

    <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
      <button
        type="button"
        class="btn btn-ghost min-h-11 rounded-xl"
        disabled={deleting}
        onclick={closeDeleteModal}
      >
        Batal
      </button>
      <button
        type="submit"
        class="btn btn-error min-h-11 rounded-xl font-semibold"
        disabled={deleting}
      >
        {deleting ? 'Menghapus…' : 'Hapus Akun Permanen'}
      </button>
    </div>
  </form>
</Modal>

<Toast message={toastMsg} />
