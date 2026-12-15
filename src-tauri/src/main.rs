// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod config;
mod paths;
mod runner;
mod scheduler;
mod state;
mod tray;

use tauri::{AppHandle, Manager, RunEvent, State, WindowEvent};

use config::Pair;
use state::{PairView, Shared};

#[tauri::command]
fn list_pairs(shared: State<'_, Shared>) -> Vec<PairView> {
    shared.views()
}

#[tauri::command]
fn sync_now(app: AppHandle, id: String) -> Result<(), String> {
    runner::start_sync(&app, &id, "manual")
}

#[tauri::command]
fn stop_run(app: AppHandle, id: String) -> Result<(), String> {
    runner::stop(&app, &id)
}

#[tauri::command]
async fn list_versions(app: AppHandle, id: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || runner::list_versions(&app, &id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn restore_version(app: AppHandle, id: String, version: String) -> Result<String, String> {
    runner::start_restore(&app, &id, &version)
}

#[tauri::command]
fn read_log(id: String, lines: usize) -> String {
    runner::tail_log(&id, lines.clamp(1, 5000))
}

#[tauri::command]
fn save_pair(app: AppHandle, pair: Pair) -> Result<Pair, String> {
    let shared = app.state::<Shared>();
    let saved = {
        let mut cfg = shared.config.lock().unwrap();
        let p = config::clean(pair, &cfg.pairs)?;
        let mut next = cfg.clone();
        match next.pairs.iter_mut().find(|o| o.id == p.id) {
            Some(o) => *o = p.clone(),
            None => next.pairs.push(p.clone()),
        }
        config::save(&next)?;
        *cfg = next;
        p
    };
    shared.reschedule(&saved);
    state::emit(&app);
    Ok(saved)
}

#[tauri::command]
fn delete_pair(app: AppHandle, id: String) -> Result<(), String> {
    let shared = app.state::<Shared>();
    if shared.is_busy(&id) {
        return Err("Pasangan sedang berjalan; hentikan dulu".into());
    }
    {
        let mut cfg = shared.config.lock().unwrap();
        let mut next = cfg.clone();
        next.pairs.retain(|p| p.id != id);
        config::save(&next)?;
        *cfg = next;
    }
    shared.rt.lock().unwrap().remove(&id);
    shared.persist();
    state::emit(&app);
    Ok(())
}

#[tauri::command]
async fn list_remotes(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || runner::list_remotes(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_autostart() -> bool {
    autostart::enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    autostart::set(enabled)
}

/// Open a restore folder or a log file in the desktop's default app.
#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let p = std::path::PathBuf::from(&path);
    let allowed = p.starts_with(paths::restore_root()) || p.starts_with(paths::state_dir());
    if !allowed || !p.exists() {
        return Err("path tidak diizinkan".into());
    }
    runner::open_path(&p)
}

#[tauri::command]
fn log_file(id: String) -> String {
    runner::log_path(&id).to_string_lossy().into_owned()
}

fn main() {
    let hidden = std::env::args().any(|a| a == "--hidden");
    let shared = Shared::new(config::load());

    let app = tauri::Builder::default()
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            list_pairs,
            sync_now,
            stop_run,
            list_versions,
            restore_version,
            read_log,
            save_pair,
            delete_pair,
            list_remotes,
            get_autostart,
            set_autostart,
            open_path,
            log_file,
        ])
        .setup(move |app| {
            tray::build(app.handle())?;
            scheduler::spawn(app.handle().clone());
            if !hidden {
                tray::show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app (and its schedule) running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building driftsync");

    app.run(|app, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            // Only the tray's Quit (explicit exit code) ends the app.
            if code.is_none() {
                api.prevent_exit();
            } else {
                runner::stop_all(app);
            }
        }
    });
}
