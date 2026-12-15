<script>
  import { untrack } from 'svelte';
  import * as api from './api.js';
  import Icon from './Icon.svelte';
  import Toggle from './Toggle.svelte';
  import Confirm from './Confirm.svelte';
  import { initial } from './format.js';

  let { pair, accounts = [], busy = false, onClose, onAddAccount } = $props();

  const isNew = untrack(() => !pair.id);
  const CUSTOM = '__custom__';

  // Split "remote:folder" into the account picker and the Drive folder field.
  function splitDest(dest) {
    const i = (dest ?? '').indexOf(':');
    if (i > 0 && !dest.slice(0, i).includes('/')) return [dest.slice(0, i), dest.slice(i + 1)];
    return ['', dest ?? ''];
  }

  let f = $state(
    untrack(() => {
      const [remote, folder] = splitDest(pair.dest);
      const known = accounts.some((a) => a.remote === remote);
      return {
        id: pair.id ?? '',
        name: pair.name ?? '',
        source: pair.source ?? '',
        remote: known ? remote : pair.dest ? CUSTOM : (accounts[0]?.remote ?? CUSTOM),
        folder: known ? folder : '',
        customDest: known ? '' : (pair.dest ?? ''),
        excludes: (pair.excludes ?? []).join('\n'),
        intervalMin: pair.intervalMin ?? 15,
        maxDelete: pair.maxDelete ?? 200,
        keepDays: pair.keepDays ?? 30,
        transfers: pair.transfers ?? 4,
        requireGlob: pair.requireGlob ?? '',
        extraLock: pair.extraLock ?? '',
        enabled: pair.enabled ?? true,
      };
    }),
  );

  let menuOpen = $state(false);
  let advanced = $state(untrack(() => !!(pair.requireGlob || pair.extraLock)));
  let error = $state('');
  let saving = $state(false);
  let askDelete = $state(false);

  const selectedIndex = $derived(accounts.findIndex((a) => a.remote === f.remote));
  const selected = $derived(selectedIndex >= 0 ? accounts[selectedIndex] : null);
  const dest = $derived(
    f.remote === CUSTOM ? f.customDest.trim() : `${f.remote}:${f.folder.trim().replace(/^\/+|\/+$/g, '')}`,
  );

  function pick(remote) {
    f.remote = remote;
    menuOpen = false;
    if (remote !== CUSTOM && !f.folder && f.name) f.folder = `${f.name.trim().replace(/\s+/g, '-')}-backup`;
  }

  async function save(e) {
    e.preventDefault();
    error = '';
    if (f.remote !== CUSTOM && !f.folder.trim()) {
      error = 'Pick a folder name on Drive, e.g. Documents-backup';
      return;
    }
    saving = true;
    try {
      await api.savePair({
        id: f.id,
        name: f.name,
        source: f.source,
        dest,
        excludes: f.excludes.split('\n'),
        intervalMin: Number(f.intervalMin),
        maxDelete: Number(f.maxDelete),
        keepDays: Number(f.keepDays),
        transfers: Number(f.transfers),
        requireGlob: f.requireGlob || null,
        extraLock: f.extraLock || null,
        enabled: f.enabled,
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
    <div class="dialog-head">
      <div class="grow">
        <h2>{isNew ? 'Add pair' : 'Edit pair'}</h2>
        <p>{isNew ? 'A local folder and where on Google Drive it is backed up.' : 'Changes apply from the next run.'}</p>
      </div>
      <button type="button" class="btn btn-icon" title="Close" onclick={onClose}><Icon name="x" size={15} /></button>
    </div>

    <div class="dialog-body">
      <label class="field">
        <span class="label">Name</span>
        <span class="input"><Icon name="tag" size={15} /><input bind:value={f.name} required placeholder="Documents" /></span>
      </label>

      <label class="field">
        <span class="label">Local folder</span>
        <span class="input"><Icon name="folder" size={15} /><input class="mono" bind:value={f.source} required placeholder="~/Documents" /></span>
        <span class="help">Sync is refused if this folder is missing or empty.</span>
      </label>

      <div class="field">
        <span class="label">Google account</span>
        <div class="select">
          <button type="button" class="input select-btn" class:focus={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
            {#if f.remote === CUSTOM}
              <Icon name="hard-drive" size={15} />
              <span class="grow">Other rclone destination</span>
            {:else if selected}
              <span class="avatar" class:alt={selectedIndex % 2 === 1} style="width: 22px; height: 22px; font-size: 11px">{initial(selected.name)}</span>
              <span style="font-weight: 500">{selected.name}</span>
              <span class="mono muted grow">{selected.remote}</span>
            {:else}
              <span class="grow muted">Pick an account</span>
            {/if}
            <Icon name={menuOpen ? 'chevron-up' : 'chevron-down'} size={16} />
          </button>
          {#if menuOpen}
            <div class="menu">
              {#each accounts as a, i (a.remote)}
                <button type="button" class:on={a.remote === f.remote} onclick={() => pick(a.remote)}>
                  <span class="avatar" class:alt={i % 2 === 1} style="width: 22px; height: 22px; font-size: 11px">{initial(a.name)}</span>
                  <span class="grow">
                    <span style="font-weight: 600">{a.name}</span>
                    <span class="sub">{a.remote} · {a.pairs.length} {a.pairs.length === 1 ? 'pair' : 'pairs'}</span>
                  </span>
                  {#if a.remote === f.remote}<Icon name="check" size={16} />{/if}
                </button>
              {/each}
              <button type="button" class:on={f.remote === CUSTOM} onclick={() => pick(CUSTOM)}>
                <Icon name="hard-drive" size={16} /><span class="grow">Other rclone destination</span>
              </button>
              <div class="sep"></div>
              <button type="button" class="add" onclick={() => { menuOpen = false; onAddAccount?.(); }}>
                <Icon name="plus" size={16} />Add Google account…
              </button>
            </div>
          {/if}
        </div>
      </div>

      {#if f.remote === CUSTOM}
        <label class="field">
          <span class="label">rclone destination</span>
          <span class="input"><Icon name="hard-drive" size={15} /><input class="mono" bind:value={f.customDest} required placeholder="remote:folder" /></span>
          <span class="help">Files go to <span class="mono">…/current</span>, replaced or deleted files to <span class="mono">…/versions/&lt;date&gt;</span>.</span>
        </label>
      {:else}
        <label class="field">
          <span class="label">Folder on Drive</span>
          <span class="input prefixed">
            <span class="prefix"><Icon name="cloud" size={14} />My Drive /</span>
            <input class="mono" bind:value={f.folder} placeholder="Documents-backup" />
          </span>
          <span class="help">Stored as <span class="mono">{dest}</span>. Two pairs cannot share one folder.</span>
        </label>
      {/if}

      <div class="section">
        <h3>Schedule & safety</h3>
        <div class="grid2">
          <label class="field">
            <span class="label">Run every</span>
            <span class="input"><Icon name="timer" size={15} /><input type="number" min="1" bind:value={f.intervalMin} /><span class="suffix">minutes</span></span>
          </label>
          <label class="field">
            <span class="label">Keep old versions</span>
            <span class="input"><Icon name="history" size={15} /><input type="number" min="0" bind:value={f.keepDays} /><span class="suffix">days</span></span>
          </label>
          <label class="field">
            <span class="label">Max deletions per run</span>
            <span class="input"><Icon name="shield" size={15} /><input type="number" min="1" bind:value={f.maxDelete} /></span>
          </label>
          <label class="field">
            <span class="label">Parallel uploads</span>
            <span class="input"><Icon name="arrow-right-left" size={15} /><input type="number" min="1" max="16" bind:value={f.transfers} /></span>
          </label>
        </div>
      </div>

      <label class="field">
        <span class="label">Skip these (one pattern per line)</span>
        <textarea class="input" rows="3" bind:value={f.excludes} placeholder="*.tmp"></textarea>
      </label>

      <button type="button" class="disclosure" onclick={() => (advanced = !advanced)}>
        <Icon name={advanced ? 'chevron-down' : 'chevron-right'} size={15} />
        Advanced
        <span class="muted grow">Required match, extra lock file</span>
      </button>
      {#if advanced}
        <div class="grid2">
          <label class="field">
            <span class="label">Required match</span>
            <span class="input"><input class="mono" bind:value={f.requireGlob} placeholder="*/project.json" /></span>
            <span class="help">Sync is refused when nothing in the folder matches. Empty: the folder only has to be non-empty.</span>
          </label>
          <label class="field">
            <span class="label">Extra lock file</span>
            <span class="input"><input class="mono" bind:value={f.extraLock} placeholder="(none)" /></span>
            <span class="help">Held during a sync, so another backup tool never runs at the same time.</span>
          </label>
        </div>
      {/if}

      <Toggle checked={f.enabled} label="Run on schedule" onchange={(v) => (f.enabled = v)} />

      {#if error}<p class="form-error">{error}</p>{/if}
    </div>

    <div class="dialog-foot">
      {#if !isNew}
        <button type="button" class="btn btn-danger left" disabled={busy} onclick={() => (askDelete = true)}>
          <Icon name="trash-2" size={15} />Delete pair
        </button>
      {/if}
      <button type="button" class="btn btn-secondary no-icon" onclick={onClose}>Cancel</button>
      <button type="submit" class="btn btn-primary" disabled={saving}><Icon name="check" size={16} />Save</button>
    </div>
  </form>
</div>

{#if askDelete}
  <Confirm
    icon="trash-2"
    danger
    title={`Delete the pair "${pair.name}"?`}
    message="Only the settings are removed. The backup on Drive stays where it is."
    confirmLabel="Delete pair"
    confirmIcon="trash-2"
    onConfirm={remove}
    onCancel={() => (askDelete = false)}
  />
{/if}
