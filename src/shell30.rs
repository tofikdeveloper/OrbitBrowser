//! Orbit 0.29 — the shell WebView rests while the native frame does its work.
//! With the native tabs, toolbar, menus, pages and notices, the shell shows
//! nothing most of the time: then Orbit asks WebView2 to keep its memory low.
//! As soon as the shell has something to draw again (the download shelf, a
//! side drawer, a panel, an error page, the inspector) it goes back to normal.

use super::*;
use std::cell::Cell;

thread_local! {
    static LOW: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Whether the shell has nothing to show (pure, for the tests).
pub(crate) fn shell_resting(native: bool, shelf: bool, drawer: bool, panel: bool, error_page: bool, inspector: bool) -> bool {
    native && !shelf && !drawer && !panel && !error_page && !inspector
}

impl Engine {
    /// Re-checks right away (after a layout), not only on the next tick.
    pub(crate) fn shell_now30(&self) {
        // layout() borrows immutably; the check itself only needs &self
        self.shell_check30();
    }

    pub(crate) fn shell_tick30(&mut self) {
        self.error_sync30();
        self.shell_check30();
    }

    /// The active tab's error page is a native page while the frame is native.
    fn error_sync30(&mut self) {
        let native = self.menus30() && crate::frame30::active();
        let error = self.active_tab().is_some_and(|t| t.error.is_some() && !t.frozen);
        let open = crate::page30::route_open();
        if native && error {
            if open.is_none() && self.app_panel.is_none() {
                self.page30("orbit://error29", "error29");
            }
        } else if open == Some("error29") {
            crate::page30::close();
        }
    }

    fn shell_check30(&self) {
        // the shell measures the real interface scale (ui-scale23) before it may rest
        let native = self.menus30() && crate::frame30::active();
        // an error page, a sleeping or frozen tab are drawn by the shell
        let error_page = self.active_tab().is_none_or(|t| (t.error.is_some() && crate::page30::route_open() != Some("error29")) || (t.view.is_none() && t.error.is_none()) || t.frozen) || self.split_shown20().is_some() || !self.ready || !MEASURED.load(std::sync::atomic::Ordering::Relaxed);
        // the native shelf replaces the web one
        let low = shell_resting(native, self.download_shelf && !crate::shelf30::active(), self.active_social.is_some() && !crate::drawer30::active(), self.app_panel.is_some(), error_page, self.inspector_width15() > 0.0 && !crate::devrail30::active());
        if LOW.with(|c| c.get()) == Some(low) {
            return;
        }
        LOW.with(|c| c.set(Some(low)));
        // resting, the shell is hidden too: the native backdrop paints the edges
        let _ = self.chrome.set_visible(!low || !crate::backdrop30::active());
        if low {
            if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                let focused = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() };
                use wry::WebViewExtWindows;
                let shell = self.chrome.hwnd();
                if focused == shell || unsafe { windows::Win32::UI::WindowsAndMessaging::IsChild(shell, focused).as_bool() } {
                    let _ = view.focus();
                }
            }
        }
        unsafe {
            use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19};
            use windows::core::Interface;
            use wry::WebViewExtWindows;
            if let Ok(api) = self.chrome.webview().cast::<ICoreWebView2_19>() {
                let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                let _ = api.SetMemoryUsageTargetLevel(level);
            }
        }
        if let Some(dir) = std::env::var_os("ORBIT_TEST_DATA") {
            let _ = std::fs::write(std::path::PathBuf::from(dir).join("shell30.json"), json!({"low": low, "visible": !low || !crate::backdrop30::active()}).to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shell_resting;

    #[test]
    fn shell_rests_only_when_it_shows_nothing() {
        assert!(shell_resting(true, false, false, false, false, false));
        assert!(!shell_resting(false, false, false, false, false, false));
        assert!(!shell_resting(true, true, false, false, false, false));
        assert!(!shell_resting(true, false, true, false, false, false));
        assert!(!shell_resting(true, false, false, true, false, false));
        assert!(!shell_resting(true, false, false, false, true, false));
        assert!(!shell_resting(true, false, false, false, false, true));
    }
}

/// Set once the shell has reported its interface scale; until then it stays awake.
pub(crate) static MEASURED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
