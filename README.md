<p align="center"><img src="docs/logo.png" width="96" alt="driftsync logo"></p>

# driftsync

Desktop app (Rust + Tauri v2 + Svelte) that backs up local folders to Google Drive
(or any rclone remote) on a schedule, from the tray, with live progress.

| Backups (light) | Backups (dark) |
| --- | --- |
| ![Backups, light](docs/screenshots/backups-light.png) | ![Backups, dark](docs/screenshots/backups-dark.png) |
| **Google accounts** | **Add a Google account** |
| ![Google accounts](docs/screenshots/accounts.png) | ![Add account wizard](docs/screenshots/add-account.png) |
| **Versions & restore** | **Edit pair (dark)** |
| ![Versions](docs/screenshots/versions.png) | ![Edit pair](docs/screenshots/edit-pair-dark.png) |

<p align="center"><img src="docs/screenshots/phone-dark.png" width="260" alt="Narrow window"><br><sub>Narrow window, down to phone width</sub></p>

Screenshots use sample data (the dev-only mock backend, `src/dev-mock.js`).

## Install (Debian / Ubuntu / Zorin)

```bash
sudo apt install ./driftsync_0.1.2_amd64.deb
```

Needs an rclone remote for Google Drive (`rclone config`, or add one in the app's
Google accounts tab).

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
  `~/.local/state/driftsync/<id>.lock` and the optional `extraLock` (e.g. the lock file of
  another backup script, so the two never run at the same time).
- Progress comes from rclone's JSON `stats` lines (bytes, speed, ETA, files, errors).

**Restore** copies a version folder (or `current`) to
`~/driftsync-restore/<id>/<version>/` and opens it; the source folder is never written.

## Google accounts

Each Google account is an rclone remote of type `drive`; a pair's destination is
`<remote>:<folder>`. The Google accounts tab lists them (`rclone listremotes`), shows
storage (`rclone about`) and adds new ones:

- own OAuth client: `rclone config create <remote> drive scope=… client_id=… client_secret=…`
- rclone's shared client: the same without client id/secret (often rate limited)
- reuse a client: `rclone config copy <existing> <remote>` then
  `rclone config update <remote> scope=…`, which runs the sign-in for the new account
- sign in again: `rclone config reconnect <remote>:`

Sign-in always happens on Google's page in the browser (rclone's local redirect on
127.0.0.1:53682). Tokens and client secrets live only in rclone.conf; driftsync stores
just a label, the scope and the client kind. If the Google Cloud project's OAuth consent
screen is in Testing, Google expires the sign-in after 7 days: publish the app.

## Files

| Path | What |
| --- | --- |
| `~/.config/driftsync/config.json` | pairs and account labels (created empty on first run) |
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

## No credentials in git

Google tokens and OAuth client secrets live only in rclone.conf (outside the repo).
`.gitignore` excludes rclone.conf, `.env*`, key/certificate files, `*token*.json`,
`client_secret*.json` and similar. A pre-commit hook also blocks commits whose staged
files or added lines look like credentials (Google client secrets and tokens, private
keys, GitHub tokens, long `secret=` values). It reports the file and pattern, never the
value. Enable it once per clone:

```bash
./scripts/git-hooks/install.sh
```

## License

MIT, see [LICENSE](LICENSE). Icons from [Lucide](https://lucide.dev) (ISC).
