<script>
  import { onMount } from 'svelte';
  import * as api from './lib/api.js';
  import Icon from './lib/Icon.svelte';
  import Logo from './lib/Logo.svelte';
  import Toggle from './lib/Toggle.svelte';
  import WindowControls from './lib/WindowControls.svelte';
  import PairCard from './lib/PairCard.svelte';
  import PairForm from './lib/PairForm.svelte';
  import VersionsDialog from './lib/VersionsDialog.svelte';
  import LogDialog from './lib/LogDialog.svelte';
  import AccountsPage from './lib/AccountsPage.svelte';
  import AddAccount from './lib/AddAccount.svelte';
  import { bytes, duration, when, percent } from './lib/format.js';

  let pairs = $state([]);
  let accounts = $state([]);
  let accountsLoading = $state(true);
  let accountsError = $state('');
  let tab = $state('backups');
  let autostart = $state(false);
  let theme = $state(localStorage.getItem('theme') || 'system');
  let error = $state('');

  let editing = $state(null); // pair being edited, or {} for a new one
  let versionsFor = $state(''); // pair id
  let logFor = $state(''); // pair id
  let accountDialog = $state(null); // {reconnect: '' | remote}

  const running = $derived(pairs.filter((v) => v.status === 'syncing' || v.status === 'restoring'));
  const failed = $derived(pairs.filter((v) => v.status === 'failed'));
  const nextRun = $derived(
    pairs
      .map((v) => v.nextRun)
      .filter(Boolean)
      .sort()[0],
  );
  const viewOf = (id) => pairs.find((v) => v.pair.id === id);

  const runningText = $derived.by(() => {
    if (!running.length) return '';
    if (running.length > 1) return `Syncing ${running.map((v) => v.pair.name).join(', ')}`;
    const v = running[0];
    const p = v.progress;
    const verb = v.status === 'restoring' ? 'Restoring' : 'Syncing';
    if (!p) return `${verb} ${v.pair.name}: comparing files…`;
    if (p.totalBytes > 0) {
      const eta = p.eta != null ? `, about ${duration(p.eta)} left` : '';
      return `${verb} ${v.pair.name}: ${bytes(p.bytes)} of ${bytes(p.totalBytes)}${eta}`;
    }
    return `${verb} ${v.pair.name}: ${percent(p).toFixed(0)}% checked`;
  });

  async function loadAccounts() {
    accountsLoading = true;
    accountsError = '';
    try {
      accounts = await api.listAccounts();
    } catch (e) {
      accountsError = String(e);
    } finally {
      accountsLoading = false;
    }
  }

  function setTheme(t) {
    theme = t;
    if (t === 'system') {
      localStorage.removeItem('theme');
      delete document.documentElement.dataset.theme;
    } else {
      localStorage.setItem('theme', t);
      document.documentElement.dataset.theme = t;
    }
    api.setWindowTheme(t);
  }

  async function toggleAutostart(v) {
    try {
      autostart = await api.setAutostart(v);
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    api.listPairs().then((p) => (pairs = p));
    api.getAutostart().then((v) => (autostart = v));
    loadAccounts();
    const un = api.onPairs((p) => (pairs = p));
    return () => un.then((f) => f());
  });
</script>

<!-- The window has no OS title bar: this header is the drag area and holds the window buttons. -->
<header class="app-header" data-tauri-drag-region>
  <Logo size={34} />
  <div class="app-title grow" data-tauri-drag-region>
    <h1 data-tauri-drag-region>driftsync</h1>
    <p data-tauri-drag-region>
      {#if pairs.length}
        {pairs.length} {pairs.length === 1 ? 'folder' : 'folders'} backed up to Google Drive
      {:else}
        No folders yet
      {/if}
    </p>
  </div>
  <div class="header-tools" data-tauri-drag-region>
    <div class="theme-switch" role="group" aria-label="Theme">
      {#each [['system', 'monitor', 'Follow the system'], ['light', 'sun', 'Light'], ['dark', 'moon', 'Dark']] as [value, icon, title] (value)}
        <button class:on={theme === value} {title} aria-label={title} onclick={() => setTheme(value)}><Icon name={icon} size={15} /></button>
      {/each}
    </div>
    <span class="divider"></span>
    <Toggle checked={autostart} label="Start at login" onchange={toggleAutostart} />
    {#if tab === 'backups'}
      <button class="btn btn-primary" onclick={() => (editing = {})}><Icon name="plus" size={16} />Add pair</button>
    {:else}
      <button class="btn btn-primary" onclick={() => (accountDialog = { reconnect: '' })}><Icon name="plus" size={16} />Add account</button>
    {/if}
  </div>
  <WindowControls />
</header>

<nav class="tabs">
  <button class="tab" class:on={tab === 'backups'} onclick={() => (tab = 'backups')}>
    <Icon name="folder-sync" size={16} />Backups <span class="count">{pairs.length}</span>
  </button>
  <button class="tab" class:on={tab === 'accounts'} onclick={() => { tab = 'accounts'; loadAccounts(); }}>
    <Icon name="user" size={16} />Google accounts <span class="count">{accounts.length}</span>
  </button>
</nav>

{#if error}
  <div class="strip fail"><Icon name="triangle-alert" size={15} /><span class="grow">{error}</span></div>
{/if}

{#if tab === 'backups'}
  {#if running.length}
    <div class="strip sync">
      <Icon name="refresh-cw" size={15} spin />
      <span class="grow">{runningText}</span>
      <span class="side">{running.length} of {pairs.length} running</span>
    </div>
  {:else if failed.length}
    <div class="strip fail">
      <Icon name="triangle-alert" size={15} />
      <span class="grow">{failed.length === 1 ? `${failed[0].pair.name} needs attention` : `${failed.length} pairs need attention`}</span>
      {#if nextRun}<span class="side">Next run {when(nextRun)}</span>{/if}
    </div>
  {:else if pairs.length}
    <div class="strip ok">
      <Icon name="circle-check" size={15} />
      <span class="grow">All backups are up to date</span>
      {#if nextRun}<span class="side">Next run {when(nextRun)}</span>{/if}
    </div>
  {/if}

  <main class="list">
    {#each pairs as view (view.pair.id)}
      <PairCard
        {view}
        {accounts}
        onEdit={() => (editing = view.pair)}
        onVersions={() => (versionsFor = view.pair.id)}
        onLog={() => (logFor = view.pair.id)}
      />
    {:else}
      <div class="empty">
        <span class="tile sync"><Icon name="folder-plus" size={26} /></span>
        <h2>Back up your first folder</h2>
        <p>
          Pick a folder and a Google Drive destination. driftsync copies it on a schedule and keeps replaced files for 30 days,
          so a bad save can be undone.
        </p>
        <button class="btn btn-primary" onclick={() => (editing = {})}><Icon name="plus" size={16} />Add your first pair</button>
        {#if !accountsLoading}
          {#if accounts.length}
            <span class="hint"><Icon name="circle-check" size={14} />{accounts.length === 1 ? `Google account ${accounts[0].name} found` : `${accounts.length} Google accounts found`}</span>
          {:else}
            <span class="hint"><Icon name="info" size={14} />No Google account yet: add one in the pair form or the Google accounts tab.</span>
          {/if}
        {/if}
      </div>
    {/each}
  </main>
{:else}
  <AccountsPage
    {accounts}
    loading={accountsLoading}
    loadError={accountsError}
    onAdd={() => (accountDialog = { reconnect: '' })}
    onReconnect={(remote) => (accountDialog = { reconnect: remote })}
    onChanged={loadAccounts}
  />
{/if}

{#if editing}
  <PairForm
    pair={editing}
    {accounts}
    busy={['syncing', 'restoring'].includes(viewOf(editing.id)?.status)}
    onClose={() => { editing = null; loadAccounts(); }}
    onAddAccount={() => (accountDialog = { reconnect: '' })}
  />
{/if}

{#if versionsFor && viewOf(versionsFor)}
  <VersionsDialog view={viewOf(versionsFor)} onClose={() => (versionsFor = '')} />
{/if}

{#if logFor && viewOf(logFor)}
  <LogDialog view={viewOf(logFor)} onClose={() => (logFor = '')} />
{/if}

{#if accountDialog}
  <AddAccount
    {accounts}
    reconnect={accountDialog.reconnect}
    onClose={() => { accountDialog = null; loadAccounts(); }}
    onDone={loadAccounts}
  />
{/if}
