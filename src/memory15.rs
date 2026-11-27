use super::*;
impl Engine {
    pub fn memory_tick15(&mut self) {
        if self.app_panel.is_none()
            && !self.extra.ui_suspended
            && self
                .extra
                .ui_idle
                .is_some_and(|t| t.elapsed() > Duration::from_secs(3))
        {
            self.extra.ui_suspended = true;
            if let Some(panel) = &self.idle_panel {
                unsafe {
                    use webview2_com::{
                        Microsoft::Web::WebView2::Win32::ICoreWebView2_3,
                        TrySuspendCompletedHandler,
                    };
                    use windows::core::Interface;
                    if let Ok(api) = panel.view.webview().cast::<ICoreWebView2_3>() {
                        let _ = api.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
                            |_, _| Ok(()),
                        )));
                    }
                }
            }
        }
    }
    pub fn discard_idle15(&mut self) {
        if !self.store.preferences.sleeping_tabs
            || self.discard_pending
            || !self.operations.borrow().is_empty()
        {
            return;
        }
        let delay = if std::env::var_os("ORBIT_TEST_DATA").is_some() {
            std::env::var("ORBIT_TEST_IDLE_DISCARD_SECONDS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(300)
        } else {
            if self.x20.auto_minutes == 0 {
                return;
            }
            self.x20.auto_minutes as u64 * 60
        };
        let candidate = self
            .tabs
            .iter()
            .filter(|t| {
                t.id != self.active
                    && !self.extra.inspector.has(t.id)
                    && !self.split_shown20().is_some_and(|p| p.contains(&t.id))
                    && !t.pinned
                    && !t.protected
                    && !t.form_protected
                    && !t.loading
                    && !t.discarded
                    && !t.frozen
                    && t.view.is_some()
                    && t.last_active.elapsed() > Duration::from_secs(delay)
            })
            .filter(|t| !native::audio_playing(t.view.as_ref().unwrap()))
            .min_by_key(|t| t.last_active)
            .map(|t| t.id);
        if let Some(id) = candidate {
            self.request_discard(id, false);
        }
    }
}
