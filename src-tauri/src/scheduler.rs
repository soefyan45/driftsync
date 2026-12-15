//! Starts due syncs. Each pair has its own `next_run`; see `Shared::finish`.
use chrono::Local;
use std::{thread, time::Duration};
use tauri::{AppHandle, Manager};

use crate::{runner, state::Shared};

pub fn spawn(app: AppHandle) {
    thread::spawn(move || loop {
        let due = app.state::<Shared>().due(Local::now());
        for id in due {
            let _ = runner::start_sync(&app, &id, "schedule");
        }
        thread::sleep(Duration::from_secs(10));
    });
}
