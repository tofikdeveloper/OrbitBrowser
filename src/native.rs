use crate::{Event, model::now};
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        System::Com::CoTaskMemFree,
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
            },
            Shell::ShellExecuteW,
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{BOOL, HSTRING, Interface, PWSTR},
};
use winit::event_loop::EventLoopProxy;
use wry::{WebView, WebViewExtWindows};

pub type Operations = Rc<RefCell<HashMap<String, ICoreWebView2DownloadOperation>>>;
thread_local! {static KEY_MODIFIERS:Cell<u8>=const{Cell::new(0)};}
pub fn in_private(view: &WebView) -> bool {
    unsafe {
        let result = (|| {
            let mut value = BOOL(0);
            view.webview()
                .cast::<ICoreWebView2_13>()?
                .Profile()?
                .IsInPrivateModeEnabled(&mut value)?;
            Ok::<_, windows::core::Error>(value.as_bool())
        })();
        result.unwrap_or(false)
    }
}
pub fn front(view: &WebView) {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let _ = SetWindowPos(
            view.hwnd(),
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
pub fn back(view: &WebView) {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let _ = SetWindowPos(
            view.hwnd(),
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
pub fn thaw(view: &WebView) {
    let _=view.evaluate_script("document.documentElement.animate([{filter:'blur(7px) saturate(.2)',opacity:.45},{filter:'blur(0px) saturate(1)',opacity:1}],{duration:matchMedia('(prefers-reduced-motion:reduce)').matches?0:420,easing:'ease-out'});");
}
pub fn mute(view: &WebView, muted: bool) {
    unsafe {
        if let Ok(core) = view.webview().cast::<ICoreWebView2_8>() {
            let _ = core.SetIsMuted(muted);
        }
    }
}
pub fn capture(
    view: &WebView,
    id: u64,
    url: String,
    freeze: bool,
    proxy: EventLoopProxy<Event>,
) -> bool {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::Com::{
            STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET, StructuredStorage::CreateStreamOnHGlobal,
        },
    };
    unsafe {
        let Ok(stream) = CreateStreamOnHGlobal(HGLOBAL::default(), true) else {
            return false;
        };
        let buffer = stream.clone();
        view.webview()
            .CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    let result = (|| {
                        result?;
                        let mut stat = STATSTG::default();
                        buffer.Stat(&mut stat, STATFLAG_NONAME)?;
                        if stat.cbSize > 32 * 1024 * 1024 {
                            return Err(windows::core::Error::from_hresult(
                                windows::Win32::Foundation::E_FAIL,
                            ));
                        }
                        let mut bytes = vec![0; stat.cbSize as usize];
                        buffer.Seek(0, STREAM_SEEK_SET, None)?;
                        let mut read = 0;
                        buffer
                            .Read(
                                bytes.as_mut_ptr().cast(),
                                bytes.len() as u32,
                                Some(&mut read),
                            )
                            .ok()?;
                        bytes.truncate(read as usize);
                        Ok(bytes)
                    })();
                    let p = proxy.clone();
                    let url = url.clone();
                    std::thread::spawn(move || {
                        let result = result
                            .map_err(|e| e.to_string())
                            .and_then(|b| crate::tabs::jpeg(&b, if freeze { 1440 } else { 360 }));
                        let _ = p.send_event(Event::Captured(id, url, freeze, result));
                    });
                    Ok(())
                })),
            )
            .is_ok()
    }
}
fn take_string(pointer: PWSTR) -> String {
    if pointer.is_null() {
        return String::new();
    }
    unsafe {
        let text = pointer.to_string().unwrap_or_default();
        CoTaskMemFree(Some(pointer.0.cast()));
        text
    }
}
fn source(core: &ICoreWebView2) -> String {
    let mut value = PWSTR::null();
    unsafe {
        let _ = core.Source(&mut value);
    }
    take_string(value)
}
pub fn open_folder(path: &std::path::Path) {
    unsafe {
        let _ = ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(path.as_os_str()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
pub fn install(
    view: &WebView,
    id: u64,
    proxy: EventLoopProxy<Event>,
    operations: Operations,
) -> windows::core::Result<()> {
    let core = view.webview();
    crate::gestures13::suppress_context(view);
    if id == 3_000_000 {
        let dom_proxy = proxy.clone();
        unsafe {
            if let Ok(core2) = core.cast::<ICoreWebView2_2>() {
                let _ = core2.add_DOMContentLoaded(
                    &DOMContentLoadedEventHandler::create(Box::new(move |core, _| {
                        if let Some(core) = core {
                            let _ = dom_proxy.send_event(Event::ExtensionPopupReady(source(&core)));
                        }
                        Ok(())
                    })),
                    &mut 0,
                );
            }
        }
    }
    if id > 0 && id < 1_000_000 {
        // a bad certificate stops the page unless the user chose to continue
        let cert_proxy = proxy.clone();
        unsafe {
            if let Ok(api) = core.cast::<ICoreWebView2_14>() {
                let _ = api.add_ServerCertificateErrorDetected(
                    &ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let mut raw = PWSTR::null();
                            args.RequestUri(&mut raw)?;
                            let uri = take_string(raw);
                            let host = url::Url::parse(&uri).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
                            if !host.is_empty() && crate::features29::host_allowed(&host) {
                                args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW)?;
                            } else {
                                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                                let _ = args.ErrorStatus(&mut status);
                                let _ = cert_proxy.send_event(Event::Feature20("certfail29".into(), json!({"id": id, "status": status.0, "url": uri})));
                                args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                            }
                        }
                        Ok(())
                    })),
                    &mut 0,
                );
            }
        }
        let context_proxy = proxy.clone();
        unsafe {
            if let Ok(api) = core.cast::<ICoreWebView2_11>() {
                let _ = api.add_ContextMenuRequested(
                    &ContextMenuRequestedEventHandler::create(Box::new(move |_, _| {
                        let _ = context_proxy.send_event(Event::DevToolsContext(id));
                        Ok(())
                    })),
                    &mut 0,
                );
            }
        }
    }
    let focus_proxy = proxy.clone();
    unsafe {
        view.controller().add_LostFocus(
            &FocusChangedEventHandler::create(Box::new(|_, _| {
                KEY_MODIFIERS.with(|m| m.set(0));
                Ok(())
            })),
            &mut 0,
        )?;
        view.controller().add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                let _ = focus_proxy.send_event(Event::ContentFocus(id));
                Ok(())
            })),
            &mut 0,
        )?;
    }
    let download_navigation = Rc::new(Cell::new(false));
    let failed_proxy = proxy.clone();
    unsafe {
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                let _ = failed_proxy.send_event(Event::Crashed(id));
                Ok(())
            })),
            &mut 0,
        )?;
    }
    let p = proxy.clone();
    unsafe {
        view.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                args.KeyEventKind(&mut kind)?;
                let mut key = 0;
                args.VirtualKey(&mut key)?;
                let down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
                let bit = match key {
                    0x10 | 0xA0 | 0xA1 => 1,
                    0x11 | 0xA2 | 0xA3 => 2,
                    0x12 | 0xA4 | 0xA5 => 4,
                    _ => 0,
                };
                if bit != 0 {
                    KEY_MODIFIERS
                        .with(|m| m.set(if down { m.get() | bit } else { m.get() & !bit }));
                }
                if !down {
                    return Ok(());
                }
                let modifiers = KEY_MODIFIERS.with(|m| m.get());
                let ctrl = modifiers & 2 != 0
                    || GetAsyncKeyState(VK_CONTROL.0 as i32) < 0
                    || GetKeyState(VK_CONTROL.0 as i32) < 0;
                let alt = modifiers & 4 != 0
                    || GetAsyncKeyState(VK_MENU.0 as i32) < 0
                    || GetKeyState(VK_MENU.0 as i32) < 0;
                let shift = modifiers & 1 != 0
                    || GetAsyncKeyState(VK_SHIFT.0 as i32) < 0
                    || GetKeyState(VK_SHIFT.0 as i32) < 0;
                // AltGr is reported as Ctrl+Alt: never treat it as a shortcut,
                // otherwise typing ł, ę, ć, ś... triggers browser commands.
                if ctrl && alt {
                    return Ok(());
                }
                if crate::capture13::matches_hotkey(ctrl, alt, shift, key) {
                    if ctrl || alt {
                        args.SetHandled(true)?;
                    }
                    return Ok(());
                }
                // Esc stops a loading page like in other browsers; the page still gets the key.
                if key == 0x1B && !ctrl && !alt && !shift && id > 0 && id < 1_000_000 {
                    let _ = p.send_event(Event::Shortcut("stop-esc".into()));
                    return Ok(());
                }
                if ctrl && !alt && (0x31..=0x39).contains(&key) {
                    args.SetHandled(true)?;
                    let _ = p.send_event(Event::ShortcutValue(
                        "select-tab-index".into(),
                        serde_json::json!(key - 0x30),
                    ));
                    return Ok(());
                }
                let action = match (ctrl, alt, key) {
                    (true, _, 0x52) if shift => Some("reload-hard"),
                    (true, _, 0x74) => Some("reload-hard"),
                    (false, _, 0x74) if shift => Some("reload-hard"),
                    (false, false, 0x1B) if shift && id < 1_000_000 => Some("control"),
                    (true, _, 0x4F) if shift => Some("bookmarks"),
                    (true, _, 0x42) if shift => Some("bm22-toggle-bar"),
                    (true, _, 0x44) if shift => Some("bookmark-all"),
                    (true, _, 0x21) if shift => Some("tab-move-left"),
                    (true, _, 0x22) if shift => Some("tab-move-right"),
                    (false, true, 0x46) | (false, true, 0x45) => Some("menu"),
                    (true, _, 0x4E) if !shift => Some("new-window"),
                    (true, _, 0x4F) if !shift => Some("open-file"),
                    (true, _, 0x41) if shift => Some("tab-search"),
                    (true, _, 0x4B) if shift => Some("duplicate-tab"),
                    (true, _, 0x55) => Some("view-source"),
                    (true, _, 0x53) if !shift => Some("save-page"),
                    (true, _, 0x4D) if !shift => Some("mute-tab"),
                    (false, true, 0x44) | (false, false, 0x75) => Some("focus"),
                    (true, _, 0x22) => Some("next-tab"),
                    (true, _, 0x21) => Some("previous-tab"),
                    (true, _, 0x54) if shift => Some("reopen-tab"),
                    (true, _, 0x46) => Some("find"),
                    (_, _, 0x72) => Some(if shift { "find-previous" } else { "find-next" }),
                    (_, _, 0x7A) => Some("fullscreen"),
                    (false, false, 0x78) => Some("reader"),
                    (false, true, 0x24) => Some("home"),
                    (true, _, 0x45) | (true, _, 0x4B) => Some("focus"),
                    (true, _, 0x4C) => Some("focus"),
                    (true, _, 0x54) => Some("new-tab"),
                    (true, _, 0x4E) if shift => Some("new-private"),
                    (true, _, 0x57) if shift => Some("close"),
                    (true, _, 0x73) => Some("close-active"),
                    (true, _, 0x57) => Some("close-active"),
                    (true, _, 0x52) | (_, _, 0x74) => Some("reload"),
                    (true, _, 0x44) => Some("bookmark"),
                    (true, _, 0x48) => Some("history"),
                    (true, _, 0x49) if shift => Some("devtools"),
                    (true, _, 0x43) if shift => Some("inspect-element"),
                    (true, _, 0x4A) if shift => Some("devtools-console"),
                    (_, _, 0x7B) => Some("devtools"),
                    (true, _, 0x50) => Some("print"),
                    (true, _, 0x4A) => Some("downloads"),
                    (false, false, 0x1B) if id == 3_000_000 => Some("app-close"),
                    (true, _, 0xBC) => Some("settings"),
                    (true, _, 0x09) => Some(if shift { "previous-tab" } else { "next-tab" }),
                    (_, true, 0x25) => Some("back"),
                    (_, true, 0x27) => Some("forward"),
                    (true, _, 0xBB) | (true, _, 0x6B) => Some("zoom-in"),
                    (true, _, 0xBD) | (true, _, 0x6D) => Some("zoom-out"),
                    (true, _, 0x30) => Some("zoom-reset"),
                    (true, _, 0x2E) if shift => Some("clear-data-open"),
                    _ => None,
                };
                if let Some(action) = action {
                    args.SetHandled(true)?;
                    let _ = p.send_event(Event::Shortcut(action.to_string()));
                }
                Ok(())
            })),
            &mut 0,
        )?;
    }
    let p = proxy.clone();
    unsafe {
        core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |core, _| {
                if let Some(core) = core {
                    let _ = p.send_event(Event::Source(id, source(&core)));
                }
                Ok(())
            })),
            &mut 0,
        )?;
    }
    let p = proxy.clone();
    unsafe {
        core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                let _ = p.send_event(Event::Refresh);
                Ok(())
            })),
            &mut 0,
        )?;
    }
    let p = proxy.clone();
    let download_nav = download_navigation.clone();
    unsafe {
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |core, args| {
                if let (Some(core), Some(args)) = (core, args) {
                    let mut good = BOOL::default();
                    args.IsSuccess(&mut good)?;
                    let mut error = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    args.WebErrorStatus(&mut error)?;
                    // WebView2 also reports a server's 4xx/5xx answer as a failure,
                    // e.g. Cloudflare's "checking your browser" page (403/503) or a
                    // site's own 404 page. The server did send a page, so show it.
                    if !good.as_bool() {
                        let mut http = 0;
                        if let Ok(args2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                            let _ = args2.HttpStatusCode(&mut http);
                        }
                        if http >= 100 {
                            good = true.into();
                        }
                    }
                    let is_download = download_nav.replace(false);
                    if error != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
                        && (!is_download || good.as_bool())
                    {
                        if !good.as_bool() {
                            let _ = p.send_event(Event::Feature20("navfail29".into(), json!({"id": id, "status": error.0, "url": source(&core)})));
                        }
                        let _ = p.send_event(Event::Completed(id, source(&core), good.as_bool()));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
    }
    let p = proxy.clone();
    let download_nav = download_navigation;
    let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetAncestor(view.hwnd(), windows::Win32::UI::WindowsAndMessaging::GA_ROOT) }.0 as isize;
    unsafe {
        core.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(move |_,args|{
        let Some(args)=args else{return Ok(());}; let operation=args.DownloadOperation()?;
        download_nav.set(true);
        let key=uuid::Uuid::new_v4().to_string();
        let mut raw=PWSTR::null();operation.Uri(&mut raw)?;let url=take_string(raw);
        let mut raw=PWSTR::null();args.ResultFilePath(&mut raw)?;let mut path=PathBuf::from(take_string(raw));
        if let Ok(dir)=std::env::var("ORBIT_TEST_DOWNLOAD_DIR") {let _=std::fs::create_dir_all(&dir);path=PathBuf::from(dir).join(path.file_name().unwrap_or_default());args.SetResultFilePath(&HSTRING::from(path.as_os_str()))?;args.SetHandled(true)?;}
        let mut chosen=false;
        if ASK_DOWNLOAD.load(std::sync::atomic::Ordering::Relaxed)&&std::env::var_os("ORBIT_TEST_DOWNLOAD_DIR").is_none(){
            match save_as(owner,&path){Some(picked)=>{path=picked;chosen=true;args.SetResultFilePath(&HSTRING::from(path.as_os_str()))?;}None=>{args.SetCancel(true)?;return Ok(());}}
        }
        if !chosen&&path.exists(){let parent=path.parent().unwrap_or(std::path::Path::new("."));let stem=path.file_stem().unwrap_or_default().to_string_lossy();let extension=path.extension().map(|s|format!(".{}",s.to_string_lossy())).unwrap_or_default();for n in 1..10000{let candidate=parent.join(format!("{stem} ({n}){extension}"));if !candidate.exists(){path=candidate;break;}}args.SetResultFilePath(&HSTRING::from(path.as_os_str()))?;}
        args.SetHandled(true)?;
        let name=path.file_name().unwrap_or_default().to_string_lossy().to_string();let mut size=0;operation.TotalBytesToReceive(&mut size)?;
        operations.borrow_mut().insert(key.clone(),operation.clone());
        let _=p.send_event(Event::Download(json!({"id":key,"tabId":id,"name":name,"url":url,"path":path.to_string_lossy(),"size":size,"received":0,"status":"progressing","startedAt":now()})));
        let key2=key.clone();let p2=p.clone();let mut previous=std::time::Instant::now();
        operation.add_BytesReceivedChanged(&BytesReceivedChangedEventHandler::create(Box::new(move |operation,_|{
            if previous.elapsed().as_millis()<180{return Ok(());}previous=std::time::Instant::now();
            if let Some(operation)=operation{let mut received=0;operation.BytesReceived(&mut received)?;let mut size=0;operation.TotalBytesToReceive(&mut size)?;let _=p2.send_event(Event::DownloadProgress(key2.clone(),json!({"received":received,"size":size})));}Ok(())
        })),&mut 0)?;
        let p2=p.clone();let operations=operations.clone();
        operation.add_StateChanged(&StateChangedEventHandler::create(Box::new(move |operation,_|{
            if let Some(operation)=operation{let mut state=COREWEBVIEW2_DOWNLOAD_STATE::default();operation.State(&mut state)?;
                if state!=COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS{let mut received=0;operation.BytesReceived(&mut received)?;let mut raw=PWSTR::null();operation.ResultFilePath(&mut raw)?;let path=take_string(raw);
                    operations.borrow_mut().remove(&key);
                    let _=p2.send_event(Event::DownloadProgress(key.clone(),json!({"received":received,"path":path,"status":if state==COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED{"completed"}else{"interrupted"}})));}}
            Ok(())
        })),&mut 0)?;Ok(())
    })),&mut 0)?;
    }
    Ok(())
}
pub fn suspend(view: &WebView, id: u64, proxy: EventLoopProxy<Event>) -> bool {
    let url = view.url().unwrap_or_default();
    view.evaluate_script_with_callback(
        "!document.pictureInPictureElement&&!window.documentPictureInPicture?.window",
        move |s| {
            let _ = proxy.send_event(Event::SuspendReady(id, url.clone(), s == "true"));
        },
    )
    .is_ok()
}
pub fn suspend_now(view: &WebView, id: u64, proxy: EventLoopProxy<Event>) -> bool {
    if audio_playing(view) {
        return false;
    }
    unsafe {
        if let Ok(core) = view.webview().cast::<ICoreWebView2_3>() {
            return core
                .TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
                    move |result, success| {
                        let _ = proxy.send_event(Event::Suspended(id, result.is_ok() && success));
                        Ok(())
                    },
                )))
                .is_ok();
        }
    }
    false
}
pub fn audio_playing(view: &WebView) -> bool {
    unsafe {
        if let Ok(core) = view.webview().cast::<ICoreWebView2_8>() {
            let mut playing = BOOL::default();
            return core.IsDocumentPlayingAudio(&mut playing).is_ok() && playing.as_bool();
        }
    }
    false
}
pub fn resume(view: &WebView) {
    unsafe {
        if let Ok(core) = view.webview().cast::<ICoreWebView2_3>() {
            let _ = core.Resume();
        }
    }
}
pub fn ambient(view: &WebView, active: bool, motion: bool) {
    let _ = view.evaluate_script(&format!(
        "({})({active},{motion});",
        include_str!("../ui/ambient.js")
    ));
}

/// "Ask where to save each file before downloading" (Settings → Downloads).
pub static ASK_DOWNLOAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn save_as(owner: isize, suggested: &std::path::Path) -> Option<PathBuf> {
    use windows::Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::*,
    };
    unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT).ok()?;
        if let Some(name) = suggested.file_name() {
            dialog.SetFileName(&HSTRING::from(name)).ok()?;
        }
        if let Some(ext) = suggested.extension() {
            let _ = dialog.SetDefaultExtension(&HSTRING::from(ext));
        }
        if let Some(dir) = suggested.parent().filter(|d| d.is_dir()) {
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir.as_os_str()), None) {
                let _ = dialog.SetFolder(&item);
            }
        }
        dialog.Show(Some(HWND(owner as *mut _))).ok()?;
        let ptr = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = ptr.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(ptr.0.cast()));
        path
    }
}

/// "Save as" dialog owned by Orbit's window (used for bookmark export).
pub fn save_html(view: &WebView, suggested: &std::path::Path) -> Option<PathBuf> {
    let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetAncestor(view.hwnd(), windows::Win32::UI::WindowsAndMessaging::GA_ROOT) }.0 as isize;
    save_as(owner, suggested)
}
