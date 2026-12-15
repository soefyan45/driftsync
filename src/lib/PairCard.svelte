<script>
  import * as api from './api.js';
  import Confirm from './Confirm.svelte';
  import { bytes, duration, when, elapsed, versionLabel, percent } from './format.js';

  let { view, onEdit } = $props();

  const LABEL = { idle: 'Idle', syncing: 'Syncing…', restoring: 'Restoring…', failed: 'Failed' };

  let pair = $derived(view.pair);
  let busy = $derived(view.status === 'syncing' || view.status === 'restoring');
  let p = $derived(view.progress);
  let pct = $derived(percent(p));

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
      {#if !pair.enabled}<span class="badge off">Schedule off</span>{/if}
    </div>
    <div class="buttons">
      {#if busy}
        <button onclick={() => run(() => api.stopRun(pair.id))}>Stop</button>
      {:else}
        <button class="primary" onclick={() => run(() => api.syncNow(pair.id))}>Sync now</button>
      {/if}
      <button onclick={onEdit}>Edit</button>
    </div>
  </div>

  <p class="route">
    <code>{pair.source}</code> → <code>{pair.dest}</code>
    <span class="muted">· every {pair.intervalMin} min</span>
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
          <span>files {p.transfers}/{p.totalTransfers}</span>
          <span>checked {p.checks}/{p.totalChecks}</span>
          {#if p.deletes}<span>moved to versions {p.deletes}</span>{/if}
          <span class:error={p.errors > 0}>errors {p.errors}</span>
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
        <p class="muted">Preparing…</p>
      {/if}
    </div>
  {/if}

  <dl class="meta">
    <dt>Last run</dt>
    <dd>
      {#if last}
        {when(last.started)} ·
        <span class="result {last.result}">{last.result === 'ok' ? 'succeeded' : 'failed'}</span>
        · {last.files} files, {bytes(last.bytes)} · {elapsed(last.started, last.finished)}
        {#if last.trigger === 'manual'}<span class="muted">(manual)</span>{/if}
        {#if last.message}<div class:error={last.result === 'failed'} class="msg">{last.message}</div>{/if}
      {:else}
        <span class="muted">never</span>
      {/if}
    </dd>
    <dt>Next run</dt>
    <dd>{busy ? 'after this run' : view.nextRun ? when(view.nextRun) : '–'}</dd>
    {#if restore}
      <dt>Restore</dt>
      <dd>
        {versionLabel(restore.version)} ·
        <span class="result {restore.result}">{restore.result === 'ok' ? 'succeeded' : 'failed'}</span>
        {#if restore.result === 'ok' && restore.target}
          · <button class="link" onclick={() => run(() => api.openPath(restore.target))}>open folder</button>
        {/if}
        {#if restore.message}<div class="msg error">{restore.message}</div>{/if}
      </dd>
    {/if}
  </dl>

  <details ontoggle={(e) => e.currentTarget.open && versions === null && loadVersions()}>
    <summary>Versions &amp; restore</summary>
    {#if restoreTarget}<p class="muted">Restoring to <code>{restoreTarget}</code></p>{/if}
    {#if loadingVersions}
      <p class="muted">Loading versions from Drive…</p>
    {:else if versions}
      <ul class="versions">
        <li>
          <span><b>Latest</b> <span class="muted">(contents of current)</span></span>
          <button disabled={busy} onclick={() => (askRestore = 'current')}>Restore</button>
        </li>
        {#each versions as v (v)}
          <li>
            <span>{versionLabel(v)} <span class="muted">· {v}</span></span>
            <button disabled={busy} onclick={() => (askRestore = v)}>Restore</button>
          </li>
        {:else}
          <li class="muted">No old versions yet (they appear when files change or are deleted).</li>
        {/each}
      </ul>
      <button class="link" onclick={loadVersions}>reload</button>
      <p class="muted small">
        A version folder holds the files replaced or deleted by the sync at that time, not a full copy.
        Kept for {pair.keepDays} days.
      </p>
    {/if}
  </details>

  <details>
    <summary>Log {#if view.recent.length}<span class="muted">({view.recent.length})</span>{/if}</summary>
    {#if view.recent.length}
      <pre class="log">{view.recent.join('\n')}</pre>
    {:else}
      <p class="muted">No log for this run yet.</p>
    {/if}
    <button class="link" onclick={loadFileLog}>show log file</button>
    {#if fileLog}<pre class="log">{fileLog}</pre>{/if}
  </details>
</section>

{#if askRestore}
  <Confirm
    message={`Restore ${askRestore === 'current' ? 'the latest copy (current)' : `version ${versionLabel(askRestore)}`} of ${pair.name}?`}
    detail={`Files are copied to a new folder in ~/driftsync-restore/${pair.id}/. The source folder is not touched.`}
    confirmLabel="Restore"
    onConfirm={() => doRestore(askRestore)}
    onCancel={() => (askRestore = null)}
  />
{/if}
