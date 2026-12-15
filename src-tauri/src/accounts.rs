//! Google Drive accounts = rclone remotes of type `drive`.
//!
//! driftsync never reads or stores credentials. Adding an account runs
//! `rclone config create` (or `config copy` + `config update` to reuse a client), which
//! opens Google's sign-in in the browser and writes the token into rclone.conf. Only
//! display metadata (label, scope, client kind) is kept in driftsync's own config.
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    config::{self, Account},
    state::Shared,
};

/// Port of rclone's local OAuth redirect server.
const AUTH_PREFIX: &str = "http://127.0.0.1:53682/";
const CLOUD_CONSOLE: &str = "https://console.cloud.google.com/";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub remote: String,
    pub name: String,
    pub scope: String,
    pub client: String,
    /// Names of the pairs that back up to this remote.
    pub pairs: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub total: Option<u64>,
    pub used: Option<u64>,
    pub free: Option<u64>,
}

/// What the add-account wizard sends.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    pub name: String,
    pub remote: String,
    /// `drive.file` or `drive`
    pub scope: String,
    /// `own`, `shared` or `reuse`
    pub mode: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub reuse_from: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthUrl {
    remote: String,
    url: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthDone {
    remote: String,
    ok: bool,
    message: String,
}

/// `gdrive:Pego-backup` -> `gdrive`; a local path has no remote.
pub fn remote_of(dest: &str) -> Option<&str> {
    let (remote, _) = dest.split_once(':')?;
    (!remote.is_empty() && !remote.contains('/')).then_some(remote)
}

fn rclone(app: &AppHandle) -> String {
    app.state::<Shared>().rclone()
}

/// Remote names of type drive, from `rclone listremotes --long`.
fn drive_remotes(app: &AppHandle) -> Result<Vec<String>, String> {
    let out = Command::new(rclone(app))
        .args(["listremotes", "--long"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot start rclone: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?.strip_suffix(':')?;
            (it.next()? == "drive").then(|| name.to_string())
        })
        .collect())
}

pub fn list(app: &AppHandle) -> Result<Vec<AccountView>, String> {
    let remotes = drive_remotes(app)?;
    let cfg = app.state::<Shared>().config.lock().unwrap().clone();
    Ok(remotes
        .into_iter()
        .map(|remote| {
            let meta = cfg.accounts.iter().find(|a| a.remote == remote).cloned().unwrap_or_default();
            let pairs = cfg
                .pairs
                .iter()
                .filter(|p| remote_of(&p.dest) == Some(remote.as_str()))
                .map(|p| p.name.clone())
                .collect();
            AccountView {
                name: if meta.name.is_empty() { remote.clone() } else { meta.name },
                scope: meta.scope,
                client: meta.client,
                remote,
                pairs,
            }
        })
        .collect())
}

/// Storage use. An error starting with `expired:` means the sign-in no longer works.
pub fn about(app: &AppHandle, remote: &str) -> Result<About, String> {
    check_remote_name(remote)?;
    let out = Command::new(rclone(app))
        .args([
            "about",
            &format!("{remote}:"),
            "--json",
            "--contimeout",
            "15s",
            "--timeout",
            "30s",
            "--retries",
            "1",
            "--low-level-retries",
            "2",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot start rclone: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("rclone about failed").trim();
        let lower = err.to_lowercase();
        let expired = ["invalid_grant", "token expired", "unauthorized", "invalid_client", "empty token"]
            .iter()
            .any(|k| lower.contains(k));
        return Err(if expired { format!("expired: {line}") } else { line.to_string() });
    }
    #[derive(Deserialize)]
    struct Raw {
        total: Option<u64>,
        used: Option<u64>,
        free: Option<u64>,
    }
    let raw: Raw = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(About { total: raw.total, used: raw.used, free: raw.free })
}

fn check_remote_name(remote: &str) -> Result<(), String> {
    let ok = !remote.is_empty()
        && remote.len() <= 40
        && remote.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err("Remote name may use letters, digits, - and _ (max 40)".into())
    }
}

fn save_meta(app: &AppHandle, meta: Account) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut cfg = shared.config.lock().unwrap();
    let mut next = cfg.clone();
    match next.accounts.iter_mut().find(|a| a.remote == meta.remote) {
        Some(a) => *a = meta,
        None => next.accounts.push(meta),
    }
    config::save(&next)?;
    *cfg = next;
    Ok(())
}

pub fn rename(app: &AppHandle, remote: &str, name: &str) -> Result<(), String> {
    check_remote_name(remote)?;
    let mut meta = app
        .state::<Shared>()
        .config
        .lock()
        .unwrap()
        .accounts
        .iter()
        .find(|a| a.remote == remote)
        .cloned()
        .unwrap_or(Account { remote: remote.to_string(), ..Account::default() });
    meta.name = name.trim().to_string();
    save_meta(app, meta)
}

/// Delete the remote from rclone.conf. Refused while a pair still uses it.
pub fn remove(app: &AppHandle, remote: &str) -> Result<(), String> {
    check_remote_name(remote)?;
    let shared = app.state::<Shared>();
    let users: Vec<String> = shared
        .config
        .lock()
        .unwrap()
        .pairs
        .iter()
        .filter(|p| remote_of(&p.dest) == Some(remote))
        .map(|p| p.name.clone())
        .collect();
    if !users.is_empty() {
        return Err(format!("Still used by: {}. Change or delete those pairs first.", users.join(", ")));
    }
    let st = Command::new(rclone(app))
        .args(["config", "delete", remote])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() {
        return Err(format!("rclone config delete failed ({st})"));
    }
    let mut cfg = shared.config.lock().unwrap();
    let mut next = cfg.clone();
    next.accounts.retain(|a| a.remote != remote);
    config::save(&next)?;
    *cfg = next;
    Ok(())
}

// ---------------------------------------------------------------- sign-in flows

enum Flow {
    /// New remote; delete it again if sign-in does not finish.
    Create(Account),
    /// Existing remote, new token.
    Reconnect,
}

/// Add an account: create the remote (own or shared client) or copy an existing one
/// (reuse its client), then sign in in the browser. Progress comes as events:
/// `account-auth` {remote, url} and `account-done` {remote, ok, message}.
pub fn start_add(app: &AppHandle, req: NewAccount) -> Result<(), String> {
    check_remote_name(&req.remote)?;
    if req.scope != "drive.file" && req.scope != "drive" {
        return Err("Unknown access scope".into());
    }
    let existing = drive_remotes(app)?;
    let all = Command::new(rclone(app)).arg("listremotes").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if String::from_utf8_lossy(&all.stdout).lines().any(|l| l.trim_end_matches(':') == req.remote) {
        return Err(format!("A remote named {} already exists", req.remote));
    }
    let scope = format!("scope={}", req.scope);
    let (args, client): (Vec<String>, &str) = match req.mode.as_str() {
        "own" => {
            let id = req.client_id.as_deref().unwrap_or("").trim().to_string();
            let secret = req.client_secret.as_deref().unwrap_or("").trim().to_string();
            if id.is_empty() || secret.is_empty() {
                return Err("Client ID and client secret are required".into());
            }
            (
                vec![
                    "config".into(),
                    "create".into(),
                    req.remote.clone(),
                    "drive".into(),
                    scope,
                    format!("client_id={id}"),
                    format!("client_secret={secret}"),
                ],
                "own",
            )
        }
        "shared" => (vec!["config".into(), "create".into(), req.remote.clone(), "drive".into(), scope], "shared"),
        "reuse" => {
            let from = req.reuse_from.as_deref().unwrap_or("");
            if !existing.iter().any(|r| r == from) {
                return Err("Pick an account to reuse".into());
            }
            // rclone copies the client id/secret itself; driftsync never sees them.
            let st = Command::new(rclone(app))
                .args(["config", "copy", from, &req.remote])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| e.to_string())?;
            if !st.success() {
                return Err(format!("rclone config copy failed ({st})"));
            }
            // Updating the scope re-runs the OAuth flow, so the copy gets its own token.
            (vec!["config".into(), "update".into(), req.remote.clone(), scope], "reused")
        }
        _ => return Err("Unknown client option".into()),
    };
    let meta = Account { remote: req.remote.clone(), name: req.name.trim().to_string(), scope: req.scope.clone(), client: client.into() };
    spawn_auth(app, req.remote, args, None, Flow::Create(meta))
}

/// Sign in again for an existing remote (expired or revoked token).
pub fn start_reconnect(app: &AppHandle, remote: &str) -> Result<(), String> {
    check_remote_name(remote)?;
    if !drive_remotes(app)?.iter().any(|r| r == remote) {
        return Err("No such Google Drive remote".into());
    }
    // `config reconnect` asks its questions on stdin; empty lines take the defaults
    // (use the browser, no shared drive).
    let args = vec!["config".into(), "reconnect".into(), format!("{remote}:")];
    spawn_auth(app, remote.to_string(), args, Some("\n\n\n\n\n\n"), Flow::Reconnect)
}

pub fn cancel(app: &AppHandle) {
    if let Some((_, child)) = app.state::<Shared>().auth.lock().unwrap().as_mut() {
        let _ = child.kill();
    }
}

fn spawn_auth(app: &AppHandle, remote: String, args: Vec<String>, stdin: Option<&str>, flow: Flow) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut slot = shared.auth.lock().unwrap();
    if slot.is_some() {
        cleanup_failed(app, &remote, &flow);
        return Err("Another sign-in is still open".into());
    }
    let mut child: Child = match Command::new(rclone(app))
        .args(&args)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            cleanup_failed(app, &remote, &flow);
            return Err(format!("cannot start rclone: {e}"));
        }
    };
    if let (Some(text), Some(mut w)) = (stdin, child.stdin.take()) {
        let _ = w.write_all(text.as_bytes());
    }
    // stdout carries the final config dump (with the token): scan it for the sign-in
    // link only and drop everything else. stderr: link and error lines.
    let out = child.stdout.take().expect("piped");
    let err = child.stderr.take().expect("piped");
    *slot = Some((remote.clone(), child));
    drop(slot);

    let (a1, r1) = (app.clone(), remote.clone());
    let t_out = thread::spawn(move || scan(&a1, &r1, out, false));
    let (a2, r2) = (app.clone(), remote.clone());
    let t_err = thread::spawn(move || scan(&a2, &r2, err, true));

    let app = app.clone();
    thread::spawn(move || {
        let _ = t_out.join();
        let last_error = t_err.join().ok().flatten();
        let shared = app.state::<Shared>();
        let status = loop {
            let mut slot = shared.auth.lock().unwrap();
            let Some((_, child)) = slot.as_mut() else { break None };
            match child.try_wait() {
                Ok(Some(st)) => {
                    *slot = None;
                    break Some(st);
                }
                Ok(None) => {}
                Err(_) => {
                    *slot = None;
                    break None;
                }
            }
            drop(slot);
            thread::sleep(Duration::from_millis(200));
        };
        let ok = status.is_some_and(|s| s.success());
        let message = if ok {
            match &flow {
                Flow::Create(meta) => save_meta(&app, meta.clone()).err().unwrap_or_default(),
                Flow::Reconnect => String::new(),
            }
        } else {
            cleanup_failed(&app, &remote, &flow);
            match status {
                Some(s) if s.code().is_none() => "Sign-in cancelled".to_string(),
                _ => last_error.unwrap_or_else(|| "Sign-in did not finish".to_string()),
            }
        };
        let _ = app.emit("account-done", AuthDone { remote, ok, message });
    });
    Ok(())
}

/// Read a stream line by line: emit the sign-in link once, return the last error line.
fn scan(app: &AppHandle, remote: &str, stream: impl Read, want_errors: bool) -> Option<String> {
    let mut last_error = None;
    let mut sent = false;
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        if !sent {
            if let Some(pos) = line.find(AUTH_PREFIX) {
                let url: String = line[pos..].chars().take_while(|c| !c.is_whitespace()).collect();
                let _ = app.emit("account-auth", AuthUrl { remote: remote.to_string(), url });
                sent = true;
            }
        }
        if want_errors {
            let l = line.trim();
            // Never keep anything that could carry the token JSON.
            if (l.contains("ERROR") || l.contains("Fatal") || l.contains("Failed")) && !l.contains('{') {
                last_error = Some(l.to_string());
            }
        }
    }
    last_error
}

fn cleanup_failed(app: &AppHandle, remote: &str, flow: &Flow) {
    if let Flow::Create(_) = flow {
        let _ = Command::new(rclone(app))
            .args(["config", "delete", remote])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Open the sign-in link again, or the Google Cloud Console. Nothing else.
pub fn open_url(url: &str) -> Result<(), String> {
    if !(url.starts_with(AUTH_PREFIX) || url.starts_with(CLOUD_CONSOLE)) {
        return Err("URL not allowed".into());
    }
    Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_names() {
        assert_eq!(remote_of("gdrive:Pego-backup"), Some("gdrive"));
        assert_eq!(remote_of("gdrive:"), Some("gdrive"));
        assert_eq!(remote_of("/tmp/dest"), None);
        assert!(check_remote_name("gdrive-work_2").is_ok());
        assert!(check_remote_name("bad name").is_err());
        assert!(check_remote_name("x:y").is_err());
    }
}
