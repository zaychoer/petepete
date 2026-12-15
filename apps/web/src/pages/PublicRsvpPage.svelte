<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateId,
    type PublicRsvpPayload,
  } from '../lib/api';
  import Icon from '../components/Icon.svelte';

  interface Props {
    rsvpToken: string;
  }
  let { rsvpToken }: Props = $props();

  let loading = $state(true);
  let error = $state<string | null>(null);
  let data = $state<PublicRsvpPayload | null>(null);

  let mode = $state<'existing' | 'guest'>('existing');
  let selectedMemberId = $state('');
  let guestName = $state('');
  let rsvpChoice = $state<'yes' | 'maybe' | 'no'>('yes');
  let submitting = $state(false);
  let successMsg = $state<string | null>(null);
  let submitErr = $state<string | null>(null);

  async function loadRsvp() {
    try {
      data = await apiRequest<PublicRsvpPayload>(`/api/public/rsvp/${rsvpToken}`);
      error = null;
    } catch (err) {
      error = err instanceof ApiClientError ? err.message : 'Tautan RSVP tidak ditemukan.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadRsvp();
    const onFocus = () => void loadRsvp();
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  });

  async function handleSubmit(e: Event) {
    e.preventDefault();
    submitting = true;
    successMsg = null;
    submitErr = null;
    try {
      await apiRequest(`/api/public/rsvp/${rsvpToken}`, {
        method: 'POST',
        body: JSON.stringify(
          mode === 'existing'
            ? { member_id: selectedMemberId, rsvp: rsvpChoice }
            : { guest_name: guestName.trim(), rsvp: rsvpChoice },
        ),
      });
      guestName = '';
      successMsg = 'Jawaban RSVP Anda sudah tercatat!';
      await loadRsvp();
    } catch (err) {
      submitErr = err instanceof ApiClientError ? err.message : 'Gagal mengirim RSVP.';
    } finally {
      submitting = false;
    }
  }
</script>

<section class="mx-auto flex max-w-md flex-col gap-4 py-4">
  {#if loading}
    <div class="flex flex-col gap-4" aria-label="Memuat formulir RSVP">
      <div class="skeleton h-24 w-full rounded-box"></div>
      <div class="skeleton h-52 w-full rounded-box"></div>
    </div>
  {:else if error || !data}
    <div role="alert" class="alert alert-error alert-soft">
      <Icon name="alert" size={16} />
      <span>{error ?? 'Tautan RSVP tidak valid.'}</span>
    </div>
  {:else}
    <div class="pt-surface p-5 flex flex-col gap-1.5">
      <span class="text-xs font-semibold text-primary">{data.group_name}</span>
      <h1 class="text-2xl font-bold">{data.session_title}</h1>
      <p class="flex items-center gap-1.5 text-xs text-base-content/70">
        <Icon name="calendar" size={13} />
        <span>{formatDateId(data.starts_at)}{data.ends_at ? ` – ${formatDateId(data.ends_at)}` : ''}</span>
      </p>
    </div>

    {#if data.read_only}
      <div role="alert" class="alert alert-info alert-soft text-sm">
        <Icon name="info" size={16} />
        <span>Sesi sudah ditagih — formulir RSVP sudah ditutup.</span>
      </div>
    {:else}
      <div class="card card-border bg-base-100">
        <form class="card-body gap-3" onsubmit={handleSubmit}>
          <h2 class="card-title text-base">Konfirmasi Kehadiran (Tanpa Login)</h2>

          <div role="tablist" class="tabs tabs-box tabs-sm">
            <button
              type="button"
              role="tab"
              aria-selected={mode === 'existing'}
              class={mode === 'existing' ? 'tab tab-active' : 'tab'}
              onclick={() => (mode = 'existing')}
            >
              Pilih Nama Anggota
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === 'guest'}
              class={mode === 'guest' ? 'tab tab-active' : 'tab'}
              onclick={() => (mode = 'guest')}
            >
              Saya Tamu Baru
            </button>
          </div>

          {#if mode === 'existing'}
            <select aria-label="Pilih nama anggota" class="select w-full" bind:value={selectedMemberId} required>
              <option value="" disabled>— Pilih nama Anda —</option>
              {#each data.members as m}
                <option value={m.member_id}>{m.display_name}</option>
              {/each}
            </select>
          {:else}
            <input
              type="text"
              name="guest_name"
              autocomplete="name"
              aria-label="Nama panggilan tamu baru"
              class="input w-full"
              placeholder="Ketik nama panggilan Anda"
              maxlength="60"
              bind:value={guestName}
              required
            />
          {/if}

          <div class="grid grid-cols-3 gap-2">
            <button
              type="button"
              class={rsvpChoice === 'yes' ? 'btn btn-sm btn-success gap-1' : 'btn btn-sm btn-outline gap-1'}
              onclick={() => (rsvpChoice = 'yes')}
            >
              <Icon name="check" size={13} />
              <span>Ikut</span>
            </button>
            <button
              type="button"
              class={rsvpChoice === 'maybe' ? 'btn btn-sm btn-warning gap-1' : 'btn btn-sm btn-outline gap-1'}
              onclick={() => (rsvpChoice = 'maybe')}
            >
              <Icon name="clock" size={13} />
              <span>Ragu</span>
            </button>
            <button
              type="button"
              class={rsvpChoice === 'no' ? 'btn btn-sm btn-error gap-1' : 'btn btn-sm btn-outline gap-1'}
              onclick={() => (rsvpChoice = 'no')}
            >
              <Icon name="x" size={13} />
              <span>Tidak</span>
            </button>
          </div>

          {#if successMsg}
            <div role="alert" class="alert alert-success alert-soft text-sm">
              <Icon name="check-circle" size={16} />
              <span>{successMsg}</span>
            </div>
          {/if}
          {#if submitErr}
            <div role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} />
              <span>{submitErr}</span>
            </div>
          {/if}

          <button type="submit" class="btn btn-primary btn-block" disabled={submitting}>
            {submitting ? 'Mengirim…' : 'Kirim Jawaban RSVP'}
          </button>
        </form>
      </div>
    {/if}

    <div class="card card-border bg-base-100">
      <div class="card-body gap-2">
        <h3 class="text-sm font-semibold">
          Daftar Kehadiran ({data.members.filter((m) => m.rsvp === 'yes').length} Ikut)
        </h3>
        <ul class="divide-y divide-base-200 text-sm">
          {#each data.members as m (m.member_id)}
            <li class="flex items-center justify-between py-1.5">
              <span>{m.display_name}</span>
              {#if m.rsvp === 'yes'}
                <span class="badge badge-success badge-soft badge-xs gap-1">
                  <Icon name="check" size={10} />
                  Ikut
                </span>
              {:else if m.rsvp === 'maybe'}
                <span class="badge badge-warning badge-soft badge-xs gap-1">
                  <Icon name="clock" size={10} />
                  Ragu
                </span>
              {:else if m.rsvp === 'no'}
                <span class="badge badge-error badge-soft badge-xs gap-1">
                  <Icon name="x" size={10} />
                  Tidak
                </span>
              {:else}
                <span class="badge badge-ghost badge-xs">Belum jawab</span>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
    </div>
  {/if}
</section>
