use super::*;
use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
use winit::platform::windows::WindowAttributesExtWindows;

pub fn enabled() -> bool {
    std::env::args().any(|a| a == "--incognito")
}
pub fn directory() -> PathBuf {
    let id = std::env::args()
        .find_map(|a| {
            a.strip_prefix("--private-id=")
                .and_then(|v| uuid::Uuid::parse_str(v).ok())
        })
        .unwrap_or_else(uuid::Uuid::new_v4);
    std::env::temp_dir().join(format!("OrbitPrivate-{id}"))
}
pub fn store(dir: PathBuf) -> Store {
    let mut preferences = Preferences::default();
    preferences.setup_complete = true;
    if let Ok(language) = std::env::var("ORBIT_PRIVATE_LANGUAGE") {
        preferences.patch(&json!({"uiLanguage":language}));
    }
    if let Ok(density) = std::env::var("ORBIT_PRIVATE_DENSITY") {
        preferences.patch(&json!({"uiDensity":density}));
    }
    if std::env::var("ORBIT_PRIVATE_SOUNDS").is_ok_and(|v| v == "off") {
        preferences.sounds_enabled = false;
    }
    preferences.show_tips = false;
    preferences.theme = "dark".into();
    preferences.browser_color = "neutral".into();
    preferences.wallpaper = "none".into();
    preferences.show_bookmarks = false;
    preferences.sidebar_visible = false;
    preferences.ai_enabled = false;
    preferences.ai_page_context = false;
    preferences.show_shortcuts = false;
    preferences.start_shortcuts.clear();
    preferences.social_shortcuts.clear();
    preferences.remember_history = false;
    Store {
        dir,
        preferences,
        bookmarks: vec![],
        history: vec![],
        downloads: vec![],
    }
}
pub fn attributes(
    mut attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    if enabled() {
        attributes = attributes.with_title("Orbit Incognito");
        if let Some(owner) = std::env::args().find_map(|a| {
            a.strip_prefix("--private-owner=")
                .and_then(|v| v.parse::<isize>().ok())
        }) {
            attributes = attributes.with_owner_window(owner);
        }
    }
    attributes
}
fn remove_private(root: &std::path::Path, dir: &std::path::Path) {
    if dir.parent() == Some(root) && dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("OrbitPrivate-")) {
        let _ = std::fs::remove_dir_all(dir);
    }
}
pub fn cleanup(dir: &std::path::Path) -> bool {
    // Only this application's UUID-named direct children of the temporary directory.
    let Some(name) = dir.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if name
        .strip_prefix("OrbitPrivate-")
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .is_none()
    {
        return false;
    }
    let Ok(temp) = std::env::temp_dir().canonicalize() else {
        return false;
    };
    for _ in 0..60 {
        if !dir.exists() {
            return true;
        }
        let Ok(resolved) = dir.canonicalize() else {
            return !dir.exists();
        };
        if resolved.parent() != Some(temp.as_path()) || resolved.file_name() != dir.file_name() {
            return false;
        }
        if std::fs::remove_dir_all(&resolved).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}
/// Kept open (and not shared) for the whole private session: while it is held,
/// the folder belongs to a running window and is never swept.
pub fn hold(dir: &std::path::Path) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::create_dir_all(dir).ok()?;
    std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(dir.join("orbit-private.lock")).ok()
}
/// Removes private-session folders left behind by a window that crashed or was killed.
pub fn sweep(current: Option<&std::path::Path>) {
    sweep_in(&std::env::temp_dir(), current);
}
fn sweep_in(root: &std::path::Path, current: Option<&std::path::Path>) {
    use std::os::windows::fs::OpenOptionsExt;
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten().take(500) {
        let dir = entry.path();
        if Some(dir.as_path()) == current || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else { continue };
        if name.strip_prefix("OrbitPrivate-").and_then(|s| uuid::Uuid::parse_str(s).ok()).is_none() {
            continue;
        }
        let lock = dir.join("orbit-private.lock");
        let stale = if lock.exists() {
            // a running window holds it open; opening it means nobody does
            std::fs::OpenOptions::new().write(true).share_mode(0).open(&lock).is_ok()
        } else {
            // folders from versions without the lock: only clearly old ones
            entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(12 * 3600))
        };
        if !stale {
            continue;
        }
        // Windows refuses to rename a folder while a file inside is open, so a
        // folder still in use is never half-deleted.
        let moved = root.join(format!("OrbitPrivate-{}", uuid::Uuid::new_v4()));
        if std::fs::rename(&dir, &moved).is_ok() {
            remove_private(root, &moved);
        }
    }
}
impl Engine {
    pub fn open_private(&mut self, url: Option<&str>) {
        if self.incognito {
            self.new_tab(
                url.filter(|u| web_url(u) && !native_internal(u))
                    .unwrap_or("orbit://newtab")
                    .into(),
            );
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let id = uuid::Uuid::new_v4();
        let dir = std::env::temp_dir().join(format!("OrbitPrivate-{id}"));
        if std::fs::create_dir(&dir).is_err() {
            self.notice("Nie udało się przygotować prywatnej sesji.");
            return;
        }
        let mut command = Command::new(exe);
        command.env(
            "ORBIT_PRIVATE_LANGUAGE",
            &self.store.preferences.ui_language,
        );
        command.env("ORBIT_PRIVATE_DENSITY", &self.store.preferences.ui_density);
        command.env(
            "ORBIT_PRIVATE_SOUNDS",
            if self.store.preferences.sounds_enabled {
                "on"
            } else {
                "off"
            },
        );
        command.arg("--incognito").arg(format!("--private-id={id}"));
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor};
            command.arg(format!(
                "--private-owner={}",
                GetAncestor(self.chrome.hwnd(), GA_ROOT).0 as isize
            ));
        }
        command
            .env_remove("ORBIT_TEST_DATA")
            .env_remove("ORBIT_TEST_IMPORT_ROOT")
            .env_remove("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
            .env_remove("ORBIT_TEST_PANEL_BENCHMARK")
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if std::env::var_os("ORBIT_TEST_DATA").is_some() {
            if let Ok(port) = std::env::var("ORBIT_TEST_PRIVATE_PORT") {
                if let Ok(port) = port.parse::<u16>() {
                    command.env(
                        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                        format!(
                            "--remote-debugging-port={port} --remote-debugging-address=127.0.0.1"
                        ),
                    );
                }
            }
        }
        if let Some(url) = url.filter(|u| web_url(u) && !native_internal(u)) {
            command.arg(url);
        }
        match command.spawn() {
            Ok(mut child) => {
                let proxy = self.proxy.clone();
                if std::env::var_os("ORBIT_TEST_DATA").is_some() {
                    let _ = std::fs::write(
                        self.store.dir.join("private-session.json"),
                        json!({"pid":child.id(),"dir":dir}).to_string(),
                    );
                }
                std::thread::spawn(move || {
                    let _ = child.wait();
                    let clean = cleanup(&dir);
                    let _ = proxy.send_event(Event::PrivateClosed(clean));
                });
            }
            Err(_) => {
                let _ = cleanup(&dir);
                self.notice("Nie udało się otworzyć okna Incognito.");
            }
        }
    }
    pub fn private_action_allowed(&self, action: &str, value: &Value) -> bool {
        if !self.incognito {
            return true;
        }
        if action.starts_with("extension-")
            || action.starts_with("import-")
            || action.starts_with("social-")
            || action.starts_with("wallpaper-")
            || action.starts_with("profile-")
            || action.starts_with("known-")
            || action.starts_with("bookmark-")
            || matches!(
                action,
                "bookmark"
                    | "bookmark-remove"
                    | "preferences"
                    | "preferences-reset"
                    | "appearance"
                    | "settings"
                    | "history"
                    | "bookmarks"
                    | "control"
                    | "extensions-menu"
            )
        {
            return false;
        }
        if action == "tab-command" && value["command"] == "bookmark" {
            return false;
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_defaults_have_no_personal_data() {
        let store = store(PathBuf::new());
        assert!(!store.preferences.remember_history);
        assert!(store.preferences.start_shortcuts.is_empty());
        assert!(store.preferences.social_shortcuts.is_empty());
        assert_eq!(store.preferences.theme, "dark");
        assert!(store.bookmarks.is_empty());
    }
    #[test]
    fn sweep_keeps_held_sessions_and_removes_orphans() {
        let root = std::env::temp_dir().join(format!("orbit-sweep-test-{}", uuid::Uuid::new_v4()));
        let held = root.join(format!("OrbitPrivate-{}", uuid::Uuid::new_v4()));
        let orphan = root.join(format!("OrbitPrivate-{}", uuid::Uuid::new_v4()));
        let lock = hold(&held).unwrap();
        drop(hold(&orphan).unwrap());
        std::fs::write(orphan.join("cookies"), b"x").unwrap();
        sweep_in(&root, None);
        assert!(held.exists());
        assert!(!orphan.exists());
        drop(lock);
        sweep_in(&root, None);
        assert!(!held.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn cleanup_rejects_unrelated_paths() {
        assert!(!cleanup(&std::env::temp_dir()));
        assert!(!cleanup(&std::env::temp_dir().join("OrdinaryFolder")));
    }
}
