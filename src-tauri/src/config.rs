//! Sync pairs, stored in ~/.config/driftsync/config.json.
use serde::{Deserialize, Serialize};
use std::fs;

use crate::paths;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pair {
    pub id: String,
    pub name: String,
    /// Local folder; `~` is expanded at run time.
    pub source: String,
    /// rclone destination root, e.g. `gdrive:Pego-backup`. Files go to `<dest>/current`,
    /// replaced/deleted files to `<dest>/versions/<YYYY-MM-DD_HHMM>`.
    pub dest: String,
    pub excludes: Vec<String>,
    pub interval_min: u64,
    pub max_delete: u32,
    /// Version folders older than this many days (by the date in their name) are purged.
    /// 0 disables pruning.
    pub keep_days: u32,
    pub transfers: u32,
    /// Refuse to sync unless this glob (relative to the source) matches something,
    /// e.g. `*/project.json`. Without it the source only has to be non-empty.
    pub require_glob: Option<String>,
    /// Extra flock file held during a sync, e.g. the old script's lock, so the
    /// app and the systemd timer never run at the same time.
    pub extra_lock: Option<String>,
    pub enabled: bool,
}

impl Default for Pair {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            source: String::new(),
            dest: String::new(),
            excludes: Vec::new(),
            interval_min: 15,
            max_delete: 200,
            keep_days: 30,
            transfers: 4,
            require_glob: None,
            extra_lock: None,
            enabled: true,
        }
    }
}

/// Display metadata for a Google Drive rclone remote. Never holds credentials:
/// client id/secret and tokens live only in rclone.conf.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    /// rclone remote name, e.g. `gdrive`.
    pub remote: String,
    /// Label shown in the UI (often the Google address).
    pub name: String,
    /// `drive.file` or `drive`; empty when unknown (remote made outside the app).
    pub scope: String,
    /// `own`, `shared` or `reused`; empty when unknown.
    pub client: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    /// rclone binary (looked up in PATH unless absolute).
    pub rclone: String,
    pub pairs: Vec<Pair>,
    pub accounts: Vec<Account>,
}

impl Default for Config {
    fn default() -> Self {
        Self { rclone: "rclone".into(), pairs: Vec::new(), accounts: Vec::new() }
    }
}

/// First run: the pair that mirrors ~/.local/bin/pego-backup.
fn initial() -> Config {
    Config {
        pairs: vec![Pair {
            id: "pego".into(),
            name: "Pego".into(),
            source: "~/Pego".into(),
            dest: "gdrive:Pego-backup".into(),
            excludes: vec!["/downloads/**".into(), "*.tmp".into(), "*~".into()],
            require_glob: Some("*/project.json".into()),
            extra_lock: Some("~/.local/state/pego-backup/lock".into()),
            ..Pair::default()
        }],
        ..Config::default()
    }
}

fn file() -> std::path::PathBuf {
    paths::config_dir().join("config.json")
}

pub fn load() -> Config {
    let path = file();
    match fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(cfg) => cfg,
            Err(e) => {
                // Keep the broken file aside instead of overwriting it later.
                let aside = path.with_extension(format!(
                    "json.broken-{}",
                    chrono::Local::now().format("%Y%m%d%H%M%S")
                ));
                eprintln!("config parse error ({e}); moved to {}", aside.display());
                let _ = fs::rename(&path, &aside);
                let cfg = initial();
                let _ = save(&cfg);
                cfg
            }
        },
        Err(_) => {
            let cfg = initial();
            let _ = save(&cfg);
            cfg
        }
    }
}

pub fn save(cfg: &Config) -> Result<(), String> {
    let path = file();
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Validate and normalise a pair coming from the UI.
pub fn clean(mut p: Pair, existing: &[Pair]) -> Result<Pair, String> {
    p.name = p.name.trim().to_string();
    p.source = p.source.trim().to_string();
    p.dest = p.dest.trim().trim_end_matches('/').to_string();
    p.excludes = p.excludes.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    p.require_glob = p.require_glob.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    p.extra_lock = p.extra_lock.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if p.name.is_empty() {
        return Err("Name is required".into());
    }
    if !paths::expand(&p.source).is_absolute() {
        return Err("Source folder must be an absolute path (or start with ~/)".into());
    }
    if p.dest.is_empty() {
        return Err("Destination is required, e.g. gdrive:My-backup".into());
    }
    if p.interval_min == 0 {
        return Err("Interval must be at least 1 minute".into());
    }
    if p.max_delete == 0 {
        return Err("Max delete must be at least 1".into());
    }
    if p.transfers == 0 {
        p.transfers = 4;
    }
    // Two pairs writing to the same destination would fight over `current`.
    if let Some(other) = existing.iter().find(|o| o.id != p.id && o.dest == p.dest) {
        return Err(format!("Destination is already used by pair \"{}\"", other.name));
    }
    if p.id.is_empty() {
        p.id = unique_id(&p.name, existing);
    }
    Ok(p)
}

fn unique_id(name: &str, existing: &[Pair]) -> String {
    let mut base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    base = base.trim_matches('-').to_string();
    if base.is_empty() {
        base = "pair".into();
    }
    let mut id = base.clone();
    let mut n = 2;
    while existing.iter().any(|o| o.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}
