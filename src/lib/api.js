// Thin wrappers around the Rust commands (see src-tauri/src/main.rs).
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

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

/** Full pair list pushed by the backend on every change and every progress tick. */
export const onPairs = (cb) => listen('pairs', (e) => cb(e.payload));
