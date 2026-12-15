<script>
  // Minimize / maximize / close in the app header (the window has no OS title bar).
  // Close hides the window to the tray (see on_window_event in main.rs).
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Icon from './Icon.svelte';

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    const refresh = () => win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    refresh();
    const un = win.onResized(refresh);
    return () => un.then((f) => f());
  });
</script>

<div class="window-controls">
  <button title="Minimize" aria-label="Minimize" onclick={() => win.minimize()}><Icon name="minus" size={14} /></button>
  <button title={maximized ? 'Restore' : 'Maximize'} aria-label={maximized ? 'Restore' : 'Maximize'} onclick={() => win.toggleMaximize()}>
    <Icon name={maximized ? 'minimize-2' : 'maximize-2'} size={13} />
  </button>
  <button class="close" title="Close to tray" aria-label="Close" onclick={() => win.close()}><Icon name="x" size={14} /></button>
</div>
