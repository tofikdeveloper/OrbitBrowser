use super::*;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::Gdi::{
            ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, RGN_DIFF, SetWindowRgn,
        },
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::BOOL,
};

struct Entry {
    window: HWND,
    pid: u32,
    tab: u64,
    root: HWND,
}
struct Pending {
    tab: u64,
    pid: u32,
    since: Instant,
}
pub struct Dock {
    entries: Vec<Entry>,
    ignored: Vec<HWND>,
    pending: Option<Pending>,
    pub desired_width: f64,
    pub context_tab: Option<(u64, Instant)>,
    actual_width: Cell<f64>,
    visible_tab: Cell<Option<u64>>,
    last_scan: Instant,
    clipped: Cell<Option<(i32, i32, i32, i32, i32, i32)>>,
    pub error: Option<String>,
}
impl Default for Dock {
    fn default() -> Self {
        Self {
            clipped: Cell::new(None),
            entries: vec![],
            ignored: vec![],
            pending: None,
            desired_width: 450.0,
            context_tab: None,
            actual_width: Cell::new(0.0),
            visible_tab: Cell::new(None),
            last_scan: Instant::now() - Duration::from_secs(2),
            error: None,
        }
    }
}
struct Scan {
    pid: u32,
    found: Vec<HWND>,
}
unsafe extern "system" fn scan_window(window: HWND, param: LPARAM) -> BOOL {
    let scan = unsafe { &mut *(param.0 as *mut Scan) };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    if pid == scan.pid {
        let mut title = [0u16; 2048];
        let count = unsafe { GetWindowTextW(window, &mut title) };
        if String::from_utf16_lossy(&title[..count.max(0) as usize]).starts_with("DevTools - ") {
            scan.found.push(window);
        }
    }
    BOOL(1)
}
fn windows_for(pid: u32) -> Vec<HWND> {
    let mut scan = Scan { pid, found: vec![] };
    unsafe {
        let _ = EnumWindows(Some(scan_window), LPARAM((&mut scan as *mut Scan) as isize));
    }
    scan.found
}
fn browser_pid(view: &WebView) -> Option<u32> {
    let mut pid = 0;
    unsafe {
        view.webview().BrowserProcessId(&mut pid).ok()?;
    }
    (pid > 0).then_some(pid)
}
fn valid(entry: &Entry) -> bool {
    let mut pid = 0;
    unsafe {
        IsWindow(Some(entry.window)).as_bool() && {
            GetWindowThreadProcessId(entry.window, Some(&mut pid));
            pid == entry.pid && GetParent(entry.window).ok() == Some(entry.root)
        }
    }
}
fn close(entry: &Entry) {
    if valid(entry) {
        unsafe {
            let _ = PostMessageW(
                Some(entry.window),
                WM_CLOSE,
                Default::default(),
                Default::default(),
            );
        }
    }
}
const FRAME_BITS: u32 = WS_POPUP.0
    | WS_CAPTION.0
    | WS_THICKFRAME.0
    | WS_SYSMENU.0
    | WS_MINIMIZEBOX.0
    | WS_MAXIMIZEBOX.0;
unsafe fn borderless(window: HWND) -> bool {
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_STYLE);
        let ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let next =
            ((style as u32 & !FRAME_BITS) | WS_CHILD.0 | WS_CLIPSIBLINGS.0 | WS_CLIPCHILDREN.0)
                as isize;
        let next_ex = (ex as u32 & !(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0)) as isize;
        if style != next {
            SetWindowLongPtrW(window, GWL_STYLE, next);
        }
        if ex != next_ex {
            SetWindowLongPtrW(window, GWL_EXSTYLE, next_ex);
        }
        style != next || ex != next_ex
    }
}
fn attach(window: HWND, pid: u32, tab: u64, root: HWND) -> Result<Entry, String> {
    unsafe {
        // Only attach our WebView2 process, and never force another DPI mode.
        let mut owner = 0;
        GetWindowThreadProcessId(window, Some(&mut owner));
        if owner != pid {
            return Err("Narzędzia należą do innego procesu.".into());
        }
        if !AreDpiAwarenessContextsEqual(
            GetWindowDpiAwarenessContext(root),
            GetWindowDpiAwarenessContext(window),
        )
        .as_bool()
        {
            return Err("System używa różnych trybów DPI dla okna i inspektora. Narzędzia pozostają w osobnym oknie.".into());
        }
        let old_style = GetWindowLongPtrW(window, GWL_STYLE);
        let old_ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
        borderless(window);
        let _ = SetParent(window, Some(root));
        if GetParent(window).ok() != Some(root) {
            SetWindowLongPtrW(window, GWL_STYLE, old_style);
            SetWindowLongPtrW(window, GWL_EXSTYLE, old_ex);
            return Err("Nie udało się osadzić narzędzi w oknie Orbit.".into());
        }
        let _ = SetWindowPos(
            window,
            Some(HWND_TOP),
            0,
            0,
            400,
            500,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    Ok(Entry {
        window,
        pid,
        tab,
        root,
    })
}
impl Dock {
    pub fn has(&self, tab: u64) -> bool {
        self.entries.iter().any(|e| e.tab == tab && valid(e))
            || self.pending.as_ref().is_some_and(|p| p.tab == tab)
    }
    pub fn state(&self) -> Value {
        let entry = self
            .entries
            .iter()
            .find(|e| Some(e.tab) == self.visible_tab.get() && valid(e));
        json!({"open":self.actual_width.get()>0.0,"docked":entry.is_some(),"tabId":self.visible_tab.get(),
            "width":self.actual_width.get(),"pending":self.pending.is_some(),"error":self.error,
            "ownedParent":entry.is_some_and(valid),"surfaceClipped":self.clipped.get().is_some(),"framed":entry.is_some_and(|e|unsafe{GetWindowLongPtrW(e.window,GWL_STYLE) as u32 & WS_CAPTION.0 != 0})})
    }
    pub fn remove(&mut self, tab: u64) {
        for e in self.entries.iter().filter(|e| e.tab == tab) {
            close(e);
        }
        self.entries.retain(|e| e.tab != tab);
        if self.pending.as_ref().is_some_and(|p| p.tab == tab) {
            self.pending = None;
        }
    }
}
impl Drop for Dock {
    fn drop(&mut self) {
        for entry in &self.entries {
            close(entry);
        }
    }
}

impl Engine {
    pub fn inspector_width15(&self) -> f64 {
        if self.immersive23() {
            return 0.0;
        }
        if (!self.extra.inspector.has(self.active) && !self.dev_open23())
            || self
                .app_panel
                .as_ref()
                .is_some_and(|p| p.ready && !p.drawer && !popup_route(&p.route))
        {
            return 0.0;
        }
        if self
            .active_tab()
            .is_none_or(|t| t.view.is_none() || t.frozen)
        {
            return 0.0;
        }
        let size = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());
        let available =
            (size.width - self.rail() - self.panel_width() - self.app_width() - 320.0).max(0.0);
        if available < 240.0 {
            return 0.0;
        }
        self.extra
            .inspector
            .desired_width
            .clamp(320.0, 900.0)
            .min(available)
    }
    pub fn layout_inspector15(&self) {
        let width = self.inspector_width15();
        let dock = &self.extra.inspector;
        dock.actual_width.set(width);
        dock.visible_tab.set((width > 0.0).then_some(self.active));
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(scale);
        // The root WebView is a full-window compositor surface. Give the native
        // inspector its own opening instead of relying on cross-process z-order.
        let clipping = (width > 0.0
            && dock
                .entries
                .iter()
                .any(|e| e.tab == self.active && valid(e)))
        .then(|| {
            (
                (size.width * scale).round() as i32,
                (size.height * scale).round() as i32,
                ((size.width - width + 6.0) * scale).round() as i32,
                ((self.height() + self.download_edge() + 38.0) * scale).round() as i32,
                ((size.width - self.download_edge()) * scale).round() as i32,
                ((size.height - self.shelf_height() - self.download_edge()) * scale).round() as i32,
            )
        });
        if clipping != dock.clipped.get() {
            unsafe {
                if let Some((w, h, x, y, r, b)) = clipping {
                    let full = CreateRectRgn(0, 0, w, h);
                    let hole = CreateRectRgn(x, y, r, b);
                    if !full.is_invalid() && !hole.is_invalid() {
                        CombineRgn(Some(full), Some(full), Some(hole), RGN_DIFF);
                        if SetWindowRgn(self.chrome.hwnd(), Some(full), true) == 0 {
                            let _ = DeleteObject(full.into());
                        }
                    } else if !full.is_invalid() {
                        let _ = DeleteObject(full.into());
                    }
                    if !hole.is_invalid() {
                        let _ = DeleteObject(hole.into());
                    }
                } else {
                    SetWindowRgn(self.chrome.hwnd(), None, true);
                }
            }
            dock.clipped.set(clipping);
        }
        for e in &dock.entries {
            if !valid(e) {
                continue;
            }
            unsafe {
                let visible = width > 0.0 && e.tab == self.active;
                if visible {
                    let x = (size.width - width + 6.0) * scale;
                    let y = (self.height() + self.download_edge() + 38.0) * scale;
                    let w = (width - 6.0 - self.download_edge()).max(1.0) * scale;
                    let h = (size.height
                        - self.height()
                        - 38.0
                        - self.shelf_height()
                        - 2.0 * self.download_edge())
                    .max(1.0)
                        * scale;
                    let frame_changed = borderless(e.window);
                    // Chromium paints its own caption even when WS_CAPTION is absent.
                    // Expose only the client area and place that area below our header.
                    let mut rect = RECT::default();
                    let mut client = RECT::default();
                    let mut origin = POINT::default();
                    let _ = GetWindowRect(e.window, &mut rect);
                    let _ = GetClientRect(e.window, &mut client);
                    let _ = ClientToScreen(e.window, &mut origin);
                    let left = (origin.x - rect.left).max(0);
                    let measured_top = (origin.y - rect.top).max(0);
                    let top = if measured_top > 0 {
                        measured_top
                    } else {
                        (32.0 * scale).round() as i32
                    };
                    let right = (rect.right - rect.left - client.right - left).max(0);
                    let bottom = (rect.bottom - rect.top - client.bottom - measured_top).max(0);
                    let crop =
                        CreateRectRgn(left, top, left + w.round() as i32, top + h.round() as i32);
                    if !crop.is_invalid() && SetWindowRgn(e.window, Some(crop), true) == 0 {
                        let _ = DeleteObject(crop.into());
                    }

                    let _ = SetWindowPos(
                        e.window,
                        Some(HWND_TOP),
                        x.round() as i32 - left,
                        y.round() as i32 - top,
                        w.round() as i32 + left + right,
                        h.round() as i32 + top + bottom,
                        SWP_NOACTIVATE
                            | SWP_SHOWWINDOW
                            | if frame_changed {
                                SWP_FRAMECHANGED
                            } else {
                                SET_WINDOW_POS_FLAGS(0)
                            },
                    );
                } else {
                    let _ = ShowWindow(e.window, SW_HIDE);
                }
            }
        }
    }
    pub fn devtools_tick15(&mut self) {
        if self.extra.inspector.last_scan.elapsed() < Duration::from_millis(160) {
            return;
        }
        self.extra.inspector.last_scan = Instant::now();
        let alive: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.view.is_some() && !t.frozen)
            .map(|t| t.id)
            .collect();
        let mut changed = false;
        self.extra.inspector.entries.retain(|e| {
            let keep = alive.contains(&e.tab) && valid(e);
            if !keep {
                close(e);
                changed = true;
            }
            keep
        });
        let pid = browser_pid(&self.chrome);
        let discover = self.extra.inspector.pending.is_some()
            || self
                .extra
                .inspector
                .context_tab
                .is_some_and(|(_, t)| t.elapsed() < Duration::from_secs(15));
        if let Some(pid) = pid.filter(|_| discover) {
            for window in windows_for(pid) {
                if self.extra.inspector.ignored.contains(&window) {
                    continue;
                }
                let requested = self
                    .extra
                    .inspector
                    .pending
                    .as_ref()
                    .filter(|p| p.pid == pid)
                    .map(|p| p.tab)
                    .or_else(|| {
                        self.extra
                            .inspector
                            .context_tab
                            .filter(|(_, t)| t.elapsed() < Duration::from_secs(15))
                            .map(|(id, _)| id)
                    });
                let tab = requested.unwrap_or(self.active);
                if !alive.contains(&tab) {
                    continue;
                }
                let root = unsafe { GetAncestor(self.chrome.hwnd(), GA_ROOT) };
                match attach(window, pid, tab, root) {
                    Ok(entry) => {
                        for previous in &self.extra.inspector.entries {
                            close(previous);
                        }
                        self.extra.inspector.entries.clear();
                        self.extra.inspector.entries.push(entry);
                        self.extra.inspector.error = None;
                    }
                    Err(error) => {
                        self.extra.inspector.ignored.push(window);
                        self.extra.inspector.error = Some(error.clone());
                        self.notice(&error);
                    }
                }
                self.extra.inspector.pending = None;
                self.extra.inspector.context_tab = None;
                changed = true;
            }
        }
        if self
            .extra
            .inspector
            .pending
            .as_ref()
            .is_some_and(|p| p.since.elapsed() > Duration::from_secs(6))
        {
            self.extra.inspector.pending = None;
            self.extra.inspector.error = Some("Nie udało się przygotować inspektora.".into());
            changed = true;
        }
        if !changed && !self.extra.inspector.entries.is_empty() {
            self.layout_inspector15();
        }
        if changed {
            self.layout();
            self.broadcast();
        }
    }
    pub fn action15(&mut self, action: &str, value: &Value) -> bool {
        if self.theme_action15(action, value) || self.group_action15(action, value) {
            return true;
        }
        match action {
            "devtools" | "devtools-console" | "inspect-element" => {
                if self.extra.capture_pending
                    || self.extra.capture.selecting
                    || self.extra.flash_until.is_some()
                {
                    self.cancel_capture14(true);
                }
                self.close_app();
                if action == "devtools" && self.extra.inspector.has(self.active) {
                    self.extra.inspector.remove(self.active);
                    self.layout();
                    self.broadcast();
                    return true;
                }
                if let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) {
                    let core = view.webview();
                    let pid = browser_pid(view);
                    let result = unsafe { core.OpenDevToolsWindow() };
                    self.extra.capture.developer =
                        json!({"opened":result.is_ok(),"tabId":self.active,"command":action});
                    if result.is_ok() && !self.extra.inspector.has(self.active) {
                        if let Some(pid) = pid {
                            self.extra.inspector.pending = Some(Pending {
                                tab: self.active,
                                pid,
                                since: Instant::now(),
                            });
                        }
                    }
                    if action == "inspect-element" {
                        use webview2_com::CallDevToolsProtocolMethodCompletedHandler as Handler;
                        let next = core.clone();
                        unsafe {
                            let _=core.CallDevToolsProtocolMethod(windows::core::w!("DOM.enable"),windows::core::w!("{}"),&Handler::create(Box::new(move|status,_|{
                            if status.is_ok(){let _=next.CallDevToolsProtocolMethod(windows::core::w!("Overlay.setInspectMode"),windows::core::w!("{\"mode\":\"searchForNode\",\"highlightConfig\":{\"showInfo\":true,\"contentColor\":{\"r\":80,\"g\":130,\"b\":240,\"a\":0.3}}}"),&Handler::create(Box::new(|_,_|Ok(()))));}Ok(())
                        })));
                        }
                    }
                } else {
                    self.notice("Otwórz stronę internetową, aby ją zbadać.");
                }
            }
            "devtools-close" => self.extra.inspector.remove(self.active),
            "devtools-width" => {
                if let Some(width) = value.as_f64().filter(|v| v.is_finite()) {
                    self.extra.inspector.desired_width = width.clamp(320.0, 900.0);
                }
            }
            _ => return false,
        }
        self.layout();
        self.broadcast();
        true
    }
}
