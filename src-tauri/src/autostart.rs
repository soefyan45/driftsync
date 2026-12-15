//! Login autostart via ~/.config/autostart/driftsync.desktop (XDG, works on GNOME/Zorin).
use std::fs;

use crate::paths;

pub fn enabled() -> bool {
    fs::read_to_string(paths::autostart_file())
        .map(|t| !t.contains("X-GNOME-Autostart-enabled=false") && !t.contains("Hidden=true"))
        .unwrap_or(false)
}

pub fn set(on: bool) -> Result<bool, String> {
    let file = paths::autostart_file();
    if !on {
        if file.exists() {
            fs::remove_file(&file).map_err(|e| e.to_string())?;
        }
        return Ok(false);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=driftsync\nComment=Back up folders to Google Drive\nExec=\"{}\" --hidden\nTerminal=false\nX-GNOME-Autostart-enabled=true\nX-GNOME-Autostart-Delay=10\n",
        exe.display()
    );
    fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&file, text).map_err(|e| e.to_string())?;
    Ok(true)
}
