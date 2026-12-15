<script lang="ts">
  import { apiRequest, ApiClientError, type MeProfile } from '../lib/api';
  import Icon from '../components/Icon.svelte';

  interface Props {
    me: MeProfile;
    onUpdated: () => Promise<void>;
    onDeleted: () => void;
    onNavigate: (path: string) => void;
  }
  let { me, onUpdated, onDeleted, onNavigate }: Props = $props();

  let displayName = $state('');
  let savingName = $state(false);
  let nameNotice = $state<string | null>(null);
  let nameError = $state<string | null>(null);

  let archiveActiveGroups = $state(false);
  let confirmWord = $state('');
  let deleting = $state(false);
  let deleteError = $state<string | null>(null);

  $effect(() => {
    displayName = me.display_name;
  });

  async function saveProfile(e: Event) {
    e.preventDefault();
    savingName = true;
    nameNotice = null;
    nameError = null;
    try {
      await apiRequest('/api/me', {
        method: 'PATCH',
        body: JSON.stringify({ display_name: displayName }),
      });
      await onUpdated();
      nameNotice = 'Nama tampilan berhasil diperbarui.';
    } catch (err) {
      nameError = err instanceof ApiClientError ? err.message : 'Gagal menyimpan nama tampilan.';
    } finally {
      savingName = false;
    }
  }

  async function handleDeleteAccount(e: Event) {
    e.preventDefault();
    if (confirmWord.trim().toUpperCase() !== 'HAPUS') {
      deleteError = 'Ketik kata HAPUS untuk mengonfirmasi penghapusan akun permanen.';
      return;
    }
    deleting = true;
    deleteError = null;
    try {
      await apiRequest('/api/me', {
        method: 'DELETE',
        body: JSON.stringify({ archive_active_groups: archiveActiveGroups }),
      });
      onDeleted();
    } catch (err) {
      deleteError = err instanceof ApiClientError ? err.message : 'Gagal menghapus akun.';
    } finally {
      deleting = false;
    }
  }
</script>

<section class="mx-auto flex max-w-lg flex-col gap-5 py-4">
  <div class="flex items-center justify-between">
    <h1 class="text-2xl font-bold">Pengaturan Akun &amp; Privasi</h1>
    <button type="button" class="btn btn-sm btn-ghost gap-1.5" onclick={() => onNavigate('/')}>
      <Icon name="arrow-left" size={14} />
      <span>Kembali</span>
    </button>
  </div>

  <div class="card card-border bg-base-100">
    <form class="card-body gap-3" onsubmit={saveProfile}>
      <h2 class="card-title text-base">Profil Host</h2>
      <p class="text-xs text-base-content/70">Email akun: <strong>{me.email ?? '—'}</strong></p>

      <label class="flex flex-col gap-1 text-sm">
        <span>Nama tampilan</span>
        <input
          type="text"
          name="display_name"
          autocomplete="name"
          class="input w-full"
          bind:value={displayName}
          maxlength="60"
          required
        />
      </label>

      {#if nameNotice}
        <div role="alert" class="alert alert-success alert-soft text-sm">
          <Icon name="check-circle" size={16} />
          <span>{nameNotice}</span>
        </div>
      {/if}
      {#if nameError}
        <div role="alert" class="alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} />
          <span>{nameError}</span>
        </div>
      {/if}

      <div class="card-actions justify-end">
        <button type="submit" class="btn btn-primary btn-sm" disabled={savingName}>
          {savingName ? 'Menyimpan…' : 'Simpan nama'}
        </button>
      </div>
    </form>
  </div>

  <div class="card card-border border-error/40 bg-base-100">
    <form class="card-body gap-3" onsubmit={handleDeleteAccount}>
      <h2 class="card-title text-base text-error">Hapus Akun (Hak UU PDP)</h2>
      <p class="text-sm text-base-content/80">
        Menghapus akun akan menghapus permanen email, identitas Google, dan nomor WA Anda, lalu mengganti nama Anda pada riwayat buku kas menjadi <strong>"Mantan anggota"</strong> agar saldo grup tetap seimbang. Tindakan ini tidak bisa dibatalkan.
      </p>

      {#if me.billed_session_count > 0}
        <div role="alert" class="alert alert-warning alert-soft text-sm">
          <Icon name="alert" size={16} />
          <span>
            Anda masih memiliki <strong>{me.billed_session_count} sesi berstatus Ditagih</strong>. Selesaikan atau batalkan tagihannya dulu sebelum menghapus akun.
          </span>
        </div>
      {/if}

      {#if me.active_group_count > 0}
        <label class="flex items-start gap-2 text-sm">
          <input
            type="checkbox"
            class="checkbox checkbox-sm mt-0.5"
            bind:checked={archiveActiveGroups}
          />
          <span>
            Arsipkan semua <strong>{me.active_group_count} grup aktif</strong> saya (menghentikan jadwal rutin &amp; menonaktifkan tautan berbagi) lalu hapus akun.
          </span>
        </label>
      {/if}

      <label class="flex flex-col gap-1 text-sm">
        <span>Ketik <strong>HAPUS</strong> untuk konfirmasi</span>
        <input
          type="text"
          name="confirm_delete"
          autocomplete="off"
          spellcheck="false"
          class="input w-full"
          placeholder="HAPUS"
          bind:value={confirmWord}
        />
      </label>

      {#if deleteError}
        <div role="alert" class="alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} />
          <span>{deleteError}</span>
        </div>
      {/if}

      <div class="card-actions justify-end">
        <button
          type="submit"
          class="btn btn-error btn-sm"
          disabled={deleting || me.billed_session_count > 0}
        >
          {deleting ? 'Memproses…' : 'Hapus akun permanen'}
        </button>
      </div>
    </form>
  </div>
</section>
