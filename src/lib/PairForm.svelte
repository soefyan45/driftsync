<script>
  import { onMount, untrack } from 'svelte';
  import * as api from './api.js';
  import Confirm from './Confirm.svelte';

  let { pair, busy = false, onClose } = $props();

  const isNew = untrack(() => !pair.id);
  // Local editable copy taken once when the dialog opens (excludes edited as one per line).
  let f = $state(untrack(() => ({
    id: pair.id ?? '',
    name: pair.name ?? '',
    source: pair.source ?? '',
    dest: pair.dest ?? '',
    excludes: (pair.excludes ?? []).join('\n'),
    intervalMin: pair.intervalMin ?? 15,
    maxDelete: pair.maxDelete ?? 200,
    keepDays: pair.keepDays ?? 30,
    transfers: pair.transfers ?? 4,
    requireGlob: pair.requireGlob ?? '',
    extraLock: pair.extraLock ?? '',
    enabled: pair.enabled ?? true,
  })));
  let remotes = $state([]);
  let error = $state('');
  let saving = $state(false);
  let askDelete = $state(false);

  onMount(() => {
    api.listRemotes().then((r) => (remotes = r)).catch(() => {});
  });

  async function save(e) {
    e.preventDefault();
    error = '';
    saving = true;
    try {
      await api.savePair({
        ...f,
        intervalMin: Number(f.intervalMin),
        maxDelete: Number(f.maxDelete),
        keepDays: Number(f.keepDays),
        transfers: Number(f.transfers),
        excludes: f.excludes.split('\n'),
        requireGlob: f.requireGlob || null,
        extraLock: f.extraLock || null,
      });
      onClose();
    } catch (err) {
      error = String(err);
    } finally {
      saving = false;
    }
  }

  async function remove() {
    askDelete = false;
    try {
      await api.deletePair(pair.id);
      onClose();
    } catch (err) {
      error = String(err);
    }
  }
</script>

<div class="overlay" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <form class="dialog" onsubmit={save}>
    <h2>{isNew ? 'Pasangan baru' : `Ubah ${pair.name}`}</h2>

    <label>Nama <input bind:value={f.name} required /></label>
    <label>
      Folder sumber
      <input bind:value={f.source} placeholder="~/Pego" required />
    </label>
    <label>
      Tujuan rclone
      <input bind:value={f.dest} list="remotes" placeholder="gdrive:Nama-backup" required />
      <span class="hint">File masuk ke <code>tujuan/current</code>, versi lama ke <code>tujuan/versions/</code>.</span>
    </label>
    <datalist id="remotes">
      {#each remotes as r (r)}<option value={r}></option>{/each}
    </datalist>
    <label>
      Exclude (satu pola per baris)
      <textarea bind:value={f.excludes} rows="4" placeholder="/downloads/**"></textarea>
    </label>

    <div class="grid">
      <label>Interval (menit) <input type="number" min="1" bind:value={f.intervalMin} /></label>
      <label>Max delete <input type="number" min="1" bind:value={f.maxDelete} /></label>
      <label>Simpan versi (hari) <input type="number" min="0" bind:value={f.keepDays} /></label>
      <label>Transfer paralel <input type="number" min="1" max="16" bind:value={f.transfers} /></label>
    </div>

    <label>
      Wajib ada (glob, opsional)
      <input bind:value={f.requireGlob} placeholder="*/project.json" />
      <span class="hint">Sync ditolak kalau pola ini tidak ditemukan di sumber. Kosong = sumber cukup tidak kosong.</span>
    </label>
    <label>
      Lock tambahan (opsional)
      <input bind:value={f.extraLock} placeholder="~/.local/state/pego-backup/lock" />
    </label>
    <label class="toggle"><input type="checkbox" bind:checked={f.enabled} /> Jadwal aktif</label>

    {#if error}<p class="error">{error}</p>{/if}

    <div class="dialog-actions">
      {#if !isNew}
        <button type="button" class="danger" disabled={busy} onclick={() => (askDelete = true)}>Hapus</button>
      {/if}
      <span class="spacer"></span>
      <button type="button" onclick={onClose}>Batal</button>
      <button type="submit" class="primary" disabled={saving}>Simpan</button>
    </div>
  </form>
</div>

{#if askDelete}
  <Confirm
    message={`Hapus pasangan "${pair.name}"?`}
    detail="Hanya pengaturannya yang dihapus. Backup di Drive tetap ada."
    confirmLabel="Hapus"
    danger
    onConfirm={remove}
    onCancel={() => (askDelete = false)}
  />
{/if}
