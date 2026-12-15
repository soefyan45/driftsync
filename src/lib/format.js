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
  if (h) return `${h} jam ${m} mnt`;
  if (m) return `${m} mnt ${s} dtk`;
  return `${s} dtk`;
}

const timeFmt = new Intl.DateTimeFormat('id-ID', { hour: '2-digit', minute: '2-digit' });
const dateTimeFmt = new Intl.DateTimeFormat('id-ID', {
  day: 'numeric',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
});

export function when(iso) {
  if (!iso) return '–';
  const d = new Date(iso);
  const today = new Date();
  return d.toDateString() === today.toDateString() ? timeFmt.format(d) : dateTimeFmt.format(d);
}

export function elapsed(startIso, endIso) {
  return duration((new Date(endIso) - new Date(startIso)) / 1000);
}

/** "2026-12-14_2315" -> "14 Des 2026, 23.15" */
export function versionLabel(v) {
  const m = /^(\d{4})-(\d{2})-(\d{2})_(\d{2})(\d{2})$/.exec(v);
  if (!m) return v;
  const d = new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]);
  return new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeStyle: 'short' }).format(d);
}

/** Progress percent: bytes when there is something to upload, otherwise the check pass. */
export function percent(p) {
  if (!p) return 0;
  if (p.totalBytes > 0) return Math.min(100, (p.bytes / p.totalBytes) * 100);
  if (p.totalChecks > 0) return Math.min(100, (p.checks / p.totalChecks) * 100);
  return 0;
}
