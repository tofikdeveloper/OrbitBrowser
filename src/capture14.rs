use super::*;
use base64::Engine as _;
use image::{GenericImageView, ImageReader};
use std::io::Cursor;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows::{
    Win32::{
        Foundation::HGLOBAL,
        System::Com::{
            STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET, StructuredStorage::CreateStreamOnHGlobal,
        },
    },
    core::{HSTRING, Interface},
};
#[derive(Default)]
pub struct Session {
    pub selecting: bool,
    pub rect: [f64; 4],
    pub selection: [f64; 4],
    pub source_size: (u32, u32),
    pub subjects: Vec<(u64, String)>,
    pub expected: usize,
    pub layers: Vec<Option<(Vec<u8>, [u32; 4])>>,
    pub started: Option<Instant>,
    pub developer: Value,
}
pub fn background(view: &WebView, transparent: bool, dark: bool) {
    unsafe {
        if let Ok(c) = view.controller().cast::<ICoreWebView2Controller2>() {
            let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: if transparent { 0 } else { 255 },
                R: if dark { 29 } else { 248 },
                G: if dark { 30 } else { 248 },
                B: if dark { 34 } else { 249 },
            });
        }
    }
}
fn media_pause(view: &WebView) {
    let _=view.evaluate_script("(()=>{if(window.__orbitCaptureMedia)return;window.__orbitCaptureMedia=[...document.querySelectorAll('video,audio')].filter(e=>!e.paused);for(const e of window.__orbitCaptureMedia)e.pause();})()");
}
fn media_resume(view: &WebView) {
    let _=view.evaluate_script("(()=>{const list=window.__orbitCaptureMedia||[];delete window.__orbitCaptureMedia;for(const e of list)if(e instanceof HTMLMediaElement&&e.isConnected)e.play().catch(()=>{});})()");
}
fn pause(view: &WebView, generation: u64, id: u64, proxy: EventLoopProxy<Event>) {
    unsafe {
        let core = view.webview();
        let next = core.clone();
        let fail = proxy.clone();
        let p = proxy.clone();
        if core
            .CallDevToolsProtocolMethod(
                windows::core::w!("Debugger.enable"),
                windows::core::w!("{}"),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, _| {
                    if status.is_err() {
                        let _ = p.send_event(Event::CaptureSuspended(generation, id, false));
                        return Ok(());
                    }
                    let done = p.clone();
                    if next
                        .CallDevToolsProtocolMethod(
                            windows::core::w!("Debugger.pause"),
                            windows::core::w!("{}"),
                            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                                move |result, _| {
                                    let _ = done.send_event(Event::CaptureSuspended(
                                        generation,
                                        id,
                                        result.is_ok(),
                                    ));
                                    Ok(())
                                },
                            )),
                        )
                        .is_err()
                    {
                        let _ = p.send_event(Event::CaptureSuspended(generation, id, false));
                    }
                    Ok(())
                })),
            )
            .is_err()
        {
            let _ = fail.send_event(Event::CaptureSuspended(generation, id, false));
        }
    }
}
fn resume_script(view: &WebView) {
    unsafe {
        let core = view.webview();
        let next = core.clone();
        let _ = core.CallDevToolsProtocolMethod(
            windows::core::w!("Debugger.resume"),
            windows::core::w!("{}"),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, _| {
                let _ = next.CallDevToolsProtocolMethod(
                    windows::core::w!("Debugger.disable"),
                    windows::core::w!("{}"),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
                Ok(())
            })),
        );
    }
}
fn lifecycle(view: &WebView, state: &str) {
    unsafe {
        let _ = view.webview().CallDevToolsProtocolMethod(
            windows::core::w!("Page.setWebLifecycleState"),
            &HSTRING::from(json!({"state":state}).to_string()),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}
fn request(view: &WebView, generation: u64, index: usize, proxy: EventLoopProxy<Event>) {
    unsafe {
        let Ok(stream) = CreateStreamOnHGlobal(HGLOBAL::default(), true) else {
            let _ = proxy.send_event(Event::CaptureLayer(
                generation,
                index,
                Err("Nie można przygotować zrzutu.".into()),
            ));
            return;
        };
        let buffer = stream.clone();
        let p = proxy.clone();
        let result = view.webview().CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &CapturePreviewCompletedHandler::create(Box::new(move |status| {
                let result = (|| {
                    status?;
                    let mut stat = STATSTG::default();
                    buffer.Stat(&mut stat, STATFLAG_NONAME)?;
                    if stat.cbSize > 32 * 1024 * 1024 {
                        return Err(windows::core::Error::from_hresult(
                            windows::Win32::Foundation::E_FAIL,
                        ));
                    }
                    let mut bytes = vec![0; stat.cbSize as usize];
                    buffer.Seek(0, STREAM_SEEK_SET, None)?;
                    let mut offset = 0;
                    while offset < bytes.len() {
                        let mut read = 0;
                        buffer
                            .Read(
                                bytes[offset..].as_mut_ptr().cast(),
                                (bytes.len() - offset) as u32,
                                Some(&mut read),
                            )
                            .ok()?;
                        if read == 0 {
                            break;
                        }
                        offset += read as usize;
                    }
                    bytes.truncate(offset);
                    Ok(bytes)
                })();
                let _ = p.send_event(Event::CaptureLayer(
                    generation,
                    index,
                    result.map_err(|_| "Nie udało się przechwycić strony.".into()),
                ));
                Ok(())
            })),
        );
        if result.is_err() {
            let _ = proxy.send_event(Event::CaptureLayer(
                generation,
                index,
                Err("Ta strona nie udostępniła obrazu.".into()),
            ));
        }
    }
}
fn effect_ms() -> u64 {
    if std::env::var_os("ORBIT_TEST_DATA").is_some() {
        if let Ok(value) = std::env::var("ORBIT_TEST_CAPTURE_EFFECT_MS") {
            if let Ok(ms) = value.parse::<u64>() {
                return ms.clamp(650, 4000);
            }
        }
    }
    650
}
fn decode(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Niepoprawny obraz strony.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map_err(|_| "Nie można odczytać obrazu strony.".into())
}
fn compose(
    size: (u32, u32),
    layers: Vec<(Vec<u8>, [u32; 4])>,
    crop: Option<[u32; 4]>,
    dark: bool,
) -> Result<Vec<u8>, String> {
    if size.0 == 0 || size.1 == 0 || size.0 as u64 * size.1 as u64 > 40_000_000 {
        return Err("Widok strony jest zbyt duży.".into());
    }
    let mut image = image::RgbaImage::from_pixel(
        size.0,
        size.1,
        if dark {
            image::Rgba([29, 30, 34, 255])
        } else {
            image::Rgba([248, 248, 249, 255])
        },
    );
    for (bytes, rect) in layers {
        let mut layer = decode(&bytes)?;
        if let Some(c) = crop {
            if c[0] + c[2] > layer.width() || c[1] + c[3] > layer.height() {
                return Err("Zmieniono rozmiar widoku. Spróbuj ponownie.".into());
            }
            layer = layer.crop_imm(c[0], c[1], c[2], c[3]);
        }
        let layer = if layer.dimensions() != (rect[2], rect[3]) {
            layer.resize_exact(rect[2], rect[3], image::imageops::FilterType::Triangle)
        } else {
            layer
        };
        image::imageops::overlay(&mut image, &layer, rect[0] as i64, rect[1] as i64);
    }
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| "Nie można przygotować PNG.")?;
    Ok(png.into_inner())
}
impl Engine {
    pub fn capture_area14(&self) -> [f64; 4] {
        let s = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());
        let x = self.rail() + self.panel_width() + self.app_width() + self.download_edge();
        [
            x,
            self.height() + self.download_edge(),
            (s.width - x - self.download_edge() - self.inspector_width15()).max(1.0),
            (s.height - self.height() - self.shelf_height() - 2.0 * self.download_edge()).max(1.0),
        ]
    }
    pub fn start_capture(&mut self) {
        if self.extra.capture_pending
            || self.extra.capture.selecting
            || self.extra.flash_until.is_some()
        {
            return;
        }
        self.close_app();
        self.extra.capture_generation += 1;
        let generation = self.extra.capture_generation;
        self.extra.capture_pending = true;
        self.extra.toast_until = None;
        self.extra.capture.started = Some(Instant::now());
        self.extra.capture.rect = self.capture_area14();
        self.extra.capture.subjects.clear();
        self.extra.capture.layers.clear();
        let rect = self.extra.capture.rect;
        let scale = self.window.scale_factor();
        let subjects = self
            .tabs
            .iter()
            .filter(|t| {
                self.extra
                    .split
                    .map(|p| p.contains(&t.id))
                    .unwrap_or(t.id == self.active)
            })
            .filter(|t| t.view.is_some() && !t.frozen && !t.loading && t.error.is_none())
            .map(|t| (t.id, t.url.clone()))
            .collect::<Vec<_>>();
        self.extra.capture.subjects = subjects.clone();
        self.extra.capture.source_size = (
            (rect[2] * scale).round().max(1.0) as u32,
            (rect[3] * scale).round().max(1.0) as u32,
        );
        if subjects.is_empty() {
            if self
                .active_tab()
                .is_none_or(|t| t.url != "orbit://newtab" && !t.frozen && t.error.is_none())
            {
                self.extra.capture_pending = false;
                self.notice("Poczekaj na załadowanie strony.");
                return;
            }
            self.extra.capture.expected = 1;
            self.extra.capture.layers.push(None);
            request(&self.chrome, generation, 0, self.proxy.clone());
        } else {
            self.extra.capture.expected = subjects.len();
            self.extra.capture.layers.resize(subjects.len(), None);
            for (i, (id, _)) in subjects.iter().enumerate() {
                if let Some(v) = self.view(*id) {
                    media_pause(v);
                    request(v, generation, i, self.proxy.clone());
                }
            }
        }
        self.broadcast();
    }
    pub fn capture_layer(
        &mut self,
        generation: u64,
        index: usize,
        result: Result<Vec<u8>, String>,
    ) {
        if generation != self.extra.capture_generation
            || !self.extra.capture_pending
            || index >= self.extra.capture.layers.len()
        {
            return;
        }
        let bytes = match result {
            Ok(b) => b,
            Err(e) => {
                self.cancel_capture14(false);
                self.notice(&e);
                return;
            }
        };
        let scale = self.window.scale_factor();
        let r = self.extra.capture.rect;
        let layer = if let Some((id, url)) = self.extra.capture.subjects.get(index) {
            let Some(tab) = self.tabs.iter().find(|t| t.id == *id && t.url == *url) else {
                self.cancel_capture14(false);
                return;
            };
            let Some(v) = &tab.view else {
                self.cancel_capture14(false);
                return;
            };
            let Ok(bounds) = v.bounds() else {
                self.cancel_capture14(true);
                return;
            };
            let pos = bounds.position.to_physical::<f64>(scale);
            let size = bounds.size.to_physical::<u32>(scale);
            [
                (pos.x - r[0] * scale).round().max(0.0) as u32,
                (pos.y - r[1] * scale).round().max(0.0) as u32,
                size.width.max(1),
                size.height.max(1),
            ]
        } else {
            [
                0,
                0,
                self.extra.capture.source_size.0,
                self.extra.capture.source_size.1,
            ]
        };
        self.extra.capture.layers[index] = Some((bytes, layer));
        if self.extra.capture.layers.iter().all(Option::is_some) {
            let layers = self
                .extra
                .capture
                .layers
                .iter_mut()
                .filter_map(Option::take)
                .collect();
            let size = self.extra.capture.source_size;
            let crop = if self.extra.capture.subjects.is_empty() {
                Some([
                    (r[0] * scale).round() as u32,
                    (r[1] * scale).round() as u32,
                    size.0,
                    size.1,
                ])
            } else {
                None
            };
            let proxy = self.proxy.clone();
            let dark = self.dark();
            std::thread::spawn(move || {
                let _ = proxy.send_event(Event::CaptureReady(
                    generation,
                    compose(size, layers, crop, dark),
                ));
            });
        }
    }
    pub fn capture_ready(&mut self, generation: u64, result: Result<Vec<u8>, String>) {
        if generation != self.extra.capture_generation || !self.extra.capture_pending {
            return;
        }
        if self.extra.capture.subjects.iter().any(|(id, url)| {
            self.tabs
                .iter()
                .find(|t| t.id == *id)
                .is_none_or(|t| t.url != *url)
        }) {
            self.cancel_capture14(true);
            return;
        }
        self.extra.capture_pending = false;
        match result.and_then(|b| capture13::checked_png(&b)) {
            Ok((png, w, h)) => {
                self.extra.capture_version = self
                    .extra
                    .capture_generation
                    .saturating_mul(2)
                    .saturating_add(1);
                self.extra.capture_size = (w, h);
                self.extra.capture.source_size = (w, h);
                self.extra.capture.selection = [0.0, 0.0, w as f64, h as f64];
                assets::put_image("capture-current".into(), png);
                self.extra.capture.selecting = true;
                self.layout();
                for (id, _) in &self.extra.capture.subjects {
                    if let Some(v) = self.view(*id) {
                        pause(v, generation, *id, self.proxy.clone());
                    }
                }
                self.open_app("orbit://capture-select", false);
            }
            Err(e) => {
                self.cancel_capture14(false);
                self.notice(&e);
            }
        }
        self.broadcast();
    }
    pub fn capture_suspended(&mut self, generation: u64, id: u64, ok: bool) {
        if let Some(v) = self.view(id) {
            if self.extra.capture.selecting
                && self
                    .extra
                    .capture
                    .subjects
                    .iter()
                    .any(|(subject, _)| *subject == id)
            {
                if generation == self.extra.capture_generation && !ok {
                    self.cancel_capture14(true);
                    self.notice("Ta strona nie pozwoliła na zatrzymanie zrzutu.");
                }
            } else {
                resume_script(v);
                native::resume(v);
                lifecycle(v, "active");
                media_resume(v);
            }
        }
    }
    pub fn resume_capture14(&self) {
        for (id, _) in &self.extra.capture.subjects {
            if let Some(v) = self.view(*id) {
                resume_script(v);
                native::resume(v);
                lifecycle(v, "active");
                media_resume(v);
            }
        }
    }
    pub fn release_capture14(&mut self, clear: bool) {
        self.extra.capture_generation += 1;
        self.extra.capture_pending = false;
        self.extra.capture.selecting = false;
        self.extra.flash_until = None;
        self.resume_capture14();
        self.extra.capture.layers.clear();
        self.extra.capture.subjects.clear();
        self.extra.capture.started = None;
        if clear {
            assets::remove_image("capture-current");
            self.extra.capture_version = 0;
        }
    }
    pub fn cancel_capture14(&mut self, clear: bool) {
        self.release_capture14(clear);
        if self
            .app_panel
            .as_ref()
            .is_some_and(|p| p.route == "capture-select")
        {
            self.close_app();
        }
        self.layout();
        self.broadcast();
    }
    pub fn capture_image_action(&mut self, action: &str, value: &Value) {
        if self.extra.capture_version == 0 {
            return;
        }
        let Some(data) = value["data"]
            .as_str()
            .and_then(|s| s.strip_prefix("data:image/png;base64,"))
        else {
            return;
        };
        if data.len() > 32 * 1024 * 1024 {
            return;
        }
        match base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| "Niepoprawny obraz.".to_string())
            .and_then(|b| capture13::checked_png(&b))
        {
            Ok((png, w, h)) => {
                if action == "capture-commit" {
                    if !self.extra.capture.selecting {
                        return;
                    }
                    let size = self.extra.capture.source_size;
                    let mut r = [0.0, 0.0, size.0 as f64, size.1 as f64];
                    if let Some(a) = value["rect"].as_array().filter(|a| a.len() == 4) {
                        let v = a.iter().filter_map(Value::as_f64).collect::<Vec<_>>();
                        if v.len() == 4
                            && v.iter().all(|n| n.is_finite())
                            && v[0] >= 0.0
                            && v[1] >= 0.0
                            && v[2] > 0.0
                            && v[3] > 0.0
                            && v[0] + v[2] <= size.0 as f64 + 1.0
                            && v[1] + v[3] <= size.1 as f64 + 1.0
                        {
                            r.copy_from_slice(&v);
                        }
                    }
                    self.extra.capture.selection = r;
                    if self.copy_captures25() {
                        self.copy_capture25(&png, true);
                    }
                    assets::put_image("capture-current".into(), png);
                    self.extra.capture_version += 1;
                    self.extra.capture_size = (w, h);
                    self.extra.capture.selecting = false;
                    self.resume_capture14();
                    self.extra.flash_until = Some(
                        Instant::now()
                            + Duration::from_millis(if self.motion13() { effect_ms() } else { 1 }),
                    );
                    self.layout();
                } else {
                    let path = if std::env::var_os("ORBIT_TEST_DATA").is_some() {
                        value["testPath"]
                            .as_str()
                            .map(PathBuf::from)
                            .filter(|p| p.starts_with(&self.store.dir))
                    } else {
                        None
                    }
                    .or_else(|| capture13::pick_save(&self.chrome));
                    if let Some(path) = path {
                        match std::fs::write(path, png) {
                            Ok(()) => self.notice("Zapisano zrzut PNG"),
                            Err(_) => self.notice("Nie można zapisać zrzutu."),
                        }
                    }
                }
            }
            Err(e) => self.notice(&e),
        }
    }
    pub fn tick14(&mut self) {
        if self.extra.capture_pending
            && self
                .extra
                .capture
                .started
                .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
        {
            self.cancel_capture14(false);
            self.notice("Nie udało się przechwycić strony. Spróbuj ponownie.");
        }
        if self.extra.capture.selecting
            && self.extra.capture.subjects.iter().any(|(id, url)| {
                self.tabs
                    .iter()
                    .find(|t| t.id == *id)
                    .is_none_or(|t| t.url != *url)
            })
        {
            self.cancel_capture14(true);
        }
        if self.extra.flash_until.is_some_and(|t| Instant::now() >= t) {
            self.extra.flash_until = None;
            self.extra.capture.subjects.clear();
            self.extra.toast_until = Some(Instant::now() + Duration::from_secs(7));
            self.open_app("orbit://capture-toast", false);
            self.layout();
            self.broadcast();
        }
        if self.extra.toast_until.is_some_and(|t| Instant::now() >= t) {
            self.extra.toast_until = None;
            self.action14("capture-dismiss", &Value::Null);
        }
    }
    pub fn action14(&mut self, action: &str, value: &Value) -> bool {
        if (self.extra.capture_pending
            || self.extra.capture.selecting
            || self.extra.flash_until.is_some())
            && matches!(
                action,
                "navigate"
                    | "new-tab"
                    | "new-tab-url"
                    | "select-tab"
                    | "close-tab"
                    | "reload"
                    | "back"
                    | "forward"
                    | "devtools"
                    | "inspect-element"
            )
        {
            self.cancel_capture14(true);
        }
        match action {
            "print" => {
                self.close_app();
                if let Some(v) = self.active_tab().and_then(|t| t.view.as_ref()) {
                    let _ = v.print();
                }
                true
            }
            "capture-dismiss" => {
                self.extra.toast_until = None;
                assets::remove_image("capture-current");
                self.extra.capture_version = 0;
                if self
                    .app_panel
                    .as_ref()
                    .is_some_and(|p| p.route == "capture-toast")
                {
                    self.close_app();
                }
                self.broadcast();
                true
            }
            _ => {
                let _ = value;
                false
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_composition() {
        assert!(compose((40000, 40000), vec![], None, false).is_err());
        let raw = compose((120, 80), vec![], None, false).unwrap();
        assert_eq!(
            image::load_from_memory(&raw).unwrap().dimensions(),
            (120, 80)
        );
    }
}
