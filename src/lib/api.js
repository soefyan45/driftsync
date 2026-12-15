// Thin wrappers around the Rust commands (see src-tauri/src/main.rs).
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

// Pairs and runs
export const listPairs = () => invoke('list_pairs');
export const syncNow = (id) => invoke('sync_now', { id });
export const stopRun = (id) => invoke('stop_run', { id });
export const listVersions = (id) => invoke('list_versions', { id });
export const restoreVersion = (id, version) => invoke('restore_version', { id, version });
export const readLog = (id, lines = 300) => invoke('read_log', { id, lines });
export const logFile = (id) => invoke('log_file', { id });
export const savePair = (pair) => invoke('save_pair', { pair });
export const deletePair = (id) => invoke('delete_pair', { id });
export const listRemotes = () => invoke('list_remotes');
export const getAutostart = () => invoke('get_autostart');
export const setAutostart = (enabled) => invoke('set_autostart', { enabled });
export const openPath = (path) => invoke('open_path', { path });

// Google accounts (rclone remotes)
export const listAccounts = () => invoke('list_accounts');
export const accountAbout = (remote) => invoke('account_about', { remote });
export const addAccount = (account) => invoke('add_account', { account });
export const reconnectAccount = (remote) => invoke('reconnect_account', { remote });
export const cancelAuth = () => invoke('cancel_auth');
export const renameAccount = (remote, name) => invoke('rename_account', { remote, name });
export const removeAccount = (remote) => invoke('remove_account', { remote });
export const openUrl = (url) => invoke('open_url', { url });

/** Full pair list pushed by the backend on every change and every progress tick. */
export const onPairs = (cb) => listen('pairs', (e) => cb(e.payload));
/** {remote, url}: rclone's sign-in link (it also opens the browser itself). */
export const onAccountAuth = (cb) => listen('account-auth', (e) => cb(e.payload));
/** {remote, ok, message}: the sign-in finished, failed or was cancelled. */
export const onAccountDone = (cb) => listen('account-done', (e) => cb(e.payload));

/** Title bar follows the chosen theme; null = system. */
export const setWindowTheme = (theme) =>
  invoke('set_window_theme', { theme: theme === 'light' || theme === 'dark' ? theme : 'system' }).catch(() => {});
