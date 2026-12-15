//! In-memory run state per pair, persisted last runs, and the `pairs` event.
use chrono::{DateTime, Duration, Local};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    process::Child,
    sync::Mutex,
};
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    config::{Config, Pair},
    paths, tray,
};

const RECENT_LINES: usize = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Idle,
    Syncing,
    Restoring,
    Failed,
}

impl Status {
    pub fn busy(self) -> bool {
        matches!(self, Status::Syncing | Status::Restoring)
    }
}

/// One file rclone is transferring right now.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Transferring {
    pub name: String,
    pub percentage: f64,
    pub size: i64,
    pub bytes: i64,
    pub speed: f64,
}

/// rclone's `stats` object from `--use-json-log --stats 1s` (same shape as `core/stats`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Progress {
    pub bytes: u64,
    pub total_bytes: u64,
    pub speed: f64,
    pub eta: Option<f64>,
    pub transfers: u64,
    pub total_transfers: u64,
    pub checks: u64,
    pub total_checks: u64,
    pub deletes: u64,
    pub renames: u64,
    pub errors: u64,
    pub elapsed_time: f64,
    pub transferring: Vec<Transferring>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    /// "sync" | "restore"
    pub kind: String,
    /// "schedule" | "manual"
    pub trigger: String,
    pub started: DateTime<Local>,
    pub finished: DateTime<Local>,
    /// "ok" | "failed" | "skipped"
    pub result: String,
    pub message: String,
    pub files: u64,
    pub bytes: u64,
    pub checks: u64,
    pub deletes: u64,
    pub errors: u64,
    /// sync: the backup-dir stamp; restore: the version restored
    pub version: Option<String>,
    /// restore: local folder the files were copied to
    pub target: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Runtime {
    pub status: Status,
    pub progress: Option<Progress>,
    pub last_sync: Option<RunRecord>,
    pub last_restore: Option<RunRecord>,
    pub next_run: Option<DateTime<Local>>,
    /// Log lines of the current or last run (newest last).
    pub recent: VecDeque<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairView {
    pub pair: Pair,
    #[serde(flatten)]
    pub rt: Runtime,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Persisted {
    last_sync: Option<RunRecord>,
    last_restore: Option<RunRecord>,
}

pub struct Shared {
    pub config: Mutex<Config>,
    pub rt: Mutex<HashMap<String, Runtime>>,
    /// Running rclone processes per pair, so Stop and Quit can kill them.
    pub children: Mutex<HashMap<String, Child>>,
    pub stopping: Mutex<HashSet<String>>,
    pub tray_state: Mutex<Option<tray::TrayState>>,
    /// Last text put on the tray menu's status line (set only when it changes).
    pub tray_text: Mutex<String>,
    /// The running rclone sign-in (one at a time): remote name and process.
    pub auth: Mutex<Option<(String, Child)>>,
}

fn state_file() -> std::path::PathBuf {
    paths::state_dir().join("state.json")
}

impl Shared {
    pub fn new(config: Config) -> Self {
        let persisted: HashMap<String, Persisted> = fs::read_to_string(state_file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut rt = HashMap::new();
        let now = Local::now();
        for pair in &config.pairs {
            let p = persisted.get(&pair.id);
            let last_sync = p.and_then(|p| p.last_sync.clone());
            let status = match &last_sync {
                Some(r) if r.result == "failed" => Status::Failed,
                _ => Status::Idle,
            };
            let mut r = Runtime {
                status,
                last_sync,
                last_restore: p.and_then(|p| p.last_restore.clone()),
                ..Runtime::default()
            };
            r.next_run = initial_next_run(pair, r.last_sync.as_ref(), now);
            rt.insert(pair.id.clone(), r);
        }
        Self {
            config: Mutex::new(config),
            rt: Mutex::new(rt),
            children: Mutex::new(HashMap::new()),
            stopping: Mutex::new(HashSet::new()),
            tray_state: Mutex::new(None),
            tray_text: Mutex::new(String::new()),
            auth: Mutex::new(None),
        }
    }

    pub fn pair(&self, id: &str) -> Option<Pair> {
        self.config.lock().unwrap().pairs.iter().find(|p| p.id == id).cloned()
    }

    pub fn rclone(&self) -> String {
        self.config.lock().unwrap().rclone.clone()
    }

    pub fn views(&self) -> Vec<PairView> {
        let cfg = self.config.lock().unwrap();
        let rt = self.rt.lock().unwrap();
        cfg.pairs
            .iter()
            .map(|p| PairView { pair: p.clone(), rt: rt.get(&p.id).cloned().unwrap_or_default() })
            .collect()
    }

    /// Mark a pair busy; false if it already is (one run per pair at a time).
    pub fn try_begin(&self, id: &str, status: Status) -> bool {
        let mut rt = self.rt.lock().unwrap();
        let r = rt.entry(id.to_string()).or_default();
        if r.status.busy() {
            return false;
        }
        r.status = status;
        r.progress = None;
        r.recent.clear();
        true
    }

    pub fn is_busy(&self, id: &str) -> bool {
        self.rt.lock().unwrap().get(id).is_some_and(|r| r.status.busy())
    }

    pub fn set_progress(&self, id: &str, p: Progress) {
        if let Some(r) = self.rt.lock().unwrap().get_mut(id) {
            r.progress = Some(p);
        }
    }

    pub fn push_recent(&self, id: &str, line: String) {
        if let Some(r) = self.rt.lock().unwrap().get_mut(id) {
            if r.recent.len() >= RECENT_LINES {
                r.recent.pop_front();
            }
            r.recent.push_back(line);
        }
    }

    /// Store a finished run, set the resulting status and the next scheduled run.
    pub fn finish(&self, pair: &Pair, rec: RunRecord) {
        {
            let mut rt = self.rt.lock().unwrap();
            let r = rt.entry(pair.id.clone()).or_default();
            if rec.kind == "sync" {
                r.next_run = if !pair.enabled {
                    None
                } else if rec.result == "skipped" {
                    // Another process holds the lock (e.g. the old timer): retry soon.
                    Some(Local::now() + Duration::minutes(2))
                } else {
                    Some(rec.finished + Duration::minutes(pair.interval_min as i64))
                };
                if rec.result != "skipped" {
                    r.last_sync = Some(rec);
                }
            } else {
                r.last_restore = Some(rec);
            }
            r.status = match &r.last_sync {
                Some(s) if s.result == "failed" => Status::Failed,
                _ => Status::Idle,
            };
        }
        self.persist();
    }

    /// Called after a pair was added or edited.
    pub fn reschedule(&self, pair: &Pair) {
        let mut rt = self.rt.lock().unwrap();
        let r = rt.entry(pair.id.clone()).or_default();
        r.next_run = initial_next_run(pair, r.last_sync.as_ref(), Local::now());
    }

    /// Pairs whose next run is due and that are not running.
    pub fn due(&self, now: DateTime<Local>) -> Vec<String> {
        let cfg = self.config.lock().unwrap();
        let rt = self.rt.lock().unwrap();
        cfg.pairs
            .iter()
            .filter(|p| p.enabled)
            .filter(|p| {
                rt.get(&p.id)
                    .is_some_and(|r| !r.status.busy() && r.next_run.is_some_and(|t| t <= now))
            })
            .map(|p| p.id.clone())
            .collect()
    }

    pub fn persist(&self) {
        let rt = self.rt.lock().unwrap();
        let data: HashMap<&String, Persisted> = rt
            .iter()
            .map(|(id, r)| {
                (id, Persisted { last_sync: r.last_sync.clone(), last_restore: r.last_restore.clone() })
            })
            .collect();
        let dir = paths::state_dir();
        let _ = fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(&data) {
            let tmp = state_file().with_extension("json.tmp");
            if fs::write(&tmp, text).is_ok() {
                let _ = fs::rename(&tmp, state_file());
            }
        }
    }

    /// Aggregate for the tray: syncing > failed > ok.
    pub fn tray_state(&self) -> tray::TrayState {
        let rt = self.rt.lock().unwrap();
        if rt.values().any(|r| r.status.busy()) {
            tray::TrayState::Syncing
        } else if rt.values().any(|r| r.status == Status::Failed) {
            tray::TrayState::Failed
        } else {
            tray::TrayState::Ok
        }
    }
}

impl Progress {
    /// Bytes when there is something to upload, otherwise the check pass.
    pub fn percent(&self) -> u64 {
        if self.total_bytes > 0 {
            (self.bytes * 100 / self.total_bytes).min(100)
        } else if self.total_checks > 0 {
            (self.checks * 100 / self.total_checks).min(100)
        } else {
            0
        }
    }
}

impl Shared {
    /// One line for the tray menu: what is running, else what failed, else all good.
    pub fn status_line(&self) -> String {
        let cfg = self.config.lock().unwrap();
        let rt = self.rt.lock().unwrap();
        let mut running = Vec::new();
        let mut failed = Vec::new();
        for p in &cfg.pairs {
            let Some(r) = rt.get(&p.id) else { continue };
            match r.status {
                Status::Syncing | Status::Restoring => {
                    let verb = if r.status == Status::Restoring { "restore " } else { "" };
                    let detail = match &r.progress {
                        Some(pr) => {
                            let eta = match pr.eta {
                                Some(e) if e >= 60.0 => format!(" · ETA {} mnt", (e / 60.0).round() as u64),
                                Some(_) => " · ETA <1 mnt".to_string(),
                                None => String::new(),
                            };
                            format!("{}%{eta}", pr.percent())
                        }
                        None => "preparing…".to_string(),
                    };
                    running.push(format!("{}: {verb}{detail}", p.name));
                }
                Status::Failed => failed.push(p.name.clone()),
                Status::Idle => {}
            }
        }
        if !running.is_empty() {
            format!("⟳ {}", running.join(" | "))
        } else if !failed.is_empty() {
            format!("⚠ Failed: {}", failed.join(", "))
        } else if cfg.pairs.is_empty() {
            "No sync pairs yet".into()
        } else {
            "✓ All backups up to date".into()
        }
    }
}

/// Overdue or never run: one minute after start (lets the network come up at login).
fn initial_next_run(pair: &Pair, last: Option<&RunRecord>, now: DateTime<Local>) -> Option<DateTime<Local>> {
    if !pair.enabled {
        return None;
    }
    let soon = now + Duration::minutes(1);
    Some(match last {
        Some(r) => (r.finished + Duration::minutes(pair.interval_min as i64)).max(soon),
        None => soon,
    })
}

/// Push the full pair list to the window and refresh the tray icon.
pub fn emit(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let _ = app.emit("pairs", shared.views());
    tray::refresh(app);
}
