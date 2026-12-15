# driftsync

Desktop app (Rust + Tauri v2 + Svelte) that backs up local folders to Google Drive
(or any rclone remote) on a schedule, from the tray, with live progress.

Transfers are done by **rclone**; the app never touches Google credentials. rclone's
own config (`~/.config/rclone/rclone.conf`, e.g. remote `gdrive`) holds them.

## What a sync does

For each pair (`source` → `dest`):

```
rclone sync <source> <dest>/current \
  --backup-dir <dest>/versions/<YYYY-MM-DD_HHMM> \
  --exclude ... --max-delete <n> --transfers <n> \
  --use-json-log --stats 1s --stats-log-level NOTICE --log-level INFO
```

- One-way. Files replaced or deleted locally move to the dated `versions/` folder.
- Refuses to run when the source is missing or empty, or when `requireGlob`
  (e.g. `*/project.json`) matches nothing.
- After a successful sync, version folders older than `keepDays` are purged, judged by
  the date in their name (not file mtimes). `keepDays: 0` disables pruning.
- One run per pair: an in-app guard plus a flock on
  `~/.local/state/driftsync/<id>.lock` and the optional `extraLock` (the Pego pair holds
  `~/.local/state/pego-backup/lock`, so it never overlaps the old systemd timer).
- Progress comes from rclone's JSON `stats` lines (bytes, speed, ETA, files, errors).

**Restore** copies a version folder (or `current`) to
`~/driftsync-restore/<id>/<version>/` and opens it; the source folder is never written.

## Files

| Path | What |
| --- | --- |
| `~/.config/driftsync/config.json` | pairs (created on first run with `~/Pego` → `gdrive:Pego-backup`) |
| `~/.local/state/driftsync/state.json` | last sync / restore per pair |
| `~/.local/state/driftsync/<id>.log` | run log (rotated at 5 MB) |
| `~/.config/autostart/driftsync.desktop` | login autostart (toggle in the window) |

## Develop / build

Needs Rust, Bun, `cargo install tauri-cli` (v2), webkit2gtk-4.1, ayatana-appindicator.

```bash
bun install
cargo tauri dev            # dev window + vite
cargo tauri build          # release binary + .deb
./scripts/install-local.sh # ~/.local/bin + launcher/icons (dock icon), no sudo
```

Pairs added or edited in the window (`+ Add pair` / `Edit`) are saved to the config and
scheduled right away; no restart needed. Do not edit `config.json` while the app runs (it
keeps the config in memory and would overwrite the file on the next save).

While a pair runs, its card, a strip under the header and the first line of the tray
menu show its progress.

`--hidden` starts in the tray without showing the window (used by autostart).
Closing the window keeps the app running; quit from the tray menu. On Linux the tray
icon opens its menu on click (AppIndicator), so the window is opened from "Open driftsync".
