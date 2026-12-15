<script>
  import * as api from './api.js';
  import Confirm from './Confirm.svelte';
  import { bytes, duration, when, elapsed, versionLabel } from './format.js';

  let { view, onEdit } = $props();

  const LABEL = { idle: 'Siap', syncing: 'Menyinkron…', restoring: 'Memulihkan…', failed: 'Gagal' };

  let pair = $derived(view.pair);
  let busy = $derived(view.status === 'syncing' || view.status === 'restoring');
  let p = $derived(view.progress);
  // Bytes when there is something to upload, otherwise the check pass (comparing files).
  let pct = $derived(
    !p ? 0
    : p.totalBytes > 0 ? Math.min(100, (p.bytes / p.totalBytes) * 100)
    : p.totalChecks > 0 ? Math.min(100, (p.checks / p.totalChecks) * 100)
    : 0
  );
  let last = $derived(view.lastSync);
  let restore = $derived(view.lastRestore);

  let error = $state('');
  let versions = $state(null); // null = not loaded
  let loadingVersions = $state(false);
  let restoreTarget = $state('');
  let fileLog = $state('');
  let askRestore = $state(null); // version waiting for confirmation

  async function run(fn) {
    error = '';
    try {
      return await fn();
    } catch (e) {
      error = String(e);
    }
  }

  async function loadVersions() {
    loadingVersions = true;
    const v = await run(() => api.listVersions(pair.id));
    versions = v ?? [];
    loadingVersions = false;
  }

  async function doRestore(version) {
    askRestore = null;
    const t = await run(() => api.restoreVersion(pair.id, version));
    if (t) restoreTarget = t;
  }

  async function loadFileLog() {
    fileLog = (await run(() => api.readLog(pair.id, 400))) ?? '';
  }
</script>

<section class="card" class:failed={view.status === 'failed'}>
  <div class="card-head">
    <div class="title">
      <h2>{pair.name}</h2>
      <span class="badge {view.status}">{LABEL[view.status]}</span>
      {#if !pair.enabled}<span class="badge off">Jadwal mati</span>{/if}
    </div>
    <div class="buttons">
      {#if busy}
        <button onclick={() => run(() => api.stopRun(pair.id))}>Hentikan</button>
      {:else}
        <button class="primary" onclick={() => run(() => api.syncNow(pair.id))}>Sync sekarang</button>
      {/if}
      <button onclick={onEdit}>Ubah</button>
    </div>
  </div>

  <p class="route">
    <code>{pair.source}</code> → <code>{pair.dest}</code>
    <span class="muted">· tiap {pair.intervalMin} menit</span>
  </p>

  {#if error}<p class="error">{error}</p>{/if}

  {#if busy}
    <div class="progress">
      <div class="bar"><div class="fill" style="width: {pct}%"></div></div>
      {#if p}
        <div class="stats">
          <span><b>{bytes(p.bytes)}</b> / {bytes(p.totalBytes)} ({pct.toFixed(0)}%)</span>
          <span>{bytes(p.speed)}/s</span>
          <span>ETA {p.eta == null ? '–' : duration(p.eta)}</span>
          <span>file {p.transfers}/{p.totalTransfers}</span>
          <span>cek {p.checks}/{p.totalChecks}</span>
          {#if p.deletes}<span>pindah ke versions {p.deletes}</span>{/if}
          <span class:error={p.errors > 0}>error {p.errors}</span>
          <span class="muted">{duration(p.elapsedTime)}</span>
        </div>
        {#if p.transferring?.length}
          <ul class="transferring">
            {#each p.transferring as t (t.name)}
              <li>
                <span class="name" title={t.name}>{t.name}</span>
                <span class="mini"><span style="width: {t.percentage}%"></span></span>
                <span class="muted">{t.percentage}% · {bytes(t.size)}</span>
              </li>
            {/each}
          </ul>
        {/if}
      {:else}
        <p class="muted">Menyiapkan…</p>
      {/if}
    </div>
  {/if}

  <dl class="meta">
    <dt>Terakhir</dt>
    <dd>
      {#if last}
        {when(last.started)} ·
        <span class="result {last.result}">{last.result === 'ok' ? 'berhasil' : 'gagal'}</span>
        · {last.files} file, {bytes(last.bytes)} · {elapsed(last.started, last.finished)}
        {#if last.trigger === 'manual'}<span class="muted">(manual)</span>{/if}
        {#if last.message}<div class:error={last.result === 'failed'} class="msg">{last.message}</div>{/if}
      {:else}
        <span class="muted">belum pernah</span>
      {/if}
    </dd>
    <dt>Berikutnya</dt>
    <dd>{busy ? 'setelah run ini' : view.nextRun ? when(view.nextRun) : '–'}</dd>
    {#if restore}
      <dt>Restore</dt>
      <dd>
        {versionLabel(restore.version)} ·
        <span class="result {restore.result}">{restore.result === 'ok' ? 'berhasil' : 'gagal'}</span>
        {#if restore.result === 'ok' && restore.target}
          · <button class="link" onclick={() => run(() => api.openPath(restore.target))}>buka folder</button>
        {/if}
        {#if restore.message}<div class="msg error">{restore.message}</div>{/if}
      </dd>
    {/if}
  </dl>

  <details ontoggle={(e) => e.currentTarget.open && versions === null && loadVersions()}>
    <summary>Versi &amp; restore</summary>
    {#if restoreTarget}<p class="muted">Restore ke <code>{restoreTarget}</code></p>{/if}
    {#if loadingVersions}
      <p class="muted">Memuat daftar versi dari Drive…</p>
    {:else if versions}
      <ul class="versions">
        <li>
          <span><b>Terbaru</b> <span class="muted">(isi current)</span></span>
          <button disabled={busy} onclick={() => (askRestore = 'current')}>Restore</button>
        </li>
        {#each versions as v (v)}
          <li>
            <span>{versionLabel(v)} <span class="muted">· {v}</span></span>
            <button disabled={busy} onclick={() => (askRestore = v)}>Restore</button>
          </li>
        {:else}
          <li class="muted">Belum ada versi lama (muncul saat file berubah atau terhapus).</li>
        {/each}
      </ul>
      <button class="link" onclick={loadVersions}>muat ulang</button>
      <p class="muted small">
        Folder versi berisi file yang diganti atau dihapus pada sync jam itu, bukan salinan penuh.
        Disimpan {pair.keepDays} hari.
      </p>
    {/if}
  </details>

  <details>
    <summary>Log {#if view.recent.length}<span class="muted">({view.recent.length})</span>{/if}</summary>
    {#if view.recent.length}
      <pre class="log">{view.recent.join('\n')}</pre>
    {:else}
      <p class="muted">Belum ada log untuk run ini.</p>
    {/if}
    <button class="link" onclick={loadFileLog}>tampilkan file log</button>
    {#if fileLog}<pre class="log">{fileLog}</pre>{/if}
  </details>
</section>

{#if askRestore}
  <Confirm
    message={`Pulihkan ${askRestore === 'current' ? 'salinan terbaru (current)' : `versi ${versionLabel(askRestore)}`} dari ${pair.name}?`}
    detail={`File disalin ke folder baru di ~/driftsync-restore/${pair.id}/. Folder sumber tidak disentuh.`}
    confirmLabel="Restore"
    onConfirm={() => doRestore(askRestore)}
    onCancel={() => (askRestore = null)}
  />
{/if}
