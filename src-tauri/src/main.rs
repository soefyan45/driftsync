// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod autostart;
mod config;
mod paths;
mod runner;
mod scheduler;
mod single;
mod state;
mod theme;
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
        return Err("Pair is running; stop it first".into());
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
        return Err("path not allowed".into());
    }
    runner::open_path(&p)
}

#[tauri::command]
async fn list_accounts(app: AppHandle) -> Result<Vec<accounts::AccountView>, String> {
    tauri::async_runtime::spawn_blocking(move || accounts::list(&app)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn account_about(app: AppHandle, remote: String) -> Result<accounts::About, String> {
    tauri::async_runtime::spawn_blocking(move || accounts::about(&app, &remote))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn add_account(app: AppHandle, account: accounts::NewAccount) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || accounts::start_add(&app, account))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn reconnect_account(app: AppHandle, remote: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || accounts::start_reconnect(&app, &remote))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_auth(app: AppHandle) {
    accounts::cancel(&app)
}

#[tauri::command]
fn rename_account(app: AppHandle, remote: String, name: String) -> Result<(), String> {
    accounts::rename(&app, &remote, &name)?;
    state::emit(&app);
    Ok(())
}

#[tauri::command]
async fn remove_account(app: AppHandle, remote: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || accounts::remove(&app, &remote))
        .await
        .map_err(|e| e.to_string())?
}

/// Only the rclone sign-in link and the Google Cloud Console.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    accounts::open_url(&url)
}

/// "light", "dark" or "system": the title bar follows the app theme.
#[tauri::command]
fn set_window_theme(app: AppHandle, theme: String) -> Result<(), String> {
    theme::apply(&app, &theme)
}

#[tauri::command]
fn log_file(id: String) -> String {
    runner::log_path(&id).to_string_lossy().into_owned()
}

fn main() {
    let hidden = std::env::args().any(|a| a == "--hidden");
    // One instance per user: a second launch shows the running window and exits.
    let listener = match single::acquire(hidden) {
        single::Role::Primary(listener) => listener,
        single::Role::Secondary => return,
    };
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
            list_accounts,
            account_about,
            add_account,
            reconnect_account,
            cancel_auth,
            rename_account,
            remove_account,
            open_url,
            set_window_theme,
        ])
        .setup(move |app| {
            tray::build(app.handle())?;
            single::serve(app.handle().clone(), listener);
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
                accounts::cancel(app);
            }
        }
    });
}
