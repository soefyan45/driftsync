// Dev only: fake Tauri backend so the UI can be opened in a normal browser
// (http://localhost:5173) and clicked through. Loaded by main.js only when
// import.meta.env.DEV and no Tauri runtime is present; never part of a build.
const now = Date.now();
const iso = (msAgo) => new Date(now - msAgo).toISOString();
const min = 60_000;

const callbacks = new Map();
let nextId = 1;
const listeners = new Map(); // event -> [{id, cb}]

function emit(event, payload) {
  for (const l of listeners.get(event) ?? []) l.cb({ event, id: l.id, payload });
}

const pairs = [
  {
    pair: { id: 'screenshots', name: 'Screenshots', source: '~/Pictures/Screenshots', dest: 'gdrive:Screenshots-backup', excludes: [], intervalMin: 15, maxDelete: 200, keepDays: 30, transfers: 4, requireGlob: null, extraLock: null, enabled: true },
    status: 'syncing',
    progress: { bytes: 134e6, totalBytes: 861e6, speed: 4.2e6, eta: 160, transfers: 312, totalTransfers: 2010, checks: 0, totalChecks: 0, deletes: 0, errors: 0, elapsedTime: 31, transferring: [{ name: 'Screenshot from 2026-12-15 10-48-39.png', percentage: 64, size: 491520, bytes: 0, speed: 0 }, { name: 'Screenshot from 2026-12-15 10-29-49.png', percentage: 21, size: 142336, bytes: 0, speed: 0 }] },
    lastSync: { kind: 'sync', trigger: 'schedule', started: iso(110 * min), finished: iso(90 * min), result: 'ok', message: '', files: 2010, bytes: 861e6, checks: 0, deletes: 0, errors: 0, version: null, target: null },
    lastRestore: null,
    nextRun: null,
    recent: ['INFO: Screenshot from 2026-12-15 10-48-39.png: Copied (new)'],
  },
  {
    pair: { id: 'pego', name: 'Pego', source: '~/Pego', dest: 'gdrive:Pego-backup', excludes: ['/downloads/**', '*.tmp', '*~'], intervalMin: 15, maxDelete: 200, keepDays: 30, transfers: 4, requireGlob: '*/project.json', extraLock: '~/.local/state/pego-backup/lock', enabled: true },
    status: 'idle',
    progress: null,
    lastSync: { kind: 'sync', trigger: 'schedule', started: iso(4 * min), finished: iso(4 * min - 9000), result: 'ok', message: '', files: 0, bytes: 0, checks: 946, deletes: 0, errors: 0, version: null, target: null },
    lastRestore: { kind: 'restore', trigger: 'manual', started: iso(20 * min), finished: iso(19 * min), result: 'ok', message: '', files: 2, bytes: 12345, checks: 0, deletes: 0, errors: 0, version: '2026-12-15_1058', target: '/home/user/driftsync-restore/pego/2026-12-15_1058' },
    nextRun: new Date(now + 11 * min).toISOString(),
    recent: [],
  },
  {
    pair: { id: 'docs', name: 'Documents (sample)', source: '/media/data/Documents', dest: 'gdrive-work:Documents-backup', excludes: [], intervalMin: 60, maxDelete: 200, keepDays: 30, transfers: 4, requireGlob: null, extraLock: null, enabled: true },
    status: 'failed',
    progress: null,
    lastSync: { kind: 'sync', trigger: 'schedule', started: iso(30 * min), finished: iso(30 * min), result: 'failed', message: 'Refused: /media/data/Documents does not exist', files: 0, bytes: 0, checks: 0, deletes: 0, errors: 0, version: null, target: null },
    lastRestore: null,
    nextRun: new Date(now + 30 * min).toISOString(),
    recent: ['Refused: /media/data/Documents does not exist'],
  },
];

const accounts = [
  { remote: 'gdrive', name: 'Personal', scope: 'drive.file', client: 'own', pairs: ['Screenshots', 'Pego'] },
  { remote: 'gdrive-work', name: 'Work (sample)', scope: 'drive', client: 'own', pairs: ['Documents (sample)'] },
];

const handlers = {
  list_pairs: () => pairs,
  get_autostart: () => true,
  set_autostart: ({ enabled }) => enabled,
  list_accounts: () => accounts,
  account_about: ({ remote }) =>
    new Promise((ok, fail) =>
      setTimeout(() => (remote === 'gdrive-work' ? fail('expired: invalid_grant') : ok({ total: 107374182400, used: 41017958400, free: 66356224000 })), 700),
    ),
  list_versions: () => ['2026-12-15_1058', '2026-12-15_0900', '2026-12-15_0845', '2026-12-14_2336'],
  read_log: () => '2026-12-15 11:13:00 sync start (schedule)\n2026-12-15 11:13:08 INFO: There was nothing to transfer\n2026-12-15 11:13:08 sync done',
  log_file: () => '/home/user/.local/state/driftsync/pego.log',
  add_account: ({ account }) => {
    setTimeout(() => emit('account-auth', { remote: account.remote, url: 'http://127.0.0.1:53682/auth?state=mock' }), 600);
    setTimeout(() => emit('account-done', { remote: account.remote, ok: true, message: '' }), 4000);
  },
  reconnect_account: ({ remote }) => {
    setTimeout(() => emit('account-auth', { remote, url: 'http://127.0.0.1:53682/auth?state=mock' }), 600);
  },
  'plugin:event|listen': ({ event, handler }) => {
    const id = nextId++;
    const list = listeners.get(event) ?? [];
    list.push({ id, cb: callbacks.get(handler) });
    listeners.set(event, list);
    return id;
  },
  'plugin:event|unlisten': () => null,
  'plugin:window|is_maximized': () => false,
};

window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
  transformCallback(cb) {
    const id = nextId++;
    callbacks.set(id, cb);
    return id;
  },
  async invoke(cmd, args = {}) {
    const h = handlers[cmd];
    console.debug('[mock invoke]', cmd, args);
    if (!h) return null;
    return h(args);
  },
};

// Screenshot helpers (dev only): ?theme=light|dark, ?tab=accounts, ?open=wizard|edit|versions
const params = new URLSearchParams(location.search);
const theme = params.get('theme');
if (theme === 'light' || theme === 'dark') localStorage.setItem('theme', theme);
const clickWhenReady = (selector, index = 0) => {
  const t = setInterval(() => {
    const el = document.querySelectorAll(selector)[index];
    if (el) {
      clearInterval(t);
      el.click();
    }
  }, 100);
};
if (params.get('tab') === 'accounts') clickWhenReady('.tab', 1);
if (params.get('open') === 'wizard') setTimeout(() => clickWhenReady('.header-tools .btn-primary'), 400);
if (params.get('open') === 'edit') clickWhenReady('.card-actions .btn-icon', 1);
if (params.get('open') === 'versions') clickWhenReady('.foot-actions .btn-ghost', 2);
