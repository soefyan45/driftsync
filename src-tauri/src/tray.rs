//! Tray icon (logo with a ✓ / ⟳ / ! badge) drawn at run time, plus its menu.
//! On Linux (AppIndicator) a left click opens the menu, so "Open driftsync" is the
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
    let open = MenuItem::with_id(app, "open", "Open driftsync", true, None::<&str>)?;
    let sync_all = MenuItem::with_id(app, "sync_all", "Sync all now", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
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

/// The small driftsync logo (64x64 RGBA, made by scripts/make-icons.sh).
const BASE: &[u8; N * N * 4] = include_bytes!("../icons/tray-base.rgba");
/// Status badge in the bottom-right corner, with a transparent gap around it.
const BADGE_C: f32 = 50.0;
const BADGE_R: f32 = 13.0;
const BADGE_GAP: f32 = 2.0;

/// Logo with a status badge: green check, blue sync arrows or red "!".
pub fn icon(state: TrayState) -> Image<'static> {
    let mut buf = BASE.to_vec();
    const SS: usize = 4; // 4x4 supersampling for smooth edges
    let reach = BADGE_R + BADGE_GAP + 1.0;
    for y in 0..N {
        for x in 0..N {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            if dist(cx, cy, BADGE_C, BADGE_C) > reach {
                continue; // untouched logo pixel
            }
            let i = (y * N + x) * 4;
            let base = [BASE[i] as f32, BASE[i + 1] as f32, BASE[i + 2] as f32, BASE[i + 3] as f32 / 255.0];
            // Premultiplied sums so transparent subsamples blend correctly.
            let (mut r, mut g, mut b, mut a) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let d = dist(px, py, BADGE_C, BADGE_C);
                    let (c, alpha) = if d <= BADGE_R {
                        // Draw the status glyph scaled into the badge (sample works on a 64 grid).
                        let k = 30.0 / BADGE_R;
                        let c = sample(state, 32.0 + (px - BADGE_C) * k, 32.0 + (py - BADGE_C) * k).unwrap_or(WHITE);
                        (c, 1.0)
                    } else if d <= BADGE_R + BADGE_GAP {
                        ([0.0; 3], 0.0)
                    } else {
                        ([base[0], base[1], base[2]], base[3])
                    };
                    r += c[0] * alpha;
                    g += c[1] * alpha;
                    b += c[2] * alpha;
                    a += alpha;
                }
            }
            let n = (SS * SS) as f32;
            if a > 0.0 {
                buf[i] = (r / a) as u8;
                buf[i + 1] = (g / a) as u8;
                buf[i + 2] = (b / a) as u8;
            }
            buf[i + 3] = (a / n * 255.0).round() as u8;
        }
    }
    Image::new_owned(buf, N as u32, N as u32)
}

const WHITE: [f32; 3] = [255.0, 255.0, 255.0];

/// One round silhouette for every state (it never jumps in the panel):
/// green with a check, blue with two sync arrows, red with "!".
fn sample(state: TrayState, x: f32, y: f32) -> Option<[f32; 3]> {
    let (cx, cy) = (32.0, 32.0);
    if dist(x, y, cx, cy) > 30.0 {
        return None;
    }
    match state {
        TrayState::Ok => {
            let glyph = seg(x, y, 18.0, 33.0, 27.5, 42.5) < 3.8 || seg(x, y, 27.5, 42.5, 46.0, 23.0) < 3.8;
            Some(if glyph { WHITE } else { [46.0, 158.0, 91.0] })
        }
        TrayState::Syncing => {
            let d = dist(x, y, cx, cy);
            // Angle in degrees, 0 = right, counter-clockwise positive (screen y flipped).
            let a = (cy - y).atan2(x - cx).to_degrees().rem_euclid(360.0);
            let on_ring = (d - 14.0).abs() < 3.0;
            let arcs = on_ring && ((20.0..150.0).contains(&a) || (200.0..330.0).contains(&a));
            let heads = in_tri_pts(x, y, head(150.0)) || in_tri_pts(x, y, head(330.0));
            Some(if arcs || heads { WHITE } else { [47.0, 111.0, 219.0] })
        }
        TrayState::Failed => {
            let glyph = seg(x, y, 32.0, 17.0, 32.0, 36.0) < 3.8 || dist(x, y, 32.0, 46.0) < 4.2;
            Some(if glyph { WHITE } else { [210.0, 60.0, 52.0] })
        }
    }
}

/// Arrow head at the counter-clockwise end of an arc (radius 14) at angle `deg`.
fn head(deg: f32) -> [(f32, f32); 3] {
    let t = deg.to_radians();
    let (px, py) = (32.0 + 14.0 * t.cos(), 32.0 - 14.0 * t.sin());
    // Counter-clockwise tangent in screen coordinates.
    let (dx, dy) = (-t.sin(), -t.cos());
    let (nx, ny) = (dy, -dx);
    let tip = (px + dx * 6.0, py + dy * 6.0);
    let base = (px - dx * 3.0, py - dy * 3.0);
    [tip, (base.0 + nx * 7.0, base.1 + ny * 7.0), (base.0 - nx * 7.0, base.1 - ny * 7.0)]
}

fn in_tri_pts(x: f32, y: f32, p: [(f32, f32); 3]) -> bool {
    in_tri(x, y, p[0], p[1], p[2])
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
