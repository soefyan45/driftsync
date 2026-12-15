<script>
  import * as api from './api.js';
  import Icon from './Icon.svelte';
  import Confirm from './Confirm.svelte';
  import { bytes, initial } from './format.js';

  let { accounts = [], loading = false, loadError = '', onAdd, onReconnect, onChanged } = $props();

  // remote -> {state: 'checking' | 'ok' | 'expired' | 'error', about, message}
  let checks = $state({});
  let menuFor = $state('');
  let renaming = $state(null); // {remote, name}
  let removing = $state(null); // account
  let error = $state('');

  const CLIENT = { own: 'own OAuth client', shared: "rclone's shared client", reused: 'reused OAuth client' };
  const SCOPE = { 'drive.file': 'only files driftsync creates', drive: 'full Drive access' };

  async function check(remote) {
    checks[remote] = { state: 'checking' };
    try {
      checks[remote] = { state: 'ok', about: await api.accountAbout(remote) };
    } catch (e) {
      const msg = String(e);
      checks[remote] = msg.startsWith('expired:')
        ? { state: 'expired', message: msg.slice(8).trim() }
        : { state: 'error', message: msg };
    }
  }

  // Check every account once when the list changes.
  let checkedKey = '';
  $effect(() => {
    const key = accounts.map((a) => a.remote).join(',');
    if (key !== checkedKey) {
      checkedKey = key;
      for (const a of accounts) if (!checks[a.remote]) check(a.remote);
    }
  });

  async function saveName(e) {
    e.preventDefault();
    try {
      await api.renameAccount(renaming.remote, renaming.name);
      renaming = null;
      onChanged();
    } catch (err) {
      error = String(err);
    }
  }

  async function remove() {
    const a = removing;
    removing = null;
    try {
      await api.removeAccount(a.remote);
      onChanged();
    } catch (err) {
      error = String(err);
    }
  }
</script>

<main class="list">
  {#if error || loadError}
    <div class="alert fail"><Icon name="triangle-alert" /><div class="body">{error || loadError}</div></div>
  {/if}

  {#if loading && !accounts.length}
    <p class="muted">Reading rclone remotes…</p>
  {:else if !accounts.length}
    <div class="empty">
      <span class="tile sync"><Icon name="user" size={26} /></span>
      <h2>No Google account yet</h2>
      <p>Connect a Google account to back up to its Drive. Sign-in happens on Google's page in your browser; rclone keeps the token.</p>
      <button class="btn btn-primary" onclick={onAdd}><Icon name="plus" size={16} />Add Google account</button>
    </div>
  {:else}
    {#each accounts as a, i (a.remote)}
      {@const c = checks[a.remote] ?? { state: 'checking' }}
      <section class="card">
        <div class="card-top">
          <span class="avatar" class:alt={i % 2 === 1} style="width: 40px; height: 40px; font-size: 16px">{initial(a.name)}</span>
          <div class="card-info">
            <div class="name-row">
              <h2>{a.name}</h2>
              {#if c.state === 'ok'}
                <span class="badge ok"><Icon name="circle-check" size={14} />Connected</span>
              {:else if c.state === 'expired'}
                <span class="badge fail"><Icon name="triangle-alert" size={14} />Sign-in expired</span>
              {:else if c.state === 'error'}
                <span class="badge fail"><Icon name="triangle-alert" size={14} />Can't reach Drive</span>
              {:else}
                <span class="badge off"><Icon name="loader-circle" size={14} spin />Checking</span>
              {/if}
            </div>
            <div class="route">
              <Icon name="hard-drive" size={13} />
              <span class="mono">{a.remote}</span>
              {#if CLIENT[a.client]}<span>· {CLIENT[a.client]}</span>{/if}
              {#if SCOPE[a.scope]}<span>· {SCOPE[a.scope]}</span>{/if}
            </div>
          </div>
          <div class="card-actions">
            {#if c.state === 'expired'}
              <button class="btn btn-secondary" onclick={() => onReconnect(a.remote)}><Icon name="log-in" size={15} />Sign in again</button>
            {:else}
              <button class="btn btn-secondary" disabled={c.state === 'checking'} onclick={() => check(a.remote)}>
                <Icon name="plug" size={15} />Test
              </button>
            {/if}
            <div class="popover-anchor">
              <button class="btn btn-icon" title="More" onclick={() => (menuFor = menuFor === a.remote ? '' : a.remote)}>
                <Icon name="ellipsis" size={15} />
              </button>
              {#if menuFor === a.remote}
                <div class="menu right">
                  <button onclick={() => { menuFor = ''; renaming = { remote: a.remote, name: a.name }; }}>
                    <Icon name="pencil" size={15} />Rename
                  </button>
                  <button onclick={() => { menuFor = ''; onReconnect(a.remote); }}>
                    <Icon name="log-in" size={15} />Sign in again
                  </button>
                  <div class="sep"></div>
                  <button class="danger" onclick={() => { menuFor = ''; removing = a; }}>
                    <Icon name="trash-2" size={15} />Remove account
                  </button>
                </div>
              {/if}
            </div>
          </div>
        </div>

        {#if c.state === 'ok' && c.about?.total}
          <div class="storage">
            <div class="numbers">
              <span class="muted">Drive storage</span>
              <span style="font-weight: 500">{bytes(c.about.used)} of {bytes(c.about.total)} used</span>
            </div>
            <div class="bar"><span style="width: {Math.min(100, (100 * (c.about.used ?? 0)) / c.about.total)}%"></span></div>
          </div>
        {/if}

        {#if c.state === 'expired'}
          <div class="alert fail">
            <Icon name="triangle-alert" />
            <div class="body">
              Google no longer accepts the saved sign-in{a.pairs.length ? `, so ${a.pairs.length} ${a.pairs.length === 1 ? 'pair fails' : 'pairs fail'}` : ''}.
              Sign in again; your backups on Drive are untouched.
            </div>
          </div>
        {:else if c.state === 'error'}
          <div class="alert fail"><Icon name="triangle-alert" /><div class="body">{c.message}</div></div>
        {/if}

        <div class="used-by">
          {#if a.pairs.length}
            Used by
            {#each a.pairs as name (name)}
              <span class="chip plain"><Icon name="folder" size={12} />{name}</span>
            {/each}
          {:else}
            Not used by any pair yet.
          {/if}
        </div>
      </section>
    {/each}

    <div class="alert info">
      <Icon name="info" />
      <div class="body">
        Accounts are rclone remotes. Sign-in tokens and client secrets stay in ~/.config/rclone/rclone.conf; driftsync never
        stores them. With "only files driftsync creates", a remote only sees backups made with the same OAuth client.
      </div>
    </div>
  {/if}
</main>

{#if renaming}
  <div class="overlay top" role="presentation" onclick={(e) => e.target === e.currentTarget && (renaming = null)}>
    <form class="dialog narrow" onsubmit={saveName}>
      <div class="dialog-head"><div class="grow"><h2>Rename account</h2><p>Only the label changes; the remote stays {renaming.remote}.</p></div></div>
      <div class="dialog-body">
        <label class="field">
          <span class="label">Display name</span>
          <span class="input"><Icon name="user" size={15} /><input bind:value={renaming.name} required placeholder="you@gmail.com" /></span>
        </label>
      </div>
      <div class="dialog-foot">
        <button type="button" class="btn btn-secondary no-icon" onclick={() => (renaming = null)}>Cancel</button>
        <button type="submit" class="btn btn-primary"><Icon name="check" size={16} />Save</button>
      </div>
    </form>
  </div>
{/if}

{#if removing}
  <Confirm
    icon="trash-2"
    danger
    title={`Remove ${removing.name}?`}
    message={removing.pairs.length
      ? `It is still used by ${removing.pairs.join(', ')}. Change or delete those pairs first.`
      : `The remote ${removing.remote} is deleted from rclone.conf. Backups already on Drive stay there.`}
    confirmLabel="Remove account"
    confirmIcon="trash-2"
    onConfirm={remove}
    onCancel={() => (removing = null)}
  />
{/if}
