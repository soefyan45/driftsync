//! XDG locations and `~` expansion. Kept tiny on purpose (no extra crate).
use std::{env, path::PathBuf};

pub fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    match env::var_os(var) {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => home().join(fallback),
    }
}

/// ~/.config/driftsync
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("driftsync")
}

/// ~/.local/state/driftsync (logs, locks, last-run state)
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("driftsync")
}

/// ~/.config/autostart/driftsync.desktop
pub fn autostart_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("autostart").join("driftsync.desktop")
}

/// Where restored versions are copied: ~/driftsync-restore
pub fn restore_root() -> PathBuf {
    home().join("driftsync-restore")
}

/// Expand a leading `~` or `~/`.
pub fn expand(p: &str) -> PathBuf {
    let p = p.trim();
    if p == "~" {
        home()
    } else if let Some(rest) = p.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(p)
    }
}
