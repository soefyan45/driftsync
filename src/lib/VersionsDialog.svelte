<script>
  import { onMount } from 'svelte';
  import * as api from './api.js';
  import Icon from './Icon.svelte';
  import Confirm from './Confirm.svelte';
  import { when, versionDay, versionTime, versionLabel } from './format.js';

  let { view, onClose } = $props();

  const pair = $derived(view.pair);
  const busy = $derived(view.status === 'syncing' || view.status === 'restoring');

  let versions = $state(null);
  let error = $state('');
  let ask = $state(null); // version waiting for confirmation

  // [[day label, [stamps]]] newest first
  const groups = $derived.by(() => {
    const out = [];
    for (const v of versions ?? []) {
      const day = versionDay(v);
      if (!out.length || out[out.length - 1][0] !== day) out.push([day, []]);
      out[out.length - 1][1].push(v);
    }
    return out;
  });

  async function load() {
    error = '';
    versions = null;
    try {
      versions = await api.listVersions(pair.id);
    } catch (e) {
      error = String(e);
      versions = [];
    }
  }

  async function restore(version) {
    ask = null;
    try {
      await api.restoreVersion(pair.id, version);
      onClose();
    } catch (e) {
      error = String(e);
    }
  }

  onMount(load);
</script>

<div class="overlay" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dialog wide" role="dialog" aria-modal="true">
    <div class="dialog-head">
      <div class="grow">
        <h2>Versions of {pair.name}</h2>
        <p>Each version holds the files that were replaced or deleted at that time. Kept {pair.keepDays} days.</p>
      </div>
      <button class="btn btn-icon" title="Reload" onclick={load}><Icon name="refresh-cw" size={15} /></button>
      <button class="btn btn-icon" title="Close" onclick={onClose}><Icon name="x" size={15} /></button>
    </div>

    <div class="versions">
      {#if error}<div class="alert fail"><Icon name="triangle-alert" /><div class="body">{error}</div></div>{/if}
      <div class="v-latest">
        <Icon name="cloud" size={18} />
        <div class="grow">
          <div style="font-weight: 600">Latest backup</div>
          <div class="muted small">
            Everything in current{view.lastSync ? `, as of ${when(view.lastSync.finished)}` : ''}
          </div>
        </div>
        <button class="btn btn-secondary" disabled={busy} onclick={() => (ask = 'current')}>
          <Icon name="archive-restore" size={15} />Restore
        </button>
      </div>

      {#if versions === null}
        <p class="v-group">Loading versions from Drive…</p>
      {:else if !versions.length}
        <p class="v-group">No older versions yet. They appear when files change or are deleted.</p>
      {:else}
        {#each groups as [day, list] (day)}
          <div class="v-group">{day}</div>
          {#each list as v (v)}
            <div class="v-row">
              <span class="muted"><Icon name="history" /></span>
              <span class="time">{versionTime(v)}</span>
              <span class="mono muted grow">{v}</span>
              <button class="btn btn-ghost" disabled={busy} onclick={() => (ask = v)}>
                <Icon name="archive-restore" size={15} />Restore
              </button>
            </div>
          {/each}
        {/each}
      {/if}
    </div>

    <div class="v-note">
      <Icon name="shield" size={14} />
      Restores go to a new folder in ~/driftsync-restore/{pair.id}/. Your {pair.name} folder is never overwritten.
    </div>
  </div>
</div>

{#if ask}
  <Confirm
    icon="archive-restore"
    title={ask === 'current' ? `Restore the latest backup of ${pair.name}?` : `Restore the ${versionLabel(ask)} version of ${pair.name}?`}
    message={`The files are copied to a new folder that opens when done. Nothing in ${pair.source} changes.`}
    path={`~/driftsync-restore/${pair.id}/${ask === 'current' ? 'current_<now>' : ask}`}
    confirmLabel="Restore"
    confirmIcon="archive-restore"
    onConfirm={() => restore(ask)}
    onCancel={() => (ask = null)}
  />
{/if}
