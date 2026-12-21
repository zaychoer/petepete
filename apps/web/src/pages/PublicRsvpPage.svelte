<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    type PublicRsvpPayload,
  } from '../lib/api';
  import Icon from '../components/Icon.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import Toast from '../components/Toast.svelte';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    rsvpToken: string;
  }
  let { rsvpToken }: Props = $props();

  type RsvpChoice = 'yes' | 'maybe' | 'no';
  type RsvpMode = 'existing' | 'guest';
  type RsvpMember = PublicRsvpPayload['members'][number];

  const CHOICE_ORDER: RsvpChoice[] = ['yes', 'maybe', 'no'];
  const CHOICE_LABELS: Record<RsvpChoice, string> = {
    yes: 'Ikut',
    maybe: 'Ragu',
    no: 'Tidak',
  };

  function selfStorageKey(token: string): string {
    return `petepete_rsvp_self_${token}`;
  }

  function readSavedSelfId(token: string): string {
    try {
      return localStorage.getItem(selfStorageKey(token)) ?? '';
    } catch {
      return '';
    }
  }

  function writeSavedSelfId(token: string, memberId: string) {
    savedSelfMemberId = memberId;
    try {
      if (memberId) localStorage.setItem(selfStorageKey(token), memberId);
    } catch {
      // Abaikan bila localStorage dibatasi di WebView
    }
  }

  function formatTimeId(d: Date): string {
    return new Intl.DateTimeFormat('id-ID', {
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }).format(d);
  }

  function formatDayDateId(d: Date): string {
    return new Intl.DateTimeFormat('id-ID', {
      weekday: 'short',
      day: 'numeric',
      month: 'short',
      year: 'numeric',
    }).format(d);
  }

  function formatSessionSchedule(startsAt: string, endsAt: string | null): string {
    const start = new Date(startsAt);
    if (Number.isNaN(start.getTime())) return startsAt;
    const startDate = formatDayDateId(start);
    const startTime = formatTimeId(start);
    if (!endsAt) return `${startDate} · ${startTime}`;
    const end = new Date(endsAt);
    if (Number.isNaN(end.getTime())) return `${startDate} · ${startTime}`;
    const endDate = formatDayDateId(end);
    const endTime = formatTimeId(end);
    if (startDate === endDate) {
      return startTime === endTime ? `${startDate} · ${startTime}` : `${startDate} · ${startTime} - ${endTime}`;
    }
    return `${startDate}, ${startTime} - ${endDate}, ${endTime}`;
  }

  let loading = $state(true);
  let refreshing = $state(false);
  let error = $state<string | null>(null);
  let data = $state<PublicRsvpPayload | null>(null);

  let mode = $state<RsvpMode>('existing');
  let selectedMemberId = $state('');
  let savedSelfMemberId = $state('');
  let guestName = $state('');
  let rsvpChoice = $state<RsvpChoice>('yes');
  let submitting = $state(false);
  let successMsg = $state<string | null>(null);
  let submitErr = $state<string | null>(null);
  let toastText = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let lastFetchedAt = 0;
  let formEl = $state<HTMLFormElement | null>(null);
  let rosterPage = $state(1);
  let rosterPageSize = $state(12);
  const previousTitle = typeof document !== 'undefined' ? document.title : 'Konfirmasi Kehadiran : Petepete';

  function showToast(msg: string) {
    if (toastTimer) clearTimeout(toastTimer);
    toastText = msg;
    toastTimer = setTimeout(() => {
      if (toastText === msg) toastText = null;
    }, 2600);
  }

  function syncChoiceForMember(memberId: string, membersList: RsvpMember[]) {
    const found = membersList.find((m) => m.member_id === memberId);
    if (found && (found.rsvp === 'yes' || found.rsvp === 'maybe' || found.rsvp === 'no')) {
      rsvpChoice = found.rsvp;
    } else {
      rsvpChoice = 'yes';
    }
  }

  async function loadRsvp(silent = false) {
    const reqToken = rsvpToken;
    if (!silent) {
      loading = !data;
    } else {
      refreshing = true;
    }
    if (!silent) error = null;
    try {
      const res = await apiRequest<PublicRsvpPayload>(`/api/public/rsvp/${reqToken}`);
      if (reqToken !== rsvpToken) return;
      data = res;
      error = null;
      lastFetchedAt = Date.now();
      if (typeof document !== 'undefined') {
        document.title = `${res.session_title} (${res.group_name}) : Petepete`;
      }
      if (res.members.length === 0) {
        mode = 'guest';
        selectedMemberId = '';
      } else if (!selectedMemberId && savedSelfMemberId && res.members.some((m) => m.member_id === savedSelfMemberId)) {
        selectedMemberId = savedSelfMemberId;
        syncChoiceForMember(savedSelfMemberId, res.members);
      } else if (selectedMemberId && !res.members.some((m) => m.member_id === selectedMemberId)) {
        selectedMemberId = '';
      }
    } catch (err) {
      if (reqToken !== rsvpToken) return;
      if (!silent || !data) {
        error =
          err instanceof ApiClientError
            ? err.message
            : 'Gagal memuat tautan kehadiran. Periksa koneksi internetmu.';
      }
    } finally {
      if (reqToken === rsvpToken) {
        loading = false;
        refreshing = false;
      }
    }
  }

  // Reaktif terhadap perubahan rsvpToken pada navigasi SPA
  $effect(() => {
    const currentToken = rsvpToken;
    if (currentToken) {
      untrack(() => {
        data = null;
        error = null;
        successMsg = null;
        submitErr = null;
        toastText = null;
        guestName = '';
        selectedMemberId = '';
        savedSelfMemberId = readSavedSelfId(currentToken);
        mode = 'existing';
        rsvpChoice = 'yes';
        loading = true;
        void loadRsvp(false);
      });
    }
  });

  // Refresh senyap saat kembali ke tab (tidak menghapus layar bila offline sesaat)
  $effect(() => {
    if (typeof document === 'undefined') return;
    const onVisible = () => {
      if (document.visibilityState === 'visible' && data && Date.now() - lastFetchedAt > 5000) {
        void loadRsvp(true);
      }
    };
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      document.removeEventListener('visibilitychange', onVisible);
    };
  });

  onDestroy(() => {
    if (toastTimer) clearTimeout(toastTimer);
    if (typeof document !== 'undefined') {
      document.title = previousTitle;
    }
  });

  function switchMode(next: RsvpMode) {
    if (mode !== next) {
      mode = next;
      successMsg = null;
      submitErr = null;
    }
  }

  function handleModeKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft' || e.key === 'Home' || e.key === 'End') {
      e.preventDefault();
      const next: RsvpMode =
        e.key === 'Home'
          ? 'existing'
          : e.key === 'End'
            ? 'guest'
            : mode === 'existing'
              ? 'guest'
              : 'existing';
      switchMode(next);
      document.getElementById(`pr-tab-${next}`)?.focus();
    }
  }

  function handleChoiceKeydown(e: KeyboardEvent, idx: number) {
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') nextIdx = (idx + 1) % CHOICE_ORDER.length;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') nextIdx = (idx - 1 + CHOICE_ORDER.length) % CHOICE_ORDER.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = CHOICE_ORDER.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    const nextChoice = CHOICE_ORDER[nextIdx];
    rsvpChoice = nextChoice;
    successMsg = null;
    submitErr = null;
    document.getElementById(`pr-choice-${nextChoice}`)?.focus();
  }

  function selectMemberFromRoster(m: RsvpMember) {
    if (!data || data.read_only) return;
    mode = 'existing';
    selectedMemberId = m.member_id;
    syncChoiceForMember(m.member_id, data.members);
    successMsg = null;
    submitErr = null;
    formEl?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
  }

  async function handleSubmit(e: Event) {
    e.preventDefault();
    if (!data || submitting) return;
    successMsg = null;
    submitErr = null;

    if (mode === 'existing') {
      if (!selectedMemberId) {
        submitErr = 'Pilih namamu dari daftar anggota terlebih dahulu.';
        return;
      }
    } else {
      const cleaned = guestName.trim();
      if (!cleaned) {
        submitErr = 'Ketik nama panggilanmu terlebih dahulu.';
        return;
      }
    }

    const submittedMode = mode;
    const submittedGuestName = guestName.trim();
    const submittedMemberId = selectedMemberId;
    const submittedChoice = rsvpChoice;
    const chosenName =
      submittedMode === 'existing'
        ? (data.members.find((m) => m.member_id === submittedMemberId)?.display_name ?? 'Kamu')
        : submittedGuestName;

    submitting = true;
    try {
      const res = await apiRequest<{ member_id?: string } | null>(`/api/public/rsvp/${rsvpToken}`, {
        method: 'POST',
        body: JSON.stringify(
          submittedMode === 'existing'
            ? { member_id: submittedMemberId, rsvp: submittedChoice }
            : { guest_name: submittedGuestName, rsvp: submittedChoice },
        ),
      });
      await loadRsvp(true);

      let resolvedMemberId = submittedMode === 'existing' ? submittedMemberId : (res?.member_id ?? '');
      if (submittedMode === 'guest') {
        guestName = '';
        if (!resolvedMemberId && data) {
          const matched = [...data.members]
            .reverse()
            .find((m) => m.display_name.toLowerCase() === submittedGuestName.toLowerCase());
          resolvedMemberId = matched?.member_id ?? '';
        }
        if (resolvedMemberId) {
          mode = 'existing';
          selectedMemberId = resolvedMemberId;
        }
      }
      if (resolvedMemberId) {
        writeSavedSelfId(rsvpToken, resolvedMemberId);
      }

      const msg = `Tercatat: ${chosenName} · ${CHOICE_LABELS[submittedChoice]}.`;
      successMsg = msg;
      showToast(msg);
    } catch (err) {
      submitErr = err instanceof ApiClientError ? err.message : 'Gagal mengirim konfirmasi kehadiran.';
    } finally {
      submitting = false;
    }
  }

  const selectedMember = $derived(
    data?.members.find((m) => m.member_id === selectedMemberId) ?? null,
  );
  const overwriteWarning = $derived.by(() => {
    if (mode !== 'existing' || !selectedMember) return null;
    if (selectedMember.rsvp === 'none') return null;
    if (savedSelfMemberId && selectedMember.member_id === savedSelfMemberId) return null;
    const label = CHOICE_LABELS[selectedMember.rsvp];
    return `${selectedMember.display_name} sudah menjawab ${label}. Pastikan ini namamu sebelum mengubah.`;
  });

  const yesCount = $derived((data?.members ?? []).filter((m) => m.rsvp === 'yes').length);
  const maybeCount = $derived((data?.members ?? []).filter((m) => m.rsvp === 'maybe').length);
  const noCount = $derived((data?.members ?? []).filter((m) => m.rsvp === 'no').length);

  const sortedMembers = $derived.by(() => {
    const list = data?.members ?? [];
    const rank: Record<RsvpMember['rsvp'], number> = {
      yes: 0,
      maybe: 1,
      none: 2,
      no: 3,
    };
    return [...list].sort((a, b) => rank[a.rsvp] - rank[b.rsvp]);
  });
</script>

<section class="mx-auto flex w-full min-w-0 max-w-lg flex-col gap-4 py-2 sm:py-4">
  {#if loading}
    <div
      class="flex w-full flex-col gap-4"
      role="status"
      aria-busy="true"
      aria-label="Memuat konfirmasi kehadiran"
    >
      <div class="skeleton h-36 w-full rounded-box"></div>
      <div class="skeleton h-60 w-full rounded-box"></div>
      <div class="skeleton h-44 w-full rounded-box"></div>
    </div>
  {:else if error || !data}
    <div role="alert" class="pt-inset-group p-5 flex flex-col gap-4">
      <div class="flex items-start gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-error/12 text-error">
          <Icon name="alert" size={20} />
        </div>
        <div class="min-w-0 flex-1">
          <h1 class="font-display text-lg font-bold text-base-content">Tautan kehadiran tidak dapat dimuat</h1>
          <p class="mt-1 text-sm text-base-content/75">
            {error ?? 'Tautan konfirmasi kehadiran tidak ditemukan atau sudah tidak berlaku.'}
          </p>
          <p class="mt-1.5 text-xs text-base-content/70">
            Periksa koneksi internetmu, atau minta tautan terbaru ke Host di grup WhatsApp.
          </p>
        </div>
      </div>
      <div class="flex justify-end">
        <button
          type="button"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold gap-1.5 sm:w-auto"
          onclick={() => loadRsvp(false)}
        >
          <Icon name="refresh" size={14} />
          <span>Coba Lagi</span>
        </button>
      </div>
    </div>
  {:else}
    <!-- Kartu 1: Header Sesi + Strip Kuota Kehadiran 3-Sel (Apple Inset Surface) -->
    <div class="pt-inset-group overflow-hidden">
      <div class="px-5 py-4 flex flex-col gap-2.5">
        <div class="flex flex-col gap-2.5 sm:flex-row sm:items-start sm:justify-between">
          <div class="min-w-0 flex-1">
            <h1 class="text-2xl font-bold leading-tight text-base-content">{data.session_title}</h1>
            <p class="mt-1.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-xs text-base-content/75">
              <span class="font-semibold text-base-content/90">{data.group_name}</span>
              <span aria-hidden="true">·</span>
              <span class="inline-flex items-center gap-1">
                <Icon name="calendar" size={13} class="shrink-0" />
                <time datetime={data.starts_at}>{formatSessionSchedule(data.starts_at, data.ends_at)}</time>
              </span>
            </p>
          </div>
          <div class="flex flex-wrap items-center justify-between gap-2 shrink-0 sm:justify-end">
            {#if data.read_only}
              <span class="badge badge-neutral badge-soft badge-sm gap-1">
                <Icon name="clock" size={11} />
                Absen Ditutup
              </span>
            {:else}
              <span class="badge badge-success badge-soft badge-sm gap-1">
                <Icon name="circle-dot" size={11} />
                Absen Dibuka
              </span>
            {/if}
            <button
              type="button"
              aria-label="Perbarui daftar kehadiran"
              class="btn btn-ghost min-h-11 shrink-0 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
              disabled={refreshing}
              onclick={() => loadRsvp(true)}
            >
              <Icon name="refresh" size={14} class={refreshing ? 'animate-spin' : ''} />
              <span>{refreshing ? 'Memuat…' : 'Perbarui'}</span>
            </button>
          </div>
        </div>
      </div>

      <div class="pt-specimen-strip border-t border-base-300/70" aria-label="Ringkasan jumlah kehadiran">
        <div class="pt-specimen-cell">
          <span class="text-xs font-medium text-base-content/70">Ikut</span>
          <strong class="num text-lg font-bold text-success">{yesCount}</strong>
        </div>
        <div class="pt-specimen-cell">
          <span class="text-xs font-medium text-base-content/70">Ragu</span>
          <strong class="num text-lg font-bold text-warning">{maybeCount}</strong>
        </div>
        <div class="pt-specimen-cell">
          <span class="text-xs font-medium text-base-content/70">Tidak</span>
          <strong class="num text-lg font-bold text-base-content/75">{noCount}</strong>
        </div>
      </div>
    </div>

    <!-- Kartu 2: Status Ditutup atau Formulir Konfirmasi Kehadiran -->
    {#if data.read_only}
      <div role="status" class="pt-inset-group p-4 sm:p-5 flex items-start gap-3">
        <Icon name="info" size={18} class="text-info mt-0.5 shrink-0" />
        <div class="min-w-0 text-sm">
          <p class="font-semibold text-base-content">Konfirmasi kehadiran sudah ditutup</p>
          <p class="mt-0.5 text-xs text-base-content/75">
            Tagihan sesi ini sudah diterbitkan. Hubungi Host di grup WhatsApp jika ada perubahan kehadiranmu.
          </p>
        </div>
      </div>
    {:else}
      <div class="pt-inset-group p-5">
        <form bind:this={formEl} class="flex flex-col gap-4" onsubmit={handleSubmit} novalidate>
          <div>
            <h2 class="font-display text-base font-bold text-base-content">Konfirmasi Kehadiran</h2>
            <p class="mt-0.5 text-xs text-base-content/70">
              Pilih namamu atau ketik nama baru, lalu tentukan status kehadiranmu.
            </p>
          </div>

          <!-- Pemilih Mode Anggota / Tamu Baru (Grid Penuh, WAI-ARIA Lengkap) -->
          <div
            role="tablist"
            aria-label="Pilih cara konfirmasi"
            class="pt-segmented grid w-full grid-cols-2"
          >
            <button
              id="pr-tab-existing"
              type="button"
              role="tab"
              aria-selected={mode === 'existing'}
              aria-controls="pr-panel-identity"
              tabindex={mode === 'existing' ? 0 : -1}
              class="pt-seg-btn w-full"
              disabled={data.members.length === 0}
              onclick={() => switchMode('existing')}
              onkeydown={handleModeKeydown}
            >
              Anggota ({data.members.length})
            </button>
            <button
              id="pr-tab-guest"
              type="button"
              role="tab"
              aria-selected={mode === 'guest'}
              aria-controls="pr-panel-identity"
              tabindex={mode === 'guest' ? 0 : -1}
              class="pt-seg-btn w-full"
              onclick={() => switchMode('guest')}
              onkeydown={handleModeKeydown}
            >
              Tamu Baru
            </button>
          </div>

          <div
            id="pr-panel-identity"
            role="tabpanel"
            aria-labelledby={mode === 'existing' ? 'pr-tab-existing' : 'pr-tab-guest'}
            class="flex flex-col gap-2"
          >
            {#if mode === 'existing'}
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Nama Anggota</span>
                <select
                  name="member_id"
                  aria-invalid={Boolean(submitErr && !selectedMemberId)}
                  aria-describedby={submitErr ? 'pr-submit-err' : undefined}
                  class={submitErr && !selectedMemberId
                    ? 'select select-error min-h-11 w-full rounded-xl'
                    : 'select min-h-11 w-full rounded-xl'}
                  value={selectedMemberId}
                  onchange={(e) => {
                    selectedMemberId = (e.currentTarget as HTMLSelectElement).value;
                    if (data) syncChoiceForMember(selectedMemberId, data.members);
                    successMsg = null;
                    submitErr = null;
                  }}
                  required
                >
                  <option value="" disabled>Pilih namamu…</option>
                  {#each data.members as m (m.member_id)}
                    <option value={m.member_id}>
                      {m.display_name}{m.member_id === savedSelfMemberId ? ' (Kamu)' : ''}{m.rsvp === 'yes'
                        ? ' · Saat ini: Ikut'
                        : m.rsvp === 'maybe'
                          ? ' · Saat ini: Ragu'
                          : m.rsvp === 'no'
                            ? ' · Saat ini: Tidak'
                            : ''}
                    </option>
                  {/each}
                </select>
              </label>

              {#if overwriteWarning}
                <p class="flex items-start gap-2 rounded-xl bg-warning/12 px-3 py-2.5 text-xs text-base-content/85">
                  <Icon name="alert" size={14} class="text-warning mt-0.5 shrink-0" />
                  <span>{overwriteWarning}</span>
                </p>
              {/if}
            {:else}
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Nama Panggilan Tamu</span>
                <input
                  type="text"
                  name="guest_name"
                  autocomplete="name"
                  aria-invalid={Boolean(submitErr && !guestName.trim())}
                  aria-describedby={submitErr ? 'pr-submit-err' : undefined}
                  class={submitErr && !guestName.trim()
                    ? 'input input-error min-h-11 w-full rounded-xl'
                    : 'input min-h-11 w-full rounded-xl'}
                  placeholder="Mis. Dina (temannya Raka)"
                  maxlength="60"
                  bind:value={guestName}
                  oninput={() => {
                    successMsg = null;
                    submitErr = null;
                  }}
                  required
                />
                <span class="text-xs text-base-content/70">
                  Namamu akan otomatis masuk ke daftar kehadiran sesi ini agar Host mudah mencatat patungan.
                </span>
              </label>
            {/if}
          </div>

          <!-- Pilihan Status Kehadiran (WAI-ARIA RadioGroup, >= 44px) -->
          <div class="flex flex-col gap-1.5">
            <span id="pr-choice-label" class="text-xs font-semibold text-base-content/85">Status Kehadiranmu</span>
            <div
              role="radiogroup"
              aria-labelledby="pr-choice-label"
              class="grid grid-cols-3 gap-2"
            >
              <button
                id="pr-choice-yes"
                type="button"
                role="radio"
                aria-checked={rsvpChoice === 'yes'}
                tabindex={rsvpChoice === 'yes' ? 0 : -1}
                class={rsvpChoice === 'yes'
                  ? 'btn btn-success min-h-11 rounded-xl text-xs font-semibold gap-1.5'
                  : 'btn btn-outline min-h-11 rounded-xl text-xs font-semibold gap-1.5'}
                onclick={() => {
                  rsvpChoice = 'yes';
                  successMsg = null;
                  submitErr = null;
                }}
                onkeydown={(e) => handleChoiceKeydown(e, 0)}
              >
                <Icon name="check" size={14} />
                <span>Ikut</span>
              </button>
              <button
                id="pr-choice-maybe"
                type="button"
                role="radio"
                aria-checked={rsvpChoice === 'maybe'}
                tabindex={rsvpChoice === 'maybe' ? 0 : -1}
                class={rsvpChoice === 'maybe'
                  ? 'btn btn-warning min-h-11 rounded-xl text-xs font-semibold gap-1.5'
                  : 'btn btn-outline min-h-11 rounded-xl text-xs font-semibold gap-1.5'}
                onclick={() => {
                  rsvpChoice = 'maybe';
                  successMsg = null;
                  submitErr = null;
                }}
                onkeydown={(e) => handleChoiceKeydown(e, 1)}
              >
                <Icon name="clock" size={14} />
                <span>Ragu</span>
              </button>
              <button
                id="pr-choice-no"
                type="button"
                role="radio"
                aria-checked={rsvpChoice === 'no'}
                tabindex={rsvpChoice === 'no' ? 0 : -1}
                class={rsvpChoice === 'no'
                  ? 'btn btn-error min-h-11 rounded-xl text-xs font-semibold gap-1.5'
                  : 'btn btn-outline min-h-11 rounded-xl text-xs font-semibold gap-1.5'}
                onclick={() => {
                  rsvpChoice = 'no';
                  successMsg = null;
                  submitErr = null;
                }}
                onkeydown={(e) => handleChoiceKeydown(e, 2)}
              >
                <Icon name="x" size={14} />
                <span>Tidak</span>
              </button>
            </div>
          </div>

          {#if successMsg}
            <div role="status" aria-live="polite" class="pt-piko-banner rounded-xl flex items-center gap-3 p-3.5 text-sm">
              <img
                src="/brand/sukses.webp"
                alt="Kehadiran tercatat"
                width="52"
                height="52"
                class="h-13 w-13 shrink-0 object-contain"
                decoding="async"
              />
              <div class="min-w-0">
                <p class="font-display text-xs font-bold text-[var(--pt-piko-ink)] flex items-center gap-1.5">
                  <Icon name="check-circle" size={14} class="shrink-0" />
                  <span>Konfirmasi Tersimpan</span>
                </p>
                <p class="mt-0.5 text-xs leading-relaxed text-[var(--pt-piko-ink)]/85">{successMsg}</p>
              </div>
            </div>
          {/if}
          {#if submitErr}
            <div id="pr-submit-err" role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} class="shrink-0" />
              <span>{submitErr}</span>
            </div>
          {/if}

          <button
            type="submit"
            class="btn btn-primary min-h-11 w-full rounded-xl font-semibold"
            disabled={submitting}
          >
            {submitting ? 'Menyimpan…' : 'Simpan Kehadiran'}
          </button>
        </form>
      </div>
    {/if}

    <!-- Kartu 3: Daftar Kehadiran Terurut (Apple Inset Group, Tanpa .card.card-border) -->
    <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
      <div class="px-5 py-4 flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 class="font-display text-base font-bold text-base-content">Daftar Kehadiran</h2>
          {#if !data.read_only && data.members.length > 0}
            <p class="mt-0.5 text-xs text-base-content/70">
              Ketuk namamu di bawah untuk langsung memilihnya di formulir.
            </p>
          {/if}
        </div>
        <span class="badge badge-neutral badge-soft badge-sm num">
          {yesCount}/{data.members.length} Ikut
        </span>
      </div>

      {#if sortedMembers.length === 0}
        <p class="p-5 text-sm text-base-content/70">
          Belum ada peserta tercatat. Jadilah yang pertama mengonfirmasi kehadiran di atas!
        </p>
      {:else}
        {@const pagedRoster = paginateItems(sortedMembers, rosterPage, rosterPageSize)}
        <ul class="pt-scroll-list divide-y divide-base-300/70">
          {#each pagedRoster.items as m (m.member_id)}
            <li>
              {#if data.read_only}
                <div class="flex flex-nowrap items-center justify-between gap-3 px-5 py-3 text-sm">
                  <div class="flex min-w-0 flex-1 items-center gap-1.5">
                    <span class="truncate font-medium text-base-content">{m.display_name}</span>
                    {#if m.role === 'host'}
                      <span class="badge badge-primary badge-soft badge-sm shrink-0">Host</span>
                    {/if}
                    {#if m.member_id === savedSelfMemberId}
                      <span class="badge badge-neutral badge-soft badge-sm shrink-0">Kamu</span>
                    {/if}
                  </div>
                  {#if m.rsvp === 'yes'}
                    <span class="badge badge-success badge-soft badge-sm shrink-0 gap-1">
                      <Icon name="check" size={11} />
                      Ikut
                    </span>
                  {:else if m.rsvp === 'maybe'}
                    <span class="badge badge-warning badge-soft badge-sm shrink-0 gap-1">
                      <Icon name="clock" size={11} />
                      Ragu
                    </span>
                  {:else if m.rsvp === 'no'}
                    <span class="badge badge-error badge-soft badge-sm shrink-0 gap-1">
                      <Icon name="x" size={11} />
                      Tidak
                    </span>
                  {:else}
                    <span class="badge badge-ghost badge-sm shrink-0 gap-1">
                      <Icon name="circle-dot" size={11} />
                      Belum jawab
                    </span>
                  {/if}
                </div>
              {:else}
                <button
                  type="button"
                  aria-label={`Pilih ${m.display_name} untuk konfirmasi kehadiran`}
                  class={selectedMemberId === m.member_id && mode === 'existing'
                    ? 'pt-row-interactive flex min-h-12 w-full flex-nowrap items-center justify-between gap-3 bg-primary/6 px-5 py-3 text-left text-sm'
                    : 'pt-row-interactive flex min-h-12 w-full flex-nowrap items-center justify-between gap-3 px-5 py-3 text-left text-sm'}
                  onclick={() => selectMemberFromRoster(m)}
                >
                  <div class="flex min-w-0 flex-1 items-center gap-1.5">
                    <span class="truncate font-medium text-base-content">{m.display_name}</span>
                    {#if m.role === 'host'}
                      <span class="badge badge-primary badge-soft badge-sm shrink-0">Host</span>
                    {/if}
                    {#if m.member_id === savedSelfMemberId}
                      <span class="badge badge-neutral badge-soft badge-sm shrink-0">Kamu</span>
                    {/if}
                  </div>
                  {#if m.rsvp === 'yes'}
                    <span class="badge badge-success badge-soft badge-sm shrink-0 gap-1">
                      <Icon name="check" size={11} />
                      Ikut
                    </span>
                  {:else if m.rsvp === 'maybe'}
                    <span class="badge badge-warning badge-soft badge-sm shrink-0 gap-1">
                      <Icon name="clock" size={11} />
                      Ragu
                    </span>
                  {:else if m.rsvp === 'no'}
                    <span class="badge badge-error badge-soft badge-sm shrink-0 gap-1">
                      <Icon name="x" size={11} />
                      Tidak
                    </span>
                  {:else}
                    <span class="badge badge-ghost badge-sm shrink-0 gap-1">
                      <Icon name="circle-dot" size={11} />
                      Belum jawab
                    </span>
                  {/if}
                </button>
              {/if}
            </li>
          {/each}
        </ul>
        <PaginationBar
          totalItems={sortedMembers.length}
          bind:page={rosterPage}
          bind:pageSize={rosterPageSize}
          pageSizeOptions={[12, 24, 50]}
          itemLabel="peserta"
        />
      {/if}
    </div>
  {/if}

  <Toast message={toastText} />
</section>
