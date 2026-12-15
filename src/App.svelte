<script>
  import { onMount } from 'svelte';
  import * as api from './lib/api.js';
  import PairCard from './lib/PairCard.svelte';
  import PairForm from './lib/PairForm.svelte';
  import { bytes, duration, percent } from './lib/format.js';

  let pairs = $state([]);
  let autostart = $state(false);
  let editing = $state(null); // pair object being edited, or {} for a new one
  let error = $state('');
  let theme = $state(localStorage.getItem('theme') || 'system');

  function setTheme(t) {
    theme = t;
    if (t === 'system') {
      localStorage.removeItem('theme');
      delete document.documentElement.dataset.theme;
    } else {
      localStorage.setItem('theme', t);
      document.documentElement.dataset.theme = t;
    }
  }
  // Pairs syncing or restoring right now, for the summary strip.
  let running = $derived(pairs.filter((v) => v.status === 'syncing' || v.status === 'restoring'));

  onMount(() => {
    api.listPairs().then((p) => (pairs = p));
    api.getAutostart().then((v) => (autostart = v));
    const un = api.onPairs((p) => (pairs = p));
    return () => un.then((f) => f());
  });

  async function toggleAutostart(e) {
    try {
      autostart = await api.setAutostart(e.currentTarget.checked);
    } catch (err) {
      error = String(err);
    }
  }
</script>

<header>
  <div class="brand">
    <h1>driftsync</h1>
    <span class="muted">back up folders to Google Drive with rclone</span>
  </div>
  <div class="actions">
    <div class="theme" role="group" aria-label="Theme">
      {#each [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']] as [value, label] (value)}
        <button class:on={theme === value} onclick={() => setTheme(value)}>{label}</button>
      {/each}
    </div>
    <label class="toggle">
      <input type="checkbox" checked={autostart} onchange={toggleAutostart} />
      Start at login
    </label>
    <button class="primary" onclick={() => (editing = {})}>+ Add pair</button>
  </div>
</header>

{#if running.length}
  <div class="running">
    {#each running as v (v.pair.id)}
      <div class="running-item">
        <span class="spin">⟳</span>
        <b>{v.pair.name}</b>
        {#if v.status === 'restoring'}<span class="muted">restore</span>{/if}
        {#if v.progress}
          <span class="running-bar"><span style="width: {percent(v.progress)}%"></span></span>
          <span>{percent(v.progress).toFixed(0)}%</span>
          {#if v.progress.speed > 0}<span class="muted">{bytes(v.progress.speed)}/s</span>{/if}
          {#if v.progress.eta != null}<span class="muted">ETA {duration(v.progress.eta)}</span>{/if}
          <span class="muted">files {v.progress.transfers}/{v.progress.totalTransfers}</span>
        {:else}
          <span class="muted">preparing…</span>
        {/if}
      </div>
    {/each}
  </div>
{/if}

{#if error}
  <p class="error banner">{error}</p>
{/if}

<main>
  {#each pairs as view (view.pair.id)}
    <PairCard {view} onEdit={() => (editing = view.pair)} />
  {:else}
    <div class="empty">
      <p>No sync pairs yet.</p>
      <button class="primary" onclick={() => (editing = {})}>Add pair</button>
    </div>
  {/each}
</main>

{#if editing}
  <PairForm
    pair={editing}
    busy={pairs.find((v) => v.pair.id === editing.id)?.status === 'syncing'}
    onClose={() => (editing = null)}
  />
{/if}
