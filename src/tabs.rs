use super::*;
use image::{ImageReader, codecs::jpeg::JpegEncoder};
use std::io::Cursor;
pub struct ResizeDrag {
    edge: String,
    x: f64,
    y: f64,
    size: winit::dpi::PhysicalSize<u32>,
    position: winit::dpi::PhysicalPosition<i32>,
}

pub fn resize_direction(s: &str) -> Option<winit::window::ResizeDirection> {
    use winit::window::ResizeDirection::*;
    Some(match s {
        "n" => North,
        "s" => South,
        "e" => East,
        "w" => West,
        "ne" => NorthEast,
        "nw" => NorthWest,
        "se" => SouthEast,
        "sw" => SouthWest,
        _ => return None,
    })
}
// Decode only bounded raster images. SVG/HTML and arbitrary paths are never served.
pub fn jpeg(bytes: &[u8], width: u32) -> Result<Vec<u8>, String> {
    if bytes.len() > 24 * 1024 * 1024 {
        return Err("Obraz jest za duży. Wybierz plik do 24 MB.".into());
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Nie można odczytać obrazu.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12000);
    limits.max_image_height = Some(12000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|_| "Wybierz poprawny obraz PNG, JPEG lub WebP (do 12 000 px).")?;
    let image = image.thumbnail(width, width).to_rgb8();
    let mut output = Vec::new();
    JpegEncoder::new_with_quality(&mut output, 82)
        .encode_image(&image)
        .map_err(|_| "Nie można przygotować obrazu.")?;
    Ok(output)
}
impl Engine {
    pub fn resize_begin(&mut self, value: &Value) {
        let edge = value["edge"].as_str().unwrap_or("");
        if self.window.is_maximized() || resize_direction(edge).is_none() {
            return;
        }
        if let (Some(x), Some(y), Ok(position)) = (
            value["x"].as_f64(),
            value["y"].as_f64(),
            self.window.outer_position(),
        ) {
            self.resize_drag = Some(ResizeDrag {
                edge: edge.into(),
                x,
                y,
                size: self.window.inner_size(),
                position,
            });
        }
    }
    pub fn resize_move(&mut self, value: &Value) {
        let Some(drag) = &self.resize_drag else {
            return;
        };
        let (Some(x), Some(y)) = (value["x"].as_f64(), value["y"].as_f64()) else {
            return;
        };
        let scale = self.window.scale_factor();
        let dx = ((x - drag.x) * scale).clamp(-32000.0, 32000.0);
        let dy = ((y - drag.y) * scale).clamp(-32000.0, 32000.0);
        let width = (drag.size.width as f64
            + if drag.edge.contains('e') {
                dx
            } else if drag.edge.contains('w') {
                -dx
            } else {
                0.0
            })
        .clamp(800.0 * scale, 16000.0) as u32;
        let height = (drag.size.height as f64
            + if drag.edge.contains('s') {
                dy
            } else if drag.edge.contains('n') {
                -dy
            } else {
                0.0
            })
        .clamp(560.0 * scale, 16000.0) as u32;
        let position = winit::dpi::PhysicalPosition::new(
            drag.position.x
                + if drag.edge.contains('w') {
                    drag.size.width as i32 - width as i32
                } else {
                    0
                },
            drag.position.y
                + if drag.edge.contains('n') {
                    drag.size.height as i32 - height as i32
                } else {
                    0
                },
        );
        if drag.edge.contains('w') || drag.edge.contains('n') {
            self.window.set_outer_position(position);
        }
        let _ = self
            .window
            .request_inner_size(winit::dpi::PhysicalSize::new(width, height));
    }
    pub fn import_wallpaper(&mut self, path: &std::path::Path) {
        let result = (|| {
            let meta = std::fs::metadata(path).map_err(|_| "Nie można odczytać pliku.")?;
            if !meta.is_file() || meta.len() > 24 * 1024 * 1024 {
                return Err("Wybierz obraz do 24 MB.".into());
            }
            let bytes = std::fs::read(path).map_err(|_| "Nie można odczytać pliku.")?;
            let bytes = jpeg(&bytes, 2560)?;
            std::fs::write(self.store.dir.join("wallpaper.jpg"), &bytes)
                .map_err(|_| "Nie można zapisać tapety.")?;
            assets::put_image("wallpaper".into(), bytes);
            Ok::<_, String>(())
        })();
        match result {
            Ok(()) => {
                self.store.preferences.wallpaper = "custom".into();
                self.save("preferences", &self.store.preferences);
                Self::eval_safe(
                    &self.chrome,
                    &format!("window.__orbitWallpaperVersion={};", now()),
                );
                self.broadcast();
            }
            Err(e) => self.notice(&e),
        }
    }
    pub fn capture_tab(&mut self, id: u64, freeze: bool) {
        let active = self.active;
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        // Hidden WebView2 controllers never finish CapturePreview, so a capture
        // started just before switching tabs would stay pending forever.
        if id != active && tab.url != "orbit://newtab" {
            tab.capture_pending = false;
        }
        if tab.capture_pending || tab.loading || tab.frozen {
            return;
        }
        // A hidden WebView2 never completes CapturePreview, which used to leave
        // background tabs stuck in "capture pending" so they could not be frozen.
        if id != active && tab.url != "orbit://newtab" {
            if freeze && tab.freeze_pending {
                if tab.thumbnail {
                    assets::copy_image(&format!("tab-{id}"), format!("frozen-{id}"));
                }
                let url = tab.url.clone();
                self.freeze_check(id, &url);
            }
            return;
        }
        let view = if tab.url == "orbit://newtab" {
            &self.chrome
        } else if let Some(v) = &tab.view {
            v
        } else {
            return;
        };
        tab.capture_pending = true;
        if !native::capture(view, id, tab.url.clone(), freeze, self.proxy.clone()) {
            tab.capture_pending = false;
            tab.freeze_pending = false;
            if freeze {
                self.notice("Nie udało się zapisać podglądu. Karta nadal działa.");
            }
        }
    }
    pub fn captured(&mut self, id: u64, url: &str, freeze: bool, result: Result<Vec<u8>, String>) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.capture_pending = false;
        if freeze && !tab.freeze_pending {
            return;
        }
        if tab.url != url || tab.loading {
            tab.freeze_pending = false;
            return;
        }
        let bytes = match result {
            Ok(b) => b,
            Err(_) => {
                tab.freeze_pending = false;
                if freeze {
                    self.notice("Nie udało się zapisać podglądu. Karta nadal działa.");
                }
                self.broadcast();
                return;
            }
        };
        if freeze && tab.freeze_pending {
            assets::put_image(format!("frozen-{id}"), bytes);
            let url = url.to_owned();
            self.freeze_check(id, &url);
        } else {
            assets::put_image(format!("tab-{id}"), bytes);
            tab.thumbnail = true;
            // Small in-memory previews are capped at 32. Frozen images belong to their tabs.
            let mut old = self
                .tabs
                .iter()
                .filter(|t| t.thumbnail && t.id != id)
                .map(|t| (t.id, t.last_active))
                .collect::<Vec<_>>();
            old.sort_by_key(|t| t.1);
            while old.len() >= 32 {
                let (old_id, _) = old.remove(0);
                assets::remove_image(&format!("tab-{old_id}"));
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == old_id) {
                    t.thumbnail = false;
                }
            }
        }
        self.broadcast();
    }
    fn freeze_check(&mut self, id: u64, url: &str) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        let Some(view) = &tab.view else {
            tab.freeze_pending = false;
            return;
        };
        let p = self.proxy.clone();
        let url = url.to_owned();
            let check = features20::SAFE_CHECK;
        if view
            .evaluate_script_with_callback(check, move |s| {
                let safe = serde_json::from_str::<bool>(&s).unwrap_or(false);
                let _ = p.send_event(Event::FreezeChecked(id, url.clone(), safe));
            })
            .is_err()
        {
            tab.freeze_pending = false;
        }
    }
    pub fn freeze_tab(&mut self, id: u64) {
        if self.extra.split.is_some_and(|p| p.contains(&id)) {
            self.extra.split = None;
            self.layout();
        }
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        if tab.frozen || tab.freeze_pending {
            return;
        }
        if id != self.active {
            tab.capture_pending = false;
        }
        if tab.loading
            || tab.capture_pending
            || tab.protected
            || tab.view.is_none()
            || !self.operations.borrow().is_empty()
        {
            self.notice("Poczekaj na załadowanie strony i zakończenie pobierania. Chronione karty pozostają aktywne.");
            return;
        }
        if tab.view.as_ref().is_some_and(native::audio_playing) {
            self.notice("Zatrzymaj odtwarzanie dźwięku przed zamrożeniem.");
            return;
        }
        if let Some(view) = &tab.view {
            native::resume(view);
        }
        tab.freeze_pending = true;
        self.capture_tab(id, true);
        self.broadcast();
    }
    pub fn freeze_checked(&mut self, id: u64, url: &str, safe: bool) {
        let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.url == url && t.freeze_pending)
        else {
            return;
        };
        tab.freeze_pending = false;
        if safe
            && !tab.loading
            && !tab.protected
            && self.operations.borrow().is_empty()
            && !tab.view.as_ref().is_some_and(native::audio_playing)
        {
            tab.view.take();
            tab.frozen = true;
            tab.discarded = true;
            tab.sleeping = false;
            tab.suspend_pending = false;
            tab.loading = false;
            tab.error = None;
            self.extensions.release();
        } else {
            assets::remove_image(&format!("frozen-{id}"));
            tab.form_protected = true;
            self.notice(
                "Karta może zawierać niewysłaną treść lub odtwarzać dźwięk. Została zachowana.",
            );
        }
        self.layout();
        self.broadcast();
    }
    pub fn thaw_tab(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && t.frozen) else {
            return;
        };
        tab.frozen = false;
        tab.thawing = true;
        self.select(id);
        self.broadcast();
    }
    pub fn show_tab_popup(&mut self, kind: &str, value: &Value) {
        let id = value["id"].as_u64().unwrap_or(self.active);
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        if kind == "tab-preview"
            && self
                .app_panel
                .as_ref()
                .is_some_and(|p| p.route != "tab-preview")
        {
            return;
        }
        if kind == "tab-context" {
            self.close_app();
        }
        self.context_tab = id;
        self.tab_anchor = (
            value["x"].as_f64().unwrap_or(70.0) * self.css23(),
            value["y"].as_f64().unwrap_or(44.0) * self.css23(),
        );
        if kind == "tab-preview" {
            self.capture_tab(id, false);
            self.tab_preview29();
        }
        self.open_app(&format!("orbit://{kind}"), false);
    }
    pub fn tab_command(&mut self, value: &Value) {
        let id = value["id"].as_u64().unwrap_or(self.context_tab);
        let command = value["command"].as_str().unwrap_or("");
        self.close_app();
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        match command {
            "split" => {
                self.context_tab = id;
                self.open_app("orbit://split-picker", false);
            }
            "group" => {
                self.context_tab = id;
                self.extra.edit_group = self.tabs[index].group;
                self.open_app("orbit://group-edit", false);
            }
            "private" => {
                let url = self.tabs[index].url.clone();
                self.open_private(Some(&url));
            }
            "freeze" => self.freeze_tab(id),
            "thaw" => self.thaw_tab(id),
            "new-right" | "duplicate" => {
                let url = if command == "duplicate" {
                    self.tabs[index].url.clone()
                } else {
                    "orbit://newtab".into()
                };
                self.new_tab(url);
                if let Some(new) = self.tabs.pop() {
                    self.tabs.insert((index + 1).min(self.tabs.len()), new);
                }
            }
            "reload" => {
                if self.tabs[index].frozen {
                    self.thaw_tab(id);
                } else if let Some(v) = &self.tabs[index].view {
                    let _ = v.reload();
                }
            }
            "mute" => {
                let tab = &mut self.tabs[index];
                tab.muted = !tab.muted;
                if let Some(v) = &tab.view {
                    native::mute(v, tab.muted);
                }
            }
            "pin" => {
                let mut tab = self.tabs.remove(index);
                tab.pinned = !tab.pinned;
                tab.protected = tab.pinned;
                let position = self.tabs.iter().take_while(|t| t.pinned).count();
                self.tabs.insert(position, tab);
            }
            "bookmark" => {
                self.select(id);
                self.edit_bookmark();
            }
            "move-left" if index > 0 => self.tabs.swap(index, index - 1),
            "move-right" if index + 1 < self.tabs.len() => self.tabs.swap(index, index + 1),
            "close" => self.close_tab(id),
            "close-others" | "close-right" => {
                let ids = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| {
                        t.id != id && !t.pinned && (command == "close-others" || *i > index)
                    })
                    .map(|(_, t)| t.id)
                    .collect::<Vec<_>>();
                for id in ids {
                    self.close_tab(id);
                }
            }
            "restore" => {
                if let Some(url) = self.closed_tabs.pop() {
                    self.new_tab(url);
                }
            }
            _ => {}
        }
        self.broadcast();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_markup_and_oversized_images() {
        assert!(jpeg(b"<svg onload='alert(1)'/>", 320).is_err());
        assert!(jpeg(&vec![0; 24 * 1024 * 1024 + 1], 320).is_err());
    }
    #[test]
    fn bounds_previews() {
        let image = image::RgbImage::new(1200, 800);
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let result = jpeg(png.get_ref(), 320).unwrap();
        let result = image::load_from_memory(&result).unwrap();
        assert_eq!(result.width(), 320);
        assert!(result.height() <= 320);
    }
    #[test]
    fn resize_all_edges() {
        for d in ["n", "s", "e", "w", "ne", "nw", "se", "sw"] {
            assert!(resize_direction(d).is_some());
        }
        assert!(resize_direction("bad").is_none());
    }
}
