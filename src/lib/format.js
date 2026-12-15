const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

export function bytes(n) {
  if (!n || n < 0) return '0 B';
  let i = 0;
  while (n >= 1024 && i < UNITS.length - 1) {
    n /= 1024;
    i++;
  }
  return `${n.toFixed(n >= 100 || i === 0 ? 0 : 1)} ${UNITS[i]}`;
}

export function duration(sec) {
  if (sec == null || !isFinite(sec)) return '–';
  sec = Math.max(0, Math.round(sec));
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  if (h) return `${h}h ${m}m`;
  if (m) return `${m}m ${s}s`;
  return `${s}s`;
}

const timeFmt = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });
const dateTimeFmt = new Intl.DateTimeFormat('en-GB', {
  day: 'numeric',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
});

function dayDiff(d) {
  const a = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const now = new Date();
  const b = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  return Math.round((b - a) / 86400000);
}

/** "10:58", "Yesterday 21:40" or "14 Dec, 09:00". */
export function when(iso) {
  if (!iso) return '–';
  const d = new Date(iso);
  const diff = dayDiff(d);
  if (diff === 0) return timeFmt.format(d);
  if (diff === 1) return `Yesterday ${timeFmt.format(d)}`;
  return dateTimeFmt.format(d);
}

function versionDate(v) {
  const m = /^(\d{4})-(\d{2})-(\d{2})_(\d{2})(\d{2})$/.exec(v);
  return m ? new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]) : null;
}

/** Group label for a version stamp: "Today", "Yesterday" or "14 Dec 2026". */
export function versionDay(v) {
  const d = versionDate(v);
  if (!d) return '';
  const diff = dayDiff(d);
  if (diff === 0) return 'Today';
  if (diff === 1) return 'Yesterday';
  return new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium' }).format(d);
}

/** "2026-12-15_1058" -> "10:58" */
export function versionTime(v) {
  const d = versionDate(v);
  return d ? timeFmt.format(d) : v;
}

/** First letter for an account avatar. */
export function initial(name) {
  const m = /[A-Za-z0-9]/.exec(name ?? '');
  return m ? m[0].toUpperCase() : '?';
}

export function elapsed(startIso, endIso) {
  return duration((new Date(endIso) - new Date(startIso)) / 1000);
}

/** "2026-12-14_2315" -> "14 Dec 2026, 23:15" */
export function versionLabel(v) {
  const d = versionDate(v);
  if (!d) return v;
  return new Intl.DateTimeFormat('en-GB', { dateStyle: 'medium', timeStyle: 'short' }).format(d);
}

/** Progress percent: bytes when there is something to upload, otherwise the check pass. */
export function percent(p) {
  if (!p) return 0;
  if (p.totalBytes > 0) return Math.min(100, (p.bytes / p.totalBytes) * 100);
  if (p.totalChecks > 0) return Math.min(100, (p.checks / p.totalChecks) * 100);
  return 0;
}
