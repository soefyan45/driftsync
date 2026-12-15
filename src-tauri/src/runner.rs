//! Runs rclone: one-way sync with dated backup-dir, version pruning, restore.
//! Safety rules mirror ~/.local/bin/pego-backup.
use chrono::{DateTime, Duration, Local};
use serde::Deserialize;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};
use tauri::{AppHandle, Manager};

use crate::{
    config::Pair,
    paths,
    state::{self, Progress, RunRecord, Shared, Status},
};

const LOG_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// `gdrive:` + `current` -> `gdrive:current`, `gdrive:X` + `current` -> `gdrive:X/current`.
pub fn join_remote(base: &str, sub: &str) -> String {
    if base.ends_with(':') || base.ends_with('/') {
        format!("{base}{sub}")
    } else {
        format!("{base}/{sub}")
    }
}

/// `YYYY-MM-DD_HHMM`
pub fn is_version_name(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 15
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'_',
            _ => c.is_ascii_digit(),
        })
}

// ---------------------------------------------------------------- run log

/// Per-pair log file: ~/.local/state/driftsync/<id>.log
pub fn log_path(id: &str) -> PathBuf {
    paths::state_dir().join(format!("{id}.log"))
}

struct RunLog {
    file: Option<File>,
}

impl RunLog {
    fn open(id: &str) -> Self {
        let path = log_path(id);
        let _ = fs::create_dir_all(paths::state_dir());
        if fs::metadata(&path).is_ok_and(|m| m.len() > LOG_MAX_BYTES) {
            let _ = fs::rename(&path, path.with_extension("log.1"));
        }
        Self { file: OpenOptions::new().create(true).append(true).open(&path).ok() }
    }

    fn line(&mut self, text: &str) {
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "{} {}", Local::now().format("%F %T"), text);
        }
    }
}

// ---------------------------------------------------------------- guards

/// Hold the pair's own lock plus its optional extra lock (flock, non-blocking,
/// compatible with `flock -n` in the old script). Released when the files drop.
fn acquire_locks(pair: &Pair) -> Result<Vec<File>, String> {
    let mut list = vec![paths::state_dir().join(format!("{}.lock", pair.id))];
    if let Some(extra) = &pair.extra_lock {
        list.push(paths::expand(extra));
    }
    let mut held = Vec::new();
    for p in list {
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&p)
            .map_err(|e| format!("tidak bisa membuka lock {}: {e}", p.display()))?;
        match f.try_lock() {
            Ok(()) => held.push(f),
            Err(TryLockError::WouldBlock) => {
                return Err(format!("proses lain sedang memegang {}", p.display()))
            }
            Err(TryLockError::Error(e)) => return Err(format!("lock {} gagal: {e}", p.display())),
        }
    }
    Ok(held)
}

/// Never mirror a missing or empty folder (unmounted disk, moved folder): that would
/// move every backed-up file into versions.
fn guard_source(pair: &Pair) -> Result<(), String> {
    let src = paths::expand(&pair.source);
    if !src.is_dir() {
        return Err(format!("{} tidak ada", src.display()));
    }
    match &pair.require_glob {
        Some(g) => {
            if !glob_exists(&src, g) {
                return Err(format!("{} tidak berisi {g}", src.display()));
            }
        }
        None => {
            let empty = fs::read_dir(&src).map(|mut r| r.next().is_none()).unwrap_or(true);
            if empty {
                return Err(format!("{} kosong", src.display()));
            }
        }
    }
    Ok(())
}

/// Shell-style glob (`*`, `?` per path segment; hidden names need an explicit dot).
fn glob_exists(base: &Path, pattern: &str) -> bool {
    let segs: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    walk(base, &segs)
}

fn walk(dir: &Path, segs: &[&str]) -> bool {
    let Some((first, rest)) = segs.split_first() else { return true };
    if !first.contains(['*', '?']) {
        let p = dir.join(first);
        return if rest.is_empty() { p.exists() } else { p.is_dir() && walk(&p, rest) };
    }
    let Ok(rd) = fs::read_dir(dir) else { return false };
    rd.flatten().any(|e| {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') && !first.starts_with('.') {
            return false;
        }
        if !wildcard(first.as_bytes(), name.as_bytes()) {
            return false;
        }
        let p = e.path();
        rest.is_empty() || (p.is_dir() && walk(&p, rest))
    })
}

fn wildcard(pat: &[u8], s: &[u8]) -> bool {
    let (mut p, mut i, mut star, mut mark) = (0, 0, None, 0);
    while i < s.len() {
        if p < pat.len() && (pat[p] == b'?' || pat[p] == s[i]) {
            p += 1;
            i += 1;
        } else if p < pat.len() && pat[p] == b'*' {
            star = Some(p);
            mark = i;
            p += 1;
        } else if let Some(sp) = star {
            p = sp + 1;
            mark += 1;
            i = mark;
        } else {
            return false;
        }
    }
    while p < pat.len() && pat[p] == b'*' {
        p += 1;
    }
    p == pat.len()
}

// ---------------------------------------------------------------- rclone process

#[derive(Deserialize)]
struct LogLine {
    #[serde(default)]
    level: String,
    #[serde(default)]
    msg: String,
    #[serde(default)]
    object: Option<String>,
    #[serde(default)]
    stats: Option<Progress>,
}

struct Outcome {
    ok: bool,
    message: String,
    stats: Progress,
}

/// Spawn rclone with JSON logging and 1s stats; stream progress into the pair's
/// runtime and the window, log lines into the pair's log file.
fn exec_rclone(app: &AppHandle, id: &str, args: &[String], log: &mut RunLog) -> Outcome {
    let shared = app.state::<Shared>();
    let mut cmd = Command::new(shared.rclone());
    cmd.args(args)
        .args(["--use-json-log", "--stats", "1s", "--stats-log-level", "NOTICE", "--log-level", "INFO"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Outcome {
                ok: false,
                message: format!("rclone tidak bisa dijalankan: {e}"),
                stats: Progress::default(),
            }
        }
    };
    let stderr = child.stderr.take().expect("stderr piped");
    shared.children.lock().unwrap().insert(id.to_string(), child);

    let mut last_error: Option<String> = None;
    let mut stats = Progress::default();
    let mut last_emit = Instant::now();
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
        match serde_json::from_str::<LogLine>(&line) {
            Ok(l) => {
                if let Some(s) = l.stats {
                    stats = s.clone();
                    shared.set_progress(id, s);
                    last_emit = Instant::now();
                    state::emit(app);
                    continue;
                }
                let text = match &l.object {
                    Some(o) if !o.is_empty() => format!("{}: {o}: {}", l.level.to_uppercase(), l.msg.trim()),
                    _ => format!("{}: {}", l.level.to_uppercase(), l.msg.trim()),
                };
                log.line(&text);
                if matches!(l.level.as_str(), "error" | "critical" | "fatal") {
                    last_error = Some(text.clone());
                }
                shared.push_recent(id, text);
            }
            Err(_) => {
                let text = line.trim().to_string();
                if text.is_empty() {
                    continue;
                }
                log.line(&text);
                shared.push_recent(id, text);
            }
        }
        // Log-only stretches (e.g. listing) still refresh the window now and then.
        if last_emit.elapsed().as_secs() >= 2 {
            last_emit = Instant::now();
            state::emit(app);
        }
    }

    let child = shared.children.lock().unwrap().remove(id);
    let status = child.map(|mut c| c.wait());
    let stopped = shared.stopping.lock().unwrap().remove(id);
    match status {
        Some(Ok(s)) if s.success() => Outcome { ok: true, message: String::new(), stats },
        Some(Ok(s)) => Outcome {
            ok: false,
            message: if stopped {
                "dihentikan".into()
            } else {
                last_error.unwrap_or_else(|| format!("rclone keluar dengan {s}"))
            },
            stats,
        },
        Some(Err(e)) => Outcome { ok: false, message: e.to_string(), stats },
        None => Outcome { ok: false, message: "proses rclone hilang".into(), stats },
    }
}

fn record(kind: &str, trigger: &str, started: DateTime<Local>, result: &str, message: String, s: &Progress) -> RunRecord {
    RunRecord {
        kind: kind.into(),
        trigger: trigger.into(),
        started,
        finished: Local::now(),
        result: result.into(),
        message,
        files: s.transfers,
        bytes: s.bytes,
        checks: s.checks,
        deletes: s.deletes,
        errors: s.errors,
        version: None,
        target: None,
    }
}

fn finish(app: &AppHandle, pair: &Pair, rec: RunRecord) {
    app.state::<Shared>().finish(pair, rec);
    state::emit(app);
}

// ---------------------------------------------------------------- sync

pub fn start_sync(app: &AppHandle, id: &str, trigger: &'static str) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let pair = shared.pair(id).ok_or("pasangan tidak ditemukan")?;
    if !shared.try_begin(id, Status::Syncing) {
        return Err("sedang berjalan".into());
    }
    state::emit(app);
    let app = app.clone();
    std::thread::spawn(move || run_sync(&app, pair, trigger));
    Ok(())
}

fn run_sync(app: &AppHandle, pair: Pair, trigger: &str) {
    let started = Local::now();
    let stamp = started.format("%Y-%m-%d_%H%M").to_string();
    let mut log = RunLog::open(&pair.id);
    let none = Progress::default();

    let _locks = match acquire_locks(&pair) {
        Ok(l) => l,
        Err(msg) => {
            log.line(&format!("skip: {msg}"));
            app.state::<Shared>().push_recent(&pair.id, format!("Dilewati: {msg}"));
            finish(app, &pair, record("sync", trigger, started, "skipped", msg, &none));
            return;
        }
    };
    if let Err(msg) = guard_source(&pair) {
        log.line(&format!("refuse: {msg}"));
        app.state::<Shared>().push_recent(&pair.id, format!("Ditolak: {msg}"));
        finish(app, &pair, record("sync", trigger, started, "failed", format!("Ditolak: {msg}"), &none));
        return;
    }

    log.line(&format!("sync start ({trigger}) -> versions/{stamp}"));
    let mut args: Vec<String> = vec![
        "sync".into(),
        paths::expand(&pair.source).to_string_lossy().into_owned(),
        join_remote(&pair.dest, "current"),
        "--backup-dir".into(),
        join_remote(&pair.dest, &format!("versions/{stamp}")),
    ];
    for ex in &pair.excludes {
        args.push("--exclude".into());
        args.push(ex.clone());
    }
    args.extend([
        "--max-delete".into(),
        pair.max_delete.to_string(),
        "--transfers".into(),
        pair.transfers.to_string(),
    ]);
    let out = exec_rclone(app, &pair.id, &args, &mut log);
    if !out.ok {
        log.line(&format!("sync failed: {}", out.message));
        let mut rec = record("sync", trigger, started, "failed", out.message, &out.stats);
        rec.version = Some(stamp);
        finish(app, &pair, rec);
        return;
    }
    log.line("sync done");

    let mut message = String::new();
    match prune(app, &pair, &mut log) {
        Ok(n) if n > 0 => message = format!("{n} versi lama dihapus"),
        Ok(_) => {}
        Err(e) => {
            log.line(&format!("prune failed: {e}"));
            message = format!("Prune gagal: {e}");
        }
    }
    let mut rec = record("sync", trigger, started, "ok", message, &out.stats);
    rec.version = Some(stamp);
    finish(app, &pair, rec);
}

/// Purge version folders older than keep_days, by the date in their name.
fn prune(app: &AppHandle, pair: &Pair, log: &mut RunLog) -> Result<usize, String> {
    if pair.keep_days == 0 {
        return Ok(0);
    }
    let rclone = app.state::<Shared>().rclone();
    let versions = join_remote(&pair.dest, "versions");
    let out = Command::new(&rclone)
        .args(["lsf", "--dirs-only", &versions])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        // The versions folder does not exist until a file first changes or disappears.
        return Ok(0);
    }
    let cutoff = (Local::now().date_naive() - Duration::days(pair.keep_days as i64))
        .format("%Y-%m-%d")
        .to_string();
    let mut n = 0;
    for dir in String::from_utf8_lossy(&out.stdout).lines() {
        let name = dir.trim_end_matches('/');
        if is_version_name(name) && name[..10] < *cutoff {
            let target = join_remote(&versions, name);
            let st = Command::new(&rclone)
                .args(["purge", &target])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| e.to_string())?;
            if st.success() {
                log.line(&format!("pruned versions/{name}"));
                n += 1;
            } else {
                return Err(format!("purge versions/{name} gagal ({st})"));
            }
        }
    }
    Ok(n)
}

// ---------------------------------------------------------------- versions & restore

/// Dated version folders on the remote, newest first.
pub fn list_versions(app: &AppHandle, id: &str) -> Result<Vec<String>, String> {
    let shared = app.state::<Shared>();
    let pair = shared.pair(id).ok_or("pasangan tidak ditemukan")?;
    let out = Command::new(shared.rclone())
        .args(["lsf", "--dirs-only", &join_remote(&pair.dest, "versions")])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("rclone tidak bisa dijalankan: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("directory not found") {
            return Ok(Vec::new());
        }
        return Err(err.lines().last().unwrap_or("rclone lsf gagal").to_string());
    }
    let mut v: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim_end_matches('/').to_string())
        .filter(|n| is_version_name(n))
        .collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    Ok(v)
}

/// Copy a version folder (or `current`) to ~/driftsync-restore/<id>/<version>.
/// Never writes into the source folder.
pub fn start_restore(app: &AppHandle, id: &str, version: &str) -> Result<String, String> {
    if version != "current" && !is_version_name(version) {
        return Err("nama versi tidak valid".into());
    }
    let shared = app.state::<Shared>();
    let pair = shared.pair(id).ok_or("pasangan tidak ditemukan")?;
    let folder = if version == "current" {
        format!("current_{}", Local::now().format("%Y-%m-%d_%H%M"))
    } else {
        version.to_string()
    };
    let target = paths::restore_root().join(&pair.id).join(folder);
    if !shared.try_begin(id, Status::Restoring) {
        return Err("sedang berjalan".into());
    }
    state::emit(app);
    let (app, version, t) = (app.clone(), version.to_string(), target.clone());
    std::thread::spawn(move || run_restore(&app, pair, version, t));
    Ok(target.to_string_lossy().into_owned())
}

fn run_restore(app: &AppHandle, pair: Pair, version: String, target: PathBuf) {
    let started = Local::now();
    let mut log = RunLog::open(&pair.id);
    log.line(&format!("restore {version} -> {}", target.display()));
    let src = if version == "current" {
        join_remote(&pair.dest, "current")
    } else {
        join_remote(&pair.dest, &format!("versions/{version}"))
    };
    let args = vec![
        "copy".into(),
        src,
        target.to_string_lossy().into_owned(),
        "--transfers".into(),
        pair.transfers.to_string(),
    ];
    let out = exec_rclone(app, &pair.id, &args, &mut log);
    let (result, message) = if out.ok {
        log.line("restore done");
        let _ = open_path(&target);
        ("ok", String::new())
    } else {
        log.line(&format!("restore failed: {}", out.message));
        ("failed", out.message)
    };
    let mut rec = record("restore", "manual", started, result, message, &out.stats);
    rec.version = Some(version);
    rec.target = Some(target.to_string_lossy().into_owned());
    finish(app, &pair, rec);
}

// ---------------------------------------------------------------- misc

pub fn stop(app: &AppHandle, id: &str) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut children = shared.children.lock().unwrap();
    let child = children.get_mut(id).ok_or("tidak ada proses yang berjalan")?;
    shared.stopping.lock().unwrap().insert(id.to_string());
    child.kill().map_err(|e| e.to_string())
}

/// Kill every running rclone (on Quit). An interrupted sync is safe: rclone
/// deletes only after transfers, and the next run picks up where it stopped.
pub fn stop_all(app: &AppHandle) {
    let shared = app.state::<Shared>();
    for (_, c) in shared.children.lock().unwrap().iter_mut() {
        let _ = c.kill();
    }
}

pub fn open_path(p: &Path) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(p)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn list_remotes(app: &AppHandle) -> Vec<String> {
    let rclone = app.state::<Shared>().rclone();
    Command::new(rclone)
        .arg("listremotes")
        .stdin(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// Last `n` lines of the pair's log file.
pub fn tail_log(id: &str, n: usize) -> String {
    let text = fs::read_to_string(log_path(id)).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_names() {
        assert!(is_version_name("2026-12-14_2315"));
        assert!(!is_version_name("2026-12-14"));
        assert!(!is_version_name("../etc/passwd!!"));
    }

    #[test]
    fn remote_join() {
        assert_eq!(join_remote("gdrive:", "current"), "gdrive:current");
        assert_eq!(join_remote("gdrive:Pego-backup", "current"), "gdrive:Pego-backup/current");
    }

    #[test]
    fn wildcards() {
        assert!(wildcard(b"*", b"abc"));
        assert!(wildcard(b"project.json", b"project.json"));
        assert!(wildcard(b"*.json", b"a.json"));
        assert!(!wildcard(b"*.json", b"a.jsonx"));
        assert!(wildcard(b"a?c", b"abc"));
    }

    #[test]
    fn glob_on_disk() {
        let base = std::env::temp_dir().join(format!("driftsync-glob-{}", std::process::id()));
        fs::create_dir_all(base.join("proj1")).unwrap();
        assert!(!glob_exists(&base, "*/project.json"));
        fs::write(base.join("proj1/project.json"), "{}").unwrap();
        assert!(glob_exists(&base, "*/project.json"));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn guard_refuses_missing_empty_and_unmatched() {
        let base = std::env::temp_dir().join(format!("driftsync-guard-{}", std::process::id()));
        let pair = |glob: Option<&str>| Pair {
            source: base.to_string_lossy().into_owned(),
            require_glob: glob.map(str::to_string),
            ..Pair::default()
        };
        assert!(guard_source(&pair(None)).is_err(), "missing source");
        fs::create_dir_all(&base).unwrap();
        assert!(guard_source(&pair(None)).is_err(), "empty source");
        fs::write(base.join("x.txt"), "x").unwrap();
        assert!(guard_source(&pair(None)).is_ok());
        assert!(guard_source(&pair(Some("*/project.json"))).is_err(), "no project");
        fs::create_dir_all(base.join("p")).unwrap();
        fs::write(base.join("p/project.json"), "{}").unwrap();
        assert!(guard_source(&pair(Some("*/project.json"))).is_ok());
        fs::remove_dir_all(&base).unwrap();
    }
}
