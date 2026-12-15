<script>
  // Add a Google account (or sign in again): 1 name + access, 2 OAuth client, 3 browser sign-in.
  // Client id/secret go straight to rclone (`rclone config create`); nothing is kept here.
  import { onMount, untrack } from 'svelte';
  import * as api from './api.js';
  import Icon from './Icon.svelte';
  import { initial } from './format.js';

  let { accounts = [], reconnect = '', onClose, onDone } = $props();

  const isReconnect = untrack(() => !!reconnect);
  let step = $state(untrack(() => (reconnect ? 3 : 1)));
  let name = $state('');
  let remote = $state('');
  let remoteEdited = $state(false);
  let scope = $state('drive.file');
  let mode = $state(untrack(() => (accounts.length ? 'reuse' : 'own')));
  let reuseFrom = $state(untrack(() => accounts[0]?.remote ?? ''));
  let clientId = $state('');
  let clientSecret = $state('');
  let error = $state('');
  // step 3: 'starting' | 'waiting' | 'done' | 'failed'
  let phase = $state('starting');
  let authUrl = $state('');
  let target = $state(untrack(() => reconnect));

  const taken = $derived(new Set(accounts.map((a) => a.remote)));
  const reuseAccount = $derived(accounts.find((a) => a.remote === reuseFrom));
  const label = $derived(isReconnect ? (accounts.find((a) => a.remote === reconnect)?.name ?? reconnect) : name.trim() || remote);

  function suggest(n) {
    let base = 'gdrive-' + (n.split('@')[0].toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'account');
    let r = base;
    for (let i = 2; taken.has(r); i++) r = `${base}-${i}`;
    return r;
  }

  $effect(() => {
    const n = name;
    if (!remoteEdited) remote = n.trim() ? suggest(n) : '';
  });

  function next1(e) {
    e.preventDefault();
    error = '';
    if (!/^[A-Za-z0-9_-]{1,40}$/.test(remote)) return (error = 'Remote name may use letters, digits, - and _.');
    if (taken.has(remote)) return (error = `A remote named ${remote} already exists.`);
    step = 2;
  }

  async function start(e) {
    e?.preventDefault();
    error = '';
    if (mode === 'own' && (!clientId.trim() || !clientSecret.trim())) return (error = 'Paste both the client ID and the client secret.');
    step = 3;
    phase = 'starting';
    authUrl = '';
    target = remote;
    try {
      await api.addAccount({
        name: name.trim() || remote,
        remote,
        scope,
        mode,
        clientId: mode === 'own' ? clientId.trim() : null,
        clientSecret: mode === 'own' ? clientSecret.trim() : null,
        reuseFrom: mode === 'reuse' ? reuseFrom : null,
      });
      phase = 'waiting';
      clientSecret = '';
    } catch (err) {
      error = String(err);
      step = 2;
    }
  }

  async function startReconnect() {
    phase = 'starting';
    error = '';
    try {
      await api.reconnectAccount(reconnect);
      phase = 'waiting';
    } catch (err) {
      error = String(err);
      phase = 'failed';
    }
  }

  function cancel() {
    if (step === 3 && (phase === 'waiting' || phase === 'starting')) api.cancelAuth();
    onClose();
  }

  onMount(() => {
    const offs = [
      api.onAccountAuth((e) => {
        if (e.remote === target) {
          authUrl = e.url;
          phase = 'waiting';
        }
      }),
      api.onAccountDone((e) => {
        if (e.remote !== target) return;
        if (e.ok) {
          phase = 'done';
          onDone?.(e.remote);
        } else {
          phase = 'failed';
          error = e.message;
        }
      }),
    ];
    if (isReconnect) startReconnect();
    return () => offs.forEach((p) => p.then((f) => f()));
  });

  const steps = ['Account', 'Google Cloud client', 'Sign in'];
</script>

<div class="overlay top" role="presentation">
  <div class="dialog" role="dialog" aria-modal="true">
    <div class="dialog-head" style="flex-direction: column; align-items: stretch; gap: 0">
      <div style="display: flex; align-items: center; gap: 12px">
        <h2 class="grow">{isReconnect ? `Sign in again: ${label}` : 'Add Google account'}</h2>
        {#if phase !== 'done'}
          <button class="btn btn-icon" title="Close" onclick={cancel}><Icon name="x" size={15} /></button>
        {/if}
      </div>
      {#if !isReconnect}
        <div class="stepper">
          {#each steps as s, i (s)}
            {#if i > 0}<span class="line"></span>{/if}
            <span class="step" class:current={step === i + 1} class:done={step > i + 1 || (i === 2 && phase === 'done')}>
              <span class="dot">
                {#if step > i + 1 || (i === 2 && phase === 'done')}<Icon name="check" size={12} />{:else}{i + 1}{/if}
              </span>
              {s}
            </span>
          {/each}
        </div>
      {/if}
    </div>

    {#if step === 1}
      <form onsubmit={next1}>
        <div class="dialog-body">
          <div class="grid2">
            <label class="field">
              <span class="label">Display name</span>
              <span class="input"><Icon name="user" size={15} /><input bind:value={name} required placeholder="you@gmail.com" /></span>
              <span class="help">Shown on cards and in the pair form.</span>
            </label>
            <label class="field">
              <span class="label">rclone remote name</span>
              <span class="input"><Icon name="hard-drive" size={15} /><input class="mono" bind:value={remote} oninput={() => (remoteEdited = true)} required placeholder="gdrive-work" /></span>
              <span class="help">Letters, digits, - and _. Must be new.</span>
            </label>
          </div>
          <div class="field">
            <span class="label">What driftsync may see in this Drive</span>
            <button type="button" class="option" class:on={scope === 'drive.file'} onclick={() => (scope = 'drive.file')}>
              <span class="radio"></span>
              <span class="opt">
                <span class="opt-title">Only files driftsync creates (recommended)</span>
                <span class="opt-sub">Your other Drive files stay invisible to driftsync. Scope drive.file.</span>
              </span>
            </button>
            <button type="button" class="option" class:on={scope === 'drive'} onclick={() => (scope = 'drive')}>
              <span class="radio"></span>
              <span class="opt">
                <span class="opt-title">Full Drive access</span>
                <span class="opt-sub">Needed only to back up into folders another app created. Scope drive.</span>
              </span>
            </button>
          </div>
          {#if error}<p class="form-error">{error}</p>{/if}
        </div>
        <div class="dialog-foot">
          <button type="button" class="btn btn-secondary no-icon" onclick={cancel}>Cancel</button>
          <button type="submit" class="btn btn-primary no-icon">Continue</button>
        </div>
      </form>
    {:else if step === 2}
      <form onsubmit={start}>
        <div class="dialog-body" style="gap: 12px">
          <button type="button" class="option" class:on={mode === 'reuse'} class:plain={mode === 'reuse'} disabled={!accounts.length} onclick={() => (mode = 'reuse')}>
            <span class="radio"></span>
            <span class="opt">
              <span class="opt-title">Reuse the client of an account you already added</span>
              <span class="opt-sub">No typing. rclone copies the ID and secret itself, then you sign in with the other Google account.</span>
              {#if mode === 'reuse' && accounts.length}
                <select class="input mono" style="margin-top: 8px; height: 34px; color: var(--text)" bind:value={reuseFrom} onclick={(e) => e.stopPropagation()}>
                  {#each accounts as a (a.remote)}
                    <option value={a.remote}>{a.name} · {a.remote}</option>
                  {/each}
                </select>
              {/if}
            </span>
          </button>

          {#if mode === 'own'}
            <div class="option-block">
              <div style="display: flex; gap: 12px">
                <span class="radio" style="border: 5px solid var(--accent)"></span>
                <span class="opt" style="display: flex; flex-direction: column; gap: 2px">
                  <span class="opt-title" style="font-size: 13px; font-weight: 600">My own Google Cloud OAuth client (recommended)</span>
                  <span class="muted small">Fast and reliable. About 5 minutes to set up, once per Google Cloud project.</span>
                </span>
              </div>
              <label class="field">
                <span class="label">Client ID</span>
                <span class="input"><Icon name="key-round" size={15} /><input class="mono" bind:value={clientId} placeholder="123456789012-abc.apps.googleusercontent.com" autocomplete="off" spellcheck="false" /></span>
              </label>
              <label class="field">
                <span class="label">Client secret</span>
                <span class="input">
                  <Icon name="lock" size={15} />
                  <input class="mono" type="password" bind:value={clientSecret} autocomplete="off" spellcheck="false" />
                </span>
              </label>
              <div class="guide">
                <strong>Create it in Google Cloud Console</strong>
                <ol>
                  <li>Create or pick a project.</li>
                  <li>APIs &amp; Services › Library: enable Google Drive API.</li>
                  <li>OAuth consent screen: External, then Publish app. In Testing, Google ends the sign-in every 7 days.</li>
                  <li>Credentials › Create credentials › OAuth client ID › Desktop app.</li>
                  <li>Paste the client ID and secret above.</li>
                </ol>
                <button type="button" class="btn btn-secondary" onclick={() => api.openUrl('https://console.cloud.google.com/apis/credentials')}>
                  <Icon name="external-link" size={15} />Open Google Cloud Console
                </button>
              </div>
            </div>
          {:else}
            <button type="button" class="option" onclick={() => (mode = 'own')}>
              <span class="radio"></span>
              <span class="opt">
                <span class="opt-title">My own Google Cloud OAuth client (recommended)</span>
                <span class="opt-sub">Fast and reliable. About 5 minutes to set up, once per Google Cloud project.</span>
              </span>
            </button>
          {/if}

          <button type="button" class="option" class:on={mode === 'shared'} class:plain={mode === 'shared'} onclick={() => (mode = 'shared')}>
            <span class="radio"></span>
            <span class="opt">
              <span class="opt-title">rclone's shared client</span>
              <span class="opt-sub">No setup, but Google often slows it down (rate limit exceeded).</span>
            </span>
          </button>

          <p class="hint"><Icon name="lock" size={14} />The ID and secret are handed to rclone and saved in rclone.conf. driftsync keeps no copy.</p>
          {#if error}<p class="form-error">{error}</p>{/if}
        </div>
        <div class="dialog-foot">
          <button type="button" class="btn btn-secondary" onclick={() => { error = ''; step = 1; }}><Icon name="chevron-left" size={15} />Back</button>
          <button type="submit" class="btn btn-primary no-icon">Continue</button>
        </div>
      </form>
    {:else}
      {#if phase === 'done'}
        <div class="center-body">
          <span class="tile ok"><Icon name="circle-check" size={24} /></span>
          <h2>{label} is connected</h2>
          <p>Remote {target} is saved in rclone.conf and ready for backups.</p>
        </div>
        <div class="dialog-foot">
          <button class="btn btn-primary no-icon" onclick={onClose}>Done</button>
        </div>
      {:else if phase === 'failed'}
        <div class="center-body">
          <span class="tile fail"><Icon name="triangle-alert" size={24} /></span>
          <h2>Sign-in did not finish</h2>
          <p>{error || 'Google did not confirm the sign-in.'}{isReconnect ? '' : ' Nothing was added to rclone.conf.'}</p>
        </div>
        <div class="dialog-foot">
          <button class="btn btn-secondary no-icon" onclick={onClose}>Close</button>
          <button class="btn btn-primary" onclick={() => (isReconnect ? startReconnect() : start())}><Icon name="refresh-cw" size={15} />Try again</button>
        </div>
      {:else}
        <div class="center-body">
          <span class="tile sync"><Icon name="loader-circle" size={24} spin /></span>
          <h2>Finish signing in in your browser</h2>
          <p>A Google page opened. Pick the {label} account and allow access. This window updates by itself when you are done.</p>
          {#if authUrl}
            <button class="btn btn-ghost" onclick={() => api.openUrl(authUrl)}><Icon name="external-link" size={15} />Open the Google page again</button>
          {/if}
        </div>
        <div class="dialog-foot">
          <button class="btn btn-secondary no-icon" onclick={cancel}>Cancel</button>
        </div>
      {/if}
    {/if}
  </div>
</div>
