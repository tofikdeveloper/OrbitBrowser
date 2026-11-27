use super::*;
use windows::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON},
        WindowsAndMessaging::*,
    },
};
thread_local! {static SUPPRESS:Cell<Option<Instant>>=const{Cell::new(None)};}
#[derive(Default)]
pub struct Tracker {
    down: bool,
    tab: Option<u64>,
    last: (f64, f64),
    origin: (f64, f64),
    sequence: String,
    distance: f64,
}
impl Tracker {
    pub fn active(&self) -> bool {
        self.down
    }
    fn advance(&mut self, x: f64, y: f64, scale: f64) -> bool {
        let dx = x - self.last.0;
        let dy = y - self.last.1;
        let distance = dx.hypot(dy);
        if distance < 22.0 * scale {
            return false;
        }
        let direction = if dx.abs() > dy.abs() {
            if dx > 0.0 { 'R' } else { 'L' }
        } else if dy > 0.0 {
            'D'
        } else {
            'U'
        };
        if !self.sequence.ends_with(direction) && self.sequence.len() < 5 {
            self.sequence.push(direction);
        }
        self.distance += distance;
        self.last = (x, y);
        true
    }
}
pub fn command(sequence: &str) -> Option<&'static str> {
    Some(match sequence {
        "L" => "back",
        "R" => "forward",
        "D" => "new-tab",
        "UD" => "reload",
        "DR" => "close-active",
        "UR" => "restore-tab",
        _ => return None,
    })
}
pub fn suppress_context(view: &WebView) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
    use windows::core::Interface;
    unsafe {
        if let Ok(core) = view.webview().cast::<ICoreWebView2_11>() {
            let _ = core.add_ContextMenuRequested(
                &ContextMenuRequestedEventHandler::create(Box::new(|_, args| {
                    if SUPPRESS.with(|s| {
                        s.get()
                            .is_some_and(|t| t.elapsed() < Duration::from_millis(700))
                    }) {
                        if let Some(args) = args {
                            args.SetHandled(true)?;
                        }
                    }
                    Ok(())
                })),
                &mut 0,
            );
        }
    }
}
impl Engine {
    pub fn gesture_tick(&mut self) {
        if !self.store.preferences.mouse_gestures {
            self.extra.gesture = Default::default();
            return;
        }
        let mut point = POINT::default();
        let down = unsafe { GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 };
        unsafe {
            if GetCursorPos(&mut point).is_err() {
                return;
            }
        }
        let hwnd = self.chrome.hwnd();
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
        let own = unsafe { GetForegroundWindow() == root };
        if down && !self.extra.gesture.down {
            if !own || self.app_panel.is_some() || self.extra.dragging {
                return;
            }
            let scale = self.window.scale_factor();
            let Ok(pos) = self.window.inner_position() else {
                return;
            };
            let (x, y) = (
                (point.x - pos.x) as f64 / scale,
                (point.y - pos.y) as f64 / scale,
            );
            let mut chosen = None;
            for tab in &self.tabs {
                if let Some(v) = &tab.view {
                    let mut visible = windows::core::BOOL(0);
                    let mut rect = windows::Win32::Foundation::RECT::default();
                    unsafe {
                        let _ = v.controller().IsVisible(&mut visible);
                        let _ = v.controller().Bounds(&mut rect);
                    }
                    if visible.as_bool()
                        && point_in(
                            x,
                            y,
                            rect.left as f64 / scale,
                            rect.top as f64 / scale,
                            rect.right as f64 / scale,
                            rect.bottom as f64 / scale,
                        )
                    {
                        chosen = Some(tab.id);
                        break;
                    }
                }
            }
            if let Some(id) = chosen {
                self.extra.gesture = Tracker {
                    down: true,
                    tab: Some(id),
                    last: (point.x as f64, point.y as f64),
                    origin: (x, y),
                    sequence: String::new(),
                    distance: 0.0,
                };
            }
        } else if self.extra.gesture.down {
            let gesture = &mut self.extra.gesture;
            if !own {
                gesture.down = false;
                return;
            }
            if down && gesture.distance >= 48.0 * self.window.scale_factor() {
                SUPPRESS.with(|s| s.set(Some(Instant::now())));
            }
            if down && gesture.advance(point.x as f64, point.y as f64, self.window.scale_factor()) {
                if gesture.distance >= 48.0 * self.window.scale_factor() {
                    SUPPRESS.with(|s| s.set(Some(Instant::now())));
                }
                let id = gesture.tab;
                let text = gesture.sequence.clone();
                let origin = gesture.origin;
                if let Some(view) = id
                    .and_then(|id| self.tabs.iter().find(|t| t.id == id))
                    .and_then(|t| t.view.as_ref())
                {
                    let scale = self.window.scale_factor();
                    let mut rect = windows::Win32::Foundation::RECT::default();
                    unsafe {
                        let _ = view.controller().Bounds(&mut rect);
                    }
                    let pos = self.window.inner_position().unwrap_or_default();
                    let _ = view.evaluate_script(&format!(
                        "window.OrbitGestureTrail?.point({},{},{},{},{});",
                        (point.x - pos.x) as f64 / scale - rect.left as f64 / scale,
                        (point.y - pos.y) as f64 / scale - rect.top as f64 / scale,
                        origin.0 - rect.left as f64 / scale,
                        origin.1 - rect.top as f64 / scale,
                        json!(text)
                    ));
                }
            }
            if !down {
                let id = gesture.tab;
                let seq = gesture.sequence.clone();
                let moved = gesture.distance;
                gesture.down = false;
                if let Some(view) = id
                    .and_then(|id| self.tabs.iter().find(|t| t.id == id))
                    .and_then(|t| t.view.as_ref())
                {
                    let _ = view.evaluate_script("window.OrbitGestureTrail?.end();");
                }
                if moved >= 48.0 * self.window.scale_factor() {
                    if let Some(action) = command(&seq) {
                        if let Some(id) = id {
                            if self.tabs.iter().any(|t| t.id == id) {
                                self.select(id);
                                if action == "restore-tab" {
                                    if let Some(url) = self.closed_tabs.pop() {
                                        self.new_tab(url);
                                    }
                                } else {
                                    self.action(action, Value::Null);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
fn point_in(x: f64, y: f64, l: f64, t: f64, r: f64, b: f64) -> bool {
    x >= l && x < r && y >= t && y < b
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_jitter_and_accepts_fast_strokes() {
        let mut g = Tracker::default();
        assert!(!g.advance(7.0, 8.0, 1.0));
        assert_eq!(g.distance, 0.0);
        assert!(g.advance(-120.0, 0.0, 1.0));
        assert!(g.distance >= 48.0);
        assert_eq!(command(&g.sequence), Some("back"));
    }
    #[test]
    fn segments_follow_dpi_and_deduplicate() {
        let mut g = Tracker::default();
        assert!(!g.advance(0.0, -30.0, 2.0));
        assert!(g.advance(0.0, -60.0, 2.0));
        assert!(g.advance(0.0, -120.0, 2.0));
        assert_eq!(g.sequence, "U");
        assert!(g.advance(0.0, 0.0, 2.0));
        assert_eq!(command(&g.sequence), Some("reload"));
    }
    #[test]
    fn gesture_allowlist() {
        assert_eq!(command("L"), Some("back"));
        assert_eq!(command("DR"), Some("close-active"));
        for s in ["", "LLLL", "file:///", "javascript:alert(1)"] {
            assert!(command(s).is_none());
        }
    }
}
