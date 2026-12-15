//! Tray icon (✓ / ⟳ / ⚠) drawn at run time, plus its menu.
//! On Linux (AppIndicator) a left click opens the menu, so "Buka driftsync" is the
//! way to show the window; the click handler still works on other platforms.
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    Wry,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::{runner, state::Shared};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayState {
    Ok,
    Syncing,
    Failed,
}

const N: usize = 64;

/// The disabled first menu line that shows progress or the overall state.
pub struct StatusItem(pub MenuItem<Wry>);

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let line = app.state::<Shared>().status_line();
    let status = MenuItem::with_id(app, "status", &line, false, None::<&str>)?;
    *app.state::<Shared>().tray_text.lock().unwrap() = line;
    let sep0 = PredefinedMenuItem::separator(app)?;
    let open = MenuItem::with_id(app, "open", "Buka driftsync", true, None::<&str>)?;
    let sync_all = MenuItem::with_id(app, "sync_all", "Sync semua sekarang", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&status, &sep0, &open, &sync_all, &sep, &quit])?;
    app.manage(StatusItem(status));

    let initial = app.state::<Shared>().tray_state();
    *app.state::<Shared>().tray_state.lock().unwrap() = Some(initial);

    TrayIconBuilder::with_id("main")
        .icon(icon(initial))
        .tooltip("driftsync")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "sync_all" => {
                let ids: Vec<String> = app
                    .state::<Shared>()
                    .config
                    .lock()
                    .unwrap()
                    .pairs
                    .iter()
                    .filter(|p| p.enabled)
                    .map(|p| p.id.clone())
                    .collect();
                for id in ids {
                    let _ = runner::start_sync(app, &id, "manual");
                }
            }
            "quit" => {
                runner::stop_all(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Update the status line and swap the icon, each only when it changes.
pub fn refresh(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let line = shared.status_line();
    let changed = {
        let mut last = shared.tray_text.lock().unwrap();
        let changed = *last != line;
        if changed {
            *last = line.clone();
        }
        changed
    };
    if changed {
        if let Some(item) = app.try_state::<StatusItem>() {
            let _ = item.0.set_text(&line);
        }
    }
    let now = shared.tray_state();
    {
        let mut last = shared.tray_state.lock().unwrap();
        if *last == Some(now) {
            return;
        }
        *last = Some(now);
    }
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_icon(Some(icon(now)));
    }
}

pub fn icon(state: TrayState) -> Image<'static> {
    let mut buf = vec![0u8; N * N * 4];
    const SS: usize = 4; // 4x4 supersampling for smooth edges
    for y in 0..N {
        for x in 0..N {
            let (mut r, mut g, mut b, mut cov) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    if let Some(c) = sample(state, px, py) {
                        r += c[0];
                        g += c[1];
                        b += c[2];
                        cov += 1.0;
                    }
                }
            }
            if cov > 0.0 {
                let i = (y * N + x) * 4;
                buf[i] = (r / cov) as u8;
                buf[i + 1] = (g / cov) as u8;
                buf[i + 2] = (b / cov) as u8;
                buf[i + 3] = (cov / (SS * SS) as f32 * 255.0) as u8;
            }
        }
    }
    Image::new_owned(buf, N as u32, N as u32)
}

const WHITE: [f32; 3] = [255.0, 255.0, 255.0];

fn sample(state: TrayState, x: f32, y: f32) -> Option<[f32; 3]> {
    let (cx, cy) = (32.0, 32.0);
    match state {
        TrayState::Ok => {
            if dist(x, y, cx, cy) > 29.0 {
                return None;
            }
            let check = seg(x, y, 17.0, 33.0, 27.0, 43.0) < 3.6 || seg(x, y, 27.0, 43.0, 46.0, 22.0) < 3.6;
            Some(if check { WHITE } else { [46.0, 158.0, 91.0] })
        }
        TrayState::Syncing => {
            if dist(x, y, cx, cy) > 29.0 {
                return None;
            }
            let d = dist(x, y, cx, cy);
            // angle 0 = right, counter-clockwise positive (screen y flipped)
            let a = (cy - y).atan2(x - cx).to_degrees();
            let ring = (d - 15.0).abs() < 3.0 && !(-10.0..60.0).contains(&a);
            let head = in_tri(x, y, (39.5, 29.0), (54.5, 29.0), (47.0, 39.0));
            Some(if ring || head { WHITE } else { [47.0, 111.0, 219.0] })
        }
        TrayState::Failed => {
            if !in_tri(x, y, (32.0, 4.0), (61.0, 57.0), (3.0, 57.0)) {
                return None;
            }
            let bang = seg(x, y, 32.0, 21.0, 32.0, 38.0) < 3.6 || dist(x, y, 32.0, 47.5) < 3.8;
            Some(if bang { [40.0, 30.0, 0.0] } else { [232.0, 166.0, 0.0] })
        }
    }
}

fn dist(x: f32, y: f32, ax: f32, ay: f32) -> f32 {
    ((x - ax).powi(2) + (y - ay).powi(2)).sqrt()
}

/// Distance from (x, y) to segment a-b.
fn seg(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    dist(x, y, ax + t * dx, ay + t * dy)
}

fn in_tri(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let s = |p: (f32, f32), q: (f32, f32)| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
    let (d1, d2, d3) = (s(a, b), s(b, c), s(c, a));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the three tray icons as PAM files for a visual check:
    /// DRIFTSYNC_ICON_DIR=/tmp/x cargo test dump_icons -- --ignored
    #[test]
    #[ignore]
    fn dump_icons() {
        let dir = std::env::var("DRIFTSYNC_ICON_DIR").expect("set DRIFTSYNC_ICON_DIR");
        for (name, st) in [("ok", TrayState::Ok), ("syncing", TrayState::Syncing), ("failed", TrayState::Failed)] {
            let img = icon(st);
            let mut out = format!("P7\nWIDTH {N}\nHEIGHT {N}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
            out.extend_from_slice(img.rgba());
            std::fs::write(format!("{dir}/{name}.pam"), out).unwrap();
        }
    }

    #[test]
    fn icons_differ() {
        assert_ne!(icon(TrayState::Ok).rgba(), icon(TrayState::Failed).rgba());
        assert_ne!(icon(TrayState::Ok).rgba(), icon(TrayState::Syncing).rgba());
    }
}
