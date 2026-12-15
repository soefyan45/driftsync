<script>
  import * as api from './api.js';
  import Icon from './Icon.svelte';

  let { view, onClose } = $props();

  const pair = $derived(view.pair);
  let fileLog = $state('');
  let error = $state('');

  async function loadFile() {
    try {
      fileLog = await api.readLog(pair.id, 400);
    } catch (e) {
      error = String(e);
    }
  }

  async function openFile() {
    try {
      await api.openPath(await api.logFile(pair.id));
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="overlay" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dialog wide" role="dialog" aria-modal="true">
    <div class="dialog-head">
      <div class="grow">
        <h2>Log of {pair.name}</h2>
        <p>{fileLog ? 'Last 400 lines of the log file' : 'Current or last run'}</p>
      </div>
      <button class="btn btn-icon" title="Close" onclick={onClose}><Icon name="x" size={15} /></button>
    </div>
    <div class="dialog-body">
      {#if error}<div class="alert fail"><Icon name="triangle-alert" /><div class="body">{error}</div></div>{/if}
      {#if fileLog}
        <pre class="log">{fileLog}</pre>
      {:else if view.recent.length}
        <pre class="log">{view.recent.join('\n')}</pre>
      {:else}
        <p class="muted">No log for this run yet.</p>
      {/if}
    </div>
    <div class="dialog-foot">
      <button class="btn btn-ghost left" onclick={openFile}><Icon name="external-link" size={15} />Open log file</button>
      {#if !fileLog}
        <button class="btn btn-secondary" onclick={loadFile}><Icon name="scroll-text" size={15} />Show full log</button>
      {/if}
      <button class="btn btn-primary no-icon" onclick={onClose}>Close</button>
    </div>
  </div>
</div>
