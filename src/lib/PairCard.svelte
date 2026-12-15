<script>
  import * as api from './api.js';
  import Icon from './Icon.svelte';
  import { bytes, duration, when, versionLabel, percent, initial } from './format.js';

  let { view, accounts = [], onEdit, onVersions, onLog } = $props();

  const pair = $derived(view.pair);
  const busy = $derived(view.status === 'syncing' || view.status === 'restoring');
  const failed = $derived(view.status === 'failed');
  const p = $derived(view.progress);
  const pct = $derived(percent(p));
  const last = $derived(view.lastSync);
  const restore = $derived(view.lastRestore);

  // gdrive:Pego-backup -> account gdrive + folder Pego-backup
  const remote = $derived(pair.dest.includes(':') ? pair.dest.slice(0, pair.dest.indexOf(':')) : '');
  const folder = $derived(remote ? pair.dest.slice(remote.length + 1) : pair.dest);
  const accountIndex = $derived(accounts.findIndex((a) => a.remote === remote));
  const account = $derived(accountIndex >= 0 ? accounts[accountIndex] : null);

  const tone = $derived(busy ? 'sync' : failed ? 'fail' : last ? 'ok' : '');
  const tileIcon = $derived(busy ? 'folder-sync' : failed ? 'folder-x' : last ? 'folder-check' : 'folder');
  const badge = $derived(
    view.status === 'syncing'
      ? ['sync', 'refresh-cw', 'Syncing']
      : view.status === 'restoring'
        ? ['sync', 'archive-restore', 'Restoring']
        : failed
          ? ['fail', 'triangle-alert', 'Failed']
          : last
            ? ['ok', 'circle-check', 'Up to date']
            : ['off', 'pause', 'Not run yet'],
  );

  const lastText = $derived.by(() => {
    if (!last) return 'Never';
    const t = when(last.started);
    if (last.result === 'failed') return `${t} · failed`;
    if (!last.files && !last.deletes) return `${t} · ${last.checks} files checked, nothing changed`;
    return `${t} · ${last.files} ${last.files === 1 ? 'file' : 'files'}, ${bytes(last.bytes)}`;
  });

  // Show the last restore result for an hour after it finished.
  const recentRestore = $derived(restore && Date.now() - new Date(restore.finished).getTime() < 3600_000 ? restore : null);

  let error = $state('');
  async function run(fn) {
    error = '';
    try {
      await fn();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="card">
  <div class="card-top">
    <span class="tile {tone}"><Icon name={tileIcon} size={20} /></span>
    <div class="card-info">
      <div class="name-row">
        <h2>{pair.name}</h2>
        <span class="badge {badge[0]}"><Icon name={badge[1]} size={14} spin={view.status === 'syncing'} />{badge[2]}</span>
        {#if !pair.enabled}<span class="badge off"><Icon name="pause" size={14} />Schedule off</span>{/if}
      </div>
      <div class="route">
        <Icon name="folder" size={13} />
        <span class="mono">{pair.source}</span>
        <span class="arrow"><Icon name="arrow-right" size={13} /></span>
        {#if remote}
          <span class="chip" title={`rclone remote ${remote}`}>
            <span class="avatar" class:alt={accountIndex % 2 === 1} style="width: 15px; height: 15px; font-size: 9px">
              {initial(account?.name ?? remote)}
            </span>
            {account?.name ?? remote}
          </span>
        {:else}
          <Icon name="hard-drive" size={13} />
        {/if}
        <span class="mono">{folder}</span>
        <span>· every {pair.intervalMin} min</span>
      </div>
    </div>
    <div class="card-actions">
      {#if busy}
        <button class="btn btn-secondary" onclick={() => run(() => api.stopRun(pair.id))}><Icon name="square" size={15} />Stop</button>
      {:else if failed}
        <button class="btn btn-secondary" onclick={() => run(() => api.syncNow(pair.id))}><Icon name="refresh-cw" size={15} />Retry</button>
      {:else}
        <button class="btn btn-secondary" onclick={() => run(() => api.syncNow(pair.id))}><Icon name="refresh-cw" size={15} />Sync now</button>
      {/if}
      <button class="btn btn-icon" title="Edit pair" onclick={onEdit}><Icon name="pencil" size={15} /></button>
    </div>
  </div>

  {#if error}
    <div class="alert fail"><Icon name="triangle-alert" /><div class="body">{error}</div></div>
  {/if}

  {#if busy}
    <div class="progress">
      {#if p && (p.totalBytes > 0 || p.totalChecks > 0)}
        <div class="progress-numbers">
          {#if p.totalBytes > 0}
            <span><span class="big">{bytes(p.bytes)}</span><span class="of">of {bytes(p.totalBytes)} · {pct.toFixed(0)}%</span></span>
          {:else}
            <span><span class="big">{p.checks}</span><span class="of">of {p.totalChecks} files checked · {pct.toFixed(0)}%</span></span>
          {/if}
          <span class="rate">
            {#if p.speed > 0}{bytes(p.speed)}/s ·{/if}
            {#if p.eta != null}{duration(p.eta)} left ·{/if}
            {p.transfers} of {p.totalTransfers} files
            {#if p.errors}· <span style="color: var(--danger)">{p.errors} errors</span>{/if}
          </span>
        </div>
        <div class="bar"><span style="width: {pct}%"></span></div>
        {#if p.transferring?.length}
          <div class="files">
            <ul>
              {#each p.transferring.slice(0, 4) as t (t.name)}
                <li>
                  <span class="fname" title={t.name}>{t.name}</span>
                  <span class="fpct">{t.percentage}% of {bytes(t.size)}</span>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      {:else}
        <div class="progress-numbers"><span class="rate">{view.status === 'restoring' ? 'Starting the restore…' : 'Comparing files with Drive…'}</span></div>
        <div class="bar indeterminate"><span></span></div>
      {/if}
    </div>
  {/if}

  {#if failed && last?.message}
    <div class="alert fail">
      <Icon name="triangle-alert" />
      <div class="body">
        <strong>{last.message.startsWith('Refused:') ? 'Sync refused' : 'The last run failed'}</strong>
        <span>{last.message.replace(/^Refused:\s*/, '')}</span>
      </div>
    </div>
  {/if}

  {#if recentRestore && !busy}
    <div class="alert {recentRestore.result === 'ok' ? 'ok' : 'fail'}">
      <Icon name={recentRestore.result === 'ok' ? 'circle-check' : 'triangle-alert'} />
      <div class="body">
        {#if recentRestore.result === 'ok'}
          <span>Restored {recentRestore.version === 'current' ? 'the latest backup' : `the ${versionLabel(recentRestore.version)} version`} to <span class="mono">{recentRestore.target}</span></span>
        {:else}
          <strong>Restore failed</strong><span>{recentRestore.message}</span>
        {/if}
      </div>
      {#if recentRestore.result === 'ok' && recentRestore.target}
        <button class="btn-link small" onclick={() => run(() => api.openPath(recentRestore.target))}>Open folder</button>
      {/if}
    </div>
  {/if}

  <div class="card-foot">
    <div class="meta first">
      <span class="label">Last run</span>
      <span class="value">{lastText}</span>
    </div>
    <div class="meta">
      <span class="label">Next run</span>
      <span class="value">{busy ? 'After this run' : !pair.enabled ? 'Schedule off' : view.nextRun ? when(view.nextRun) : '–'}</span>
    </div>
    <div class="foot-actions">
      <button class="btn btn-ghost" onclick={onVersions}><Icon name="history" size={15} />Versions</button>
      <button class="btn btn-ghost" onclick={onLog}><Icon name="scroll-text" size={15} />Log</button>
    </div>
  </div>
</section>
