use super::*;
use std::io::Cursor;
thread_local! {static SHORTCUT:RefCell<String>=RefCell::new("Shift+S".into());}
pub fn set_hotkey(value: &str) {
    SHORTCUT.with(|s| {
        if *s.borrow() != value {
            *s.borrow_mut() = value.into();
        }
    });
}
pub fn matches_hotkey(ctrl: bool, alt: bool, shift: bool, key: u32) -> bool {
    key == 0x53
        && shift
        && SHORTCUT.with(|s| match s.borrow().as_str() {
            "Ctrl+Shift+S" => ctrl && !alt,
            "Alt+Shift+S" => alt && !ctrl,
            _ => !ctrl && !alt,
        })
}
pub fn checked_png(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    if bytes.len() > 24 * 1024 * 1024 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Wybierz poprawny zrzut PNG do 24 MB.".into());
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| "Nie można odczytać zrzutu.")?;
    if image.width() as u64 * image.height() as u64 > 40_000_000 {
        return Err("Zrzut może mieć najwyżej 40 milionów pikseli.".into());
    }
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| "Nie można przygotować PNG.")?;
    Ok((png.into_inner(), image.width(), image.height()))
}
pub fn pick_save(view: &WebView) -> Option<PathBuf> {
    use windows::{
        Win32::{
            System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            UI::Shell::*,
        },
        core::HSTRING,
    };
    unsafe {
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog
            .SetOptions(dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)
            .ok()?;
        dialog
            .SetTitle(&HSTRING::from("Zapisz zrzut ekranu"))
            .ok()?;
        dialog
            .SetFileTypes(&[Common::COMDLG_FILTERSPEC {
                pszName: windows::core::w!("Obraz PNG"),
                pszSpec: windows::core::w!("*.png"),
            }])
            .ok()?;
        dialog.SetDefaultExtension(windows::core::w!("png")).ok()?;
        dialog
            .SetFileName(&HSTRING::from(format!("Orbit-{}.png", now())))
            .ok()?;
        dialog.Show(Some(view.hwnd())).ok()?;
        let ptr = dialog
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let path = ptr.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(ptr.0.cast()));
        path
    }
}
impl Engine {
    pub fn raw_key13(&mut self, event: &winit::event::RawKeyEvent) {
        use windows::Win32::UI::WindowsAndMessaging::*;
        use winit::{
            event::ElementState,
            keyboard::{KeyCode, PhysicalKey},
        };
        let own = unsafe { GetForegroundWindow() == GetAncestor(self.chrome.hwnd(), GA_ROOT) };
        if !own {
            self.extra.raw_modifiers = 0;
            self.extra.raw_s_down = false;
            return;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        let down = event.state == ElementState::Pressed;
        let bit = match code {
            KeyCode::ShiftLeft | KeyCode::ShiftRight => 1,
            KeyCode::ControlLeft | KeyCode::ControlRight => 2,
            KeyCode::AltLeft | KeyCode::AltRight => 4,
            _ => 0,
        };
        if bit != 0 {
            self.extra.raw_modifiers = if down {
                self.extra.raw_modifiers | bit
            } else {
                self.extra.raw_modifiers & !bit
            };
            return;
        }
        if code != KeyCode::KeyS {
            return;
        }
        let repeat = self.extra.raw_s_down;
        self.extra.raw_s_down = down;
        let m = self.extra.raw_modifiers;
        if down && !repeat && matches_hotkey(m & 2 != 0, m & 4 != 0, m & 1 != 0, 0x53) {
            self.capture_shortcut(self.extra.focused_view);
        }
    }
    pub fn capture_shortcut(&mut self, id: u64) {
        if self.extra.capture_pending || self.extra.flash_until.is_some() {
            return;
        }
        if let Some(view) = self.view(id) {
            let proxy = self.proxy.clone();
            let _=view.evaluate_script_with_callback("(()=>{let e=document.activeElement;while(e?.shadowRoot?.activeElement)e=e.shadowRoot.activeElement;return !e||(!e.isContentEditable&&!['INPUT','TEXTAREA','SELECT','IFRAME','OBJECT','EMBED'].includes(e.tagName)&&!e.tagName.includes('-'));})()",move|s|{if s=="true"{let _=proxy.send_event(Event::Shortcut("capture-start".into()));}});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_only() {
        assert!(checked_png(b"<svg/>").is_err());
        let image = image::RgbImage::new(100, 60);
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let (_, w, h) = checked_png(bytes.get_ref()).unwrap();
        assert_eq!((w, h), (100, 60));
    }
    #[test]
    fn shortcut_options() {
        set_hotkey("Shift+S");
        assert!(matches_hotkey(false, false, true, 0x53));
        assert!(!matches_hotkey(true, false, true, 0x53));
        set_hotkey("Ctrl+Shift+S");
        assert!(matches_hotkey(true, false, true, 0x53));
        assert!(!matches_hotkey(false, false, true, 0x53));
    }
}
