//! Make the window's title bar follow the app's light/dark choice.
//!
//! On Linux, Tauri's set_theme only toggles GTK's "prefer dark" flag, which does
//! nothing when the system GTK theme is itself dark (e.g. ZorinBlue-Dark). So this
//! switches the GTK theme *name* for this process only (the light or dark sibling of
//! the system theme) and restores the original for "system". System settings are
//! never touched.
use tauri::AppHandle;

#[cfg(target_os = "linux")]
pub fn apply(app: &AppHandle, theme: &str) -> Result<(), String> {
    use gtk::prelude::*;
    use std::sync::OnceLock;

    static ORIGINAL: OnceLock<(String, bool)> = OnceLock::new();
    let theme = theme.to_string();
    app.run_on_main_thread(move || {
        let Some(settings) = gtk::Settings::default() else { return };
        let (name, dark) = ORIGINAL
            .get_or_init(|| {
                (
                    settings.property::<Option<String>>("gtk-theme-name").unwrap_or_default(),
                    settings.property::<bool>("gtk-application-prefer-dark-theme"),
                )
            })
            .clone();
        let (target, prefer_dark) = match theme.as_str() {
            "light" => (light_variant(&name), false),
            "dark" => (dark_variant(&name), true),
            _ => (name.clone(), dark),
        };
        settings.set_property("gtk-theme-name", target);
        settings.set_property("gtk-application-prefer-dark-theme", prefer_dark);
    })
    .map_err(|e| e.to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn apply(_app: &AppHandle, _theme: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "linux")]
fn theme_exists(name: &str) -> bool {
    let home = crate::paths::home();
    [
        std::path::PathBuf::from("/usr/share/themes"),
        home.join(".themes"),
        home.join(".local/share/themes"),
    ]
    .iter()
    .any(|d| d.join(name).join("gtk-3.0").is_dir())
}

#[cfg(target_os = "linux")]
fn is_dark_name(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with("-dark") || l.ends_with("_dark") || l.contains("-dark-")
}

/// ZorinBlue-Dark -> ZorinBlue-Light, Adwaita-dark -> Adwaita; else Adwaita.
#[cfg(target_os = "linux")]
fn light_variant(name: &str) -> String {
    if !is_dark_name(name) && theme_exists(name) {
        return name.to_string();
    }
    let candidates = [
        name.replace("-Dark", "-Light"),
        name.replace("-dark", "-light"),
        name.trim_end_matches("-Dark").trim_end_matches("-dark").trim_end_matches("_dark").to_string(),
    ];
    candidates
        .into_iter()
        .find(|c| c != name && theme_exists(c))
        .unwrap_or_else(|| "Adwaita".to_string())
}

/// ZorinBlue-Light -> ZorinBlue-Dark, Adwaita -> Adwaita-dark; else the same name
/// (prefer-dark then picks the theme's dark variant if it has one).
#[cfg(target_os = "linux")]
fn dark_variant(name: &str) -> String {
    if is_dark_name(name) {
        return name.to_string();
    }
    let candidates = [
        name.replace("-Light", "-Dark"),
        name.replace("-light", "-dark"),
        format!("{name}-Dark"),
        format!("{name}-dark"),
    ];
    candidates
        .into_iter()
        .find(|c| c != name && theme_exists(c))
        .unwrap_or_else(|| name.to_string())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn variants() {
        assert!(is_dark_name("ZorinBlue-Dark"));
        assert!(!is_dark_name("ZorinBlue-Light"));
        // Only meaningful where these themes are installed (this machine has them).
        if theme_exists("ZorinBlue-Light") && theme_exists("ZorinBlue-Dark") {
            assert_eq!(light_variant("ZorinBlue-Dark"), "ZorinBlue-Light");
            assert_eq!(dark_variant("ZorinBlue-Light"), "ZorinBlue-Dark");
        }
        if theme_exists("Adwaita-dark") {
            assert_eq!(dark_variant("Adwaita"), "Adwaita-dark");
        }
    }
}
