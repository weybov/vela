use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler, BytesReceivedChangedEventHandler,
    ContainsFullScreenElementChangedEventHandler, ContentLoadingEventHandler, WindowCloseRequestedEventHandler, ZoomFactorChangedEventHandler,
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler,
    ExecuteScriptCompletedHandler, FocusChangedEventHandler, LaunchingExternalUriSchemeEventHandler, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler,
    WebMessageReceivedEventHandler,
    CapturePreviewCompletedHandler, ClearBrowsingDataCompletedHandler, DownloadStartingEventHandler,
    FaviconChangedEventHandler, PermissionRequestedEventHandler, ScriptDialogOpeningEventHandler, StateChangedEventHandler,
};
use windows::core::BOOL;
use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, PWSTR};

use crate::{DialogInfo, DownloadInfo};

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut _)
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

thread_local! {
    static LAUNCHES: RefCell<HashMap<u32, (u32, String, String)>> = RefCell::new(HashMap::new());
    static DOWNLOADS: RefCell<HashMap<u32, ICoreWebView2DownloadOperation>> = RefCell::new(HashMap::new());
    static PERMS: RefCell<HashMap<u32, (ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2Deferral)>> = RefCell::new(HashMap::new());
    static DIALOGS: RefCell<HashMap<u32, (ICoreWebView2ScriptDialogOpeningEventArgs, ICoreWebView2Deferral)>> =
        RefCell::new(HashMap::new());
}

pub fn set_memory_low(view: &Webview, low: bool) {
    let _ = view.with_webview(move |pv| unsafe {
        if let Ok(core) = pv.controller().CoreWebView2() {
            if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                let level = if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = c19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

pub fn remember_ui(view: &Webview) {
    let _ = view.with_webview(|pv| unsafe {
        let mut h = HWND::default();
        if pv.controller().ParentWindow(&mut h).is_ok() {
            let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    });
}

pub fn raise(view: &Webview, width: i32, height: i32, radius: i32) {
    let _ = view.with_webview(move |pv| unsafe {
        let mut h = HWND::default();
        if pv.controller().ParentWindow(&mut h).is_ok() {
            if radius > 0 {
                let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
                let _ = SetWindowRgn(h, Some(rgn), true);
            }
            let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    });
}

pub fn install_tab_hooks(view: &Webview, app: AppHandle, id: u32) {
    let _ = view.with_webview(move |pv| unsafe {
        let controller = pv.controller();
        let mut token = 0i64;

        let app_focus = app.clone();
        let got = FocusChangedEventHandler::create(Box::new(move |_, _| {
            crate::on_tab_focus(&app_focus, id);
            Ok(())
        }));
        let _ = controller.add_GotFocus(&got, &mut token);

        if let Ok(core) = controller.CoreWebView2() {
            let app_msg = app.clone();
            let msg = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut p = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut p).is_ok() {
                    let s = take_pwstr(p);
                    if s.starts_with("{\"velaTr\"") {
                        crate::on_translate_msg(&app_msg, id, s);
                    } else if s.starts_with("{\"velaMini\"") {
                        crate::on_mini_msg(&app_msg, id, s);
                    } else if s.starts_with("{\"velaPw\"") || s.starts_with("{\"velaExt\"") {
                        let mut src = PWSTR::null();
                        if args.Source(&mut src).is_ok() {
                            let src = take_pwstr(src);
                            if s.starts_with("{\"velaPw\"") {
                                crate::on_pw_msg(&app_msg, id, src, s);
                            } else {
                                crate::on_ext_msg(&app_msg, id, src, s);
                            }
                        }
                    }
                }
                Ok(())
            }));
            let _ = core.add_WebMessageReceived(&msg, &mut token);
        }

        let app_keys = app.clone();
        let keys = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            let mut vk = 0u32;
            args.VirtualKey(&mut vk)?;
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
            let action = match (vk, ctrl, shift) {
                (0x7B, _, _) => Some("devtools"),
                (0x7A, false, _) => Some("fullscreen"),
                (0xBB | 0x6B, true, _) => Some("zoom-in"),
                (0xBD | 0x6D, true, _) => Some("zoom-out"),
                (0x30 | 0x60, true, false) => Some("zoom-reset"),
                (0x54, true, true) => Some("reopen-tab"),
                (0x49 | 0x4A, true, true) => Some("devtools"),
                (0x54, true, false) => Some("new-tab"),
                (0x57, true, false) => Some("close-tab"),
                (0x4C, true, false) => Some("focus-address"),
                (0x09, true, false) => Some("next-tab"),
                (0x09, true, true) => Some("prev-tab"),
                (0x48, true, false) => Some("history"),
                (0x4A, true, false) => Some("downloads"),
                (0x44, true, false) => Some("bookmark"),
                (0x42, true, true) => Some("bookmarks-bar"),
                _ => None,
            };
            if let Some(action) = action {
                args.SetHandled(true)?;
                crate::on_shortcut(&app_keys, id, action);
            }
            Ok(())
        }));
        let _ = controller.add_AcceleratorKeyPressed(&keys, &mut token);

        let Ok(core) = controller.CoreWebView2() else { return };

        let app_close = app.clone();
        let closing = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            crate::on_page_closed(&app_close, id);
            Ok(())
        }));
        let _ = core.add_WindowCloseRequested(&closing, &mut token);

        let app_full = app.clone();
        let full = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
            let mut on = BOOL(0);
            if let Some(s) = sender {
                s.ContainsFullScreenElement(&mut on)?;
            }
            crate::on_page_fullscreen(&app_full, id, on.as_bool());
            Ok(())
        }));
        let _ = core.add_ContainsFullScreenElementChanged(&full, &mut token);

        let started = Rc::new(Cell::new(Instant::now()));
        let (app_load, ctl, t0) = (app.clone(), controller.clone(), started.clone());
        let loading = ContentLoadingEventHandler::create(Box::new(move |sender, _| {
            t0.set(Instant::now());
            if let Some(url) = sender.and_then(|s| source(&s)) {
                let _ = ctl.SetZoomFactor(crate::page_zoom(&app_load, id, &url));
            }
            Ok(())
        }));
        let _ = core.add_ContentLoading(&loading, &mut token);

        let app_zoom = app.clone();
        let zoomed = ZoomFactorChangedEventHandler::create(Box::new(move |sender, _| {
            let Some(ctl) = sender else { return Ok(()) };
            let mut z = 1.0f64;
            ctl.ZoomFactor(&mut z)?;
            let Some(url) = ctl.CoreWebView2().ok().and_then(|c| source(&c)) else { return Ok(()) };
            if started.get().elapsed() < Duration::from_millis(700) {
                let want = crate::page_zoom(&app_zoom, id, &url);
                if (want - z).abs() > 0.005 {
                    let _ = ctl.SetZoomFactor(want);
                }
            } else {
                crate::on_zoom(&app_zoom, id, &url, z);
            }
            Ok(())
        }));
        let _ = controller.add_ZoomFactorChanged(&zoomed, &mut token);

        if let Ok(c15) = core.cast::<ICoreWebView2_15>() {
            let app_fav = app.clone();
            let fav = FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(c15) = sender.and_then(|s| s.cast::<ICoreWebView2_15>().ok()) {
                    let mut p = PWSTR::null();
                    if c15.FaviconUri(&mut p).is_ok() {
                        crate::on_favicon(&app_fav, id, take_pwstr(p));
                    }
                }
                Ok(())
            }));
            let _ = c15.add_FaviconChanged(&fav, &mut token);
        }

        if let Ok(settings) = core.Settings() {
            let _ = settings.SetAreDefaultScriptDialogsEnabled(false);
        }
        let app_dlg = app.clone();
        let dialogs = ScriptDialogOpeningEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let deferral = args.GetDeferral()?;
            let mut kind = COREWEBVIEW2_SCRIPT_DIALOG_KIND::default();
            args.Kind(&mut kind)?;
            let mut p = PWSTR::null();
            args.Message(&mut p)?;
            let message = take_pwstr(p);
            let mut p = PWSTR::null();
            args.DefaultText(&mut p)?;
            let default_text = take_pwstr(p);
            let mut p = PWSTR::null();
            args.Uri(&mut p)?;
            let uri = take_pwstr(p);
            let kind = match kind {
                COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => "confirm",
                COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => "prompt",
                COREWEBVIEW2_SCRIPT_DIALOG_KIND_BEFOREUNLOAD => "beforeunload",
                _ => "alert",
            };
            let dialog_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            DIALOGS.with(|d| d.borrow_mut().insert(dialog_id, (args, deferral)));
            crate::on_dialog(
                &app_dlg,
                DialogInfo { id: dialog_id, tab: id, kind, message, default_text, uri },
            );
            Ok(())
        }));
        let _ = core.add_ScriptDialogOpening(&dialogs, &mut token);

        let app_perm = app.clone();
        let perms = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut kind)?;
            let name = match kind {
                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "geolocation",
                COREWEBVIEW2_PERMISSION_KIND_CAMERA => "camera",
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "microphone",
                COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "notifications",
                COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "clipboard",
                COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => "downloads",
                COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "sensors",
                COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "files",
                COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "fonts",
                COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => "midi",
                COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => "windows",
                COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                    return Ok(());
                }
                _ => "other",
            };
            let mut p = PWSTR::null();
            args.Uri(&mut p)?;
            let uri = take_pwstr(p);
            let deferral = args.GetDeferral()?;
            let dialog_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            PERMS.with(|d| d.borrow_mut().insert(dialog_id, (args, deferral)));
            crate::on_dialog(
                &app_perm,
                DialogInfo { id: dialog_id, tab: id, kind: "permission", message: name.into(), default_text: String::new(), uri },
            );
            Ok(())
        }));
        let _ = core.add_PermissionRequested(&perms, &mut token);

        let app_ext = app.clone();
        watch_launches(&core, app.clone(), id, move |info| crate::on_dialog(&app_ext, info));

        if let Ok(c4) = core.cast::<ICoreWebView2_4>() {
            let app_dl = app.clone();
            let downloads = DownloadStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                args.SetHandled(true)?;
                let op = args.DownloadOperation()?;
                let mut p = PWSTR::null();
                args.ResultFilePath(&mut p)?;
                let path = take_pwstr(p);
                let mut p = PWSTR::null();
                op.Uri(&mut p)?;
                let url = take_pwstr(p);
                let mut total = 0i64;
                let _ = op.TotalBytesToReceive(&mut total);
                let dl_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                let info = Rc::new(RefCell::new(DownloadInfo {
                    id: dl_id,
                    url,
                    name: path.rsplit(['\\', '/']).next().unwrap_or_default().to_string(),
                    path,
                    total,
                    received: 0,
                    state: "progress",
                    started: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0),
                }));
                crate::on_download(&app_dl, info.borrow().clone());

                let last = Rc::new(Cell::new(Instant::now() - Duration::from_secs(1)));
                let (app_p, info_p) = (app_dl.clone(), info.clone());
                let progress = BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                    let Some(op) = op else { return Ok(()) };
                    if last.get().elapsed() < Duration::from_millis(200) {
                        return Ok(());
                    }
                    last.set(Instant::now());
                    let (mut got, mut total) = (0i64, 0i64);
                    op.BytesReceived(&mut got)?;
                    let _ = op.TotalBytesToReceive(&mut total);
                    let mut i = info_p.borrow_mut();
                    i.received = got;
                    i.total = total;
                    crate::on_download(&app_p, i.clone());
                    Ok(())
                }));
                let _ = op.add_BytesReceivedChanged(&progress, &mut 0i64);

                let (app_s, info_s) = (app_dl.clone(), info.clone());
                let state = StateChangedEventHandler::create(Box::new(move |op, _| {
                    let Some(op) = op else { return Ok(()) };
                    let mut st = COREWEBVIEW2_DOWNLOAD_STATE::default();
                    op.State(&mut st)?;
                    let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
                    let _ = op.InterruptReason(&mut reason);
                    let mut got = 0i64;
                    let _ = op.BytesReceived(&mut got);
                    let mut p = PWSTR::null();
                    if op.ResultFilePath(&mut p).is_ok() {
                        let path = take_pwstr(p);
                        if !path.is_empty() {
                            let mut i = info_s.borrow_mut();
                            i.name = path.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
                            i.path = path;
                        }
                    }
                    let mut i = info_s.borrow_mut();
                    i.received = got;
                    i.state = match st {
                        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => "done",
                        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED
                            if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED =>
                        {
                            "canceled"
                        }
                        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED
                            if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED =>
                        {
                            "paused"
                        }
                        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => "failed",
                        _ => "progress",
                    };
                    if !matches!(i.state, "progress" | "paused") {
                        let done_id = i.id;
                        DOWNLOADS.with(|d| d.borrow_mut().remove(&done_id));
                    }
                    crate::on_download(&app_s, i.clone());
                    Ok(())
                }));
                let _ = op.add_StateChanged(&state, &mut 0i64);

                DOWNLOADS.with(|d| d.borrow_mut().insert(dl_id, op));
                Ok(())
            }));
            let _ = c4.add_DownloadStarting(&downloads, &mut token);
        }
    });
}

pub fn on_launch(view: &Webview, app: AppHandle, owner: u32, deliver: impl Fn(DialogInfo) + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        if let Ok(core) = pv.controller().CoreWebView2() {
            watch_launches(&core, app, owner, deliver);
        }
    });
}

unsafe fn watch_launches(core: &ICoreWebView2, app: AppHandle, owner: u32, deliver: impl Fn(DialogInfo) + 'static) {
    let Ok(c18) = core.cast::<ICoreWebView2_18>() else { return };
    let mut token = 0i64;
    let launching = LaunchingExternalUriSchemeEventHandler::create(Box::new(move |sender, args| {
        let Some(args) = args else { return Ok(()) };
        args.SetCancel(true)?;
        let mut p = PWSTR::null();
        args.Uri(&mut p)?;
        let uri = take_pwstr(p);
        let mut p = PWSTR::null();
        args.InitiatingOrigin(&mut p)?;
        let mut origin = take_pwstr(p);
        if !origin.starts_with("http") {
            origin = sender.and_then(|s| source(&s)).unwrap_or_default();
        }
        let Some(scheme) = crate::launch::scheme(&uri) else { return Ok(()) };
        let Some(name) = crate::launch::app_name(&scheme) else { return Ok(()) };
        let site = tauri::Url::parse(&origin).map(|u| u.origin().ascii_serialization()).unwrap_or_default();
        let key = format!("{site} {scheme}");
        if crate::launch::allowed(&app, &key) {
            crate::launch::open(&uri);
            return Ok(());
        }
        if LAUNCHES.with(|d| d.borrow().values().any(|(t, ..)| *t == owner)) {
            return Ok(());
        }
        let dialog_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        LAUNCHES.with(|d| d.borrow_mut().insert(dialog_id, (owner, uri, key)));
        deliver(DialogInfo { id: dialog_id, tab: owner, kind: "launch", message: name, default_text: String::new(), uri: origin });
        Ok(())
    }));
    let _ = c18.add_LaunchingExternalUriScheme(&launching, &mut token);
}

unsafe fn source(core: &ICoreWebView2) -> Option<String> {
    let mut p = PWSTR::null();
    core.Source(&mut p).ok()?;
    Some(take_pwstr(p))
}

pub fn set_zoom(view: &Webview, z: f64) {
    let _ = view.with_webview(move |pv| unsafe {
        let _ = pv.controller().SetZoomFactor(z);
    });
}

pub fn on_close_requested(view: &Webview, f: impl Fn() + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        let Ok(core) = pv.controller().CoreWebView2() else { return };
        let mut token = 0i64;
        let h = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| { f(); Ok(()) }));
        let _ = core.add_WindowCloseRequested(&h, &mut token);
    });
}

pub fn set_muted(view: &Webview, on: bool) {
    let _ = view.with_webview(move |pv| unsafe {
        if let Some(c8) = pv.controller().CoreWebView2().ok().and_then(|c| c.cast::<ICoreWebView2_8>().ok()) {
            let _ = c8.SetIsMuted(on);
        }
    });
}

pub fn set_color_scheme(view: &Webview, scheme: &str) {
    let scheme = match scheme {
        "light" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
        "dark" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
        _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
    };
    let _ = view.with_webview(move |pv| unsafe {
        let Ok(core) = pv.controller().CoreWebView2() else { return };
        let Ok(c13) = core.cast::<ICoreWebView2_13>() else { return };
        if let Ok(p) = c13.Profile() {
            let _ = p.SetPreferredColorScheme(scheme);
        }
    });
}

pub fn download_control(id: u32, action: &str) -> Option<&'static str> {
    DOWNLOADS.with(|d| {
        let d = d.borrow();
        let op = d.get(&id)?;
        unsafe {
            match action {
                "pause" => op.Pause().ok().map(|_| "paused"),
                "resume" => op.Resume().ok().map(|_| "progress"),
                "cancel" => op.Cancel().ok().map(|_| "canceled"),
                _ => None,
            }
        }
    })
}

pub fn dialog_reply(app: &AppHandle, id: u32, ok: bool, text: Option<String>) {
    if let Some((_, uri, key)) = LAUNCHES.with(|d| d.borrow_mut().remove(&id)) {
        if ok {
            if text.as_deref() == Some("always") {
                crate::launch::allow(app, key);
            }
            crate::launch::open(&uri);
        }
        return;
    }
    if let Some((args, deferral)) = PERMS.with(|d| d.borrow_mut().remove(&id)) {
        unsafe {
            if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                let _ = a3.SetSavesInProfile(text.as_deref() != Some("once"));
            }
            let _ = args.SetState(if ok { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY });
            let _ = deferral.Complete();
        }
        return;
    }
    let Some((args, deferral)) = DIALOGS.with(|d| d.borrow_mut().remove(&id)) else { return };
    unsafe {
        if ok {
            if let Some(t) = text {
                let wide: Vec<u16> = t.encode_utf16().chain(std::iter::once(0)).collect();
                let _ = args.SetResultText(windows_core::PCWSTR(wide.as_ptr()));
            }
            let _ = args.Accept();
        }
        let _ = deferral.Complete();
    }
}

pub fn capture(view: &Webview, done: impl FnOnce(Vec<u8>) + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        let Ok(core) = pv.controller().CoreWebView2() else { return };
        let Ok(stream) = CreateStreamOnHGlobal(HGLOBAL::default(), true) else { return };
        let s2 = stream.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |res| {
            if res.is_ok() {
                if let Ok(hg) = GetHGlobalFromStream(&s2) {
                    let size = GlobalSize(hg);
                    let ptr = GlobalLock(hg) as *const u8;
                    if !ptr.is_null() && size > 0 {
                        let bytes = std::slice::from_raw_parts(ptr, size).to_vec();
                        let _ = GlobalUnlock(hg);
                        done(bytes);
                    }
                }
            }
            Ok(())
        }));
        let _ = core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &handler);
    });
}

pub fn clear_browsing_data(view: &Webview) {
    let _ = view.with_webview(|pv| unsafe {
        let Ok(core) = pv.controller().CoreWebView2() else { return };
        let Ok(c13) = core.cast::<ICoreWebView2_13>() else { return };
        let Ok(profile) = c13.Profile() else { return };
        let Ok(p2) = profile.cast::<ICoreWebView2Profile2>() else { return };
        let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(
            COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS.0,
        );
        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(())));
        let _ = p2.ClearBrowsingData(kinds, &handler);
    });
}

pub fn open_devtools(view: &Webview) -> Option<u32> {
    let (tx, rx) = mpsc::channel();
    view.with_webview(move |pv| unsafe {
        let mut pid = 0u32;
        if let Ok(core) = pv.controller().CoreWebView2() {
            let _ = core.BrowserProcessId(&mut pid);
            let _ = core.OpenDevToolsWindow();
        }
        let _ = tx.send(pid);
    })
    .ok()?;
    rx.recv().ok().filter(|p| *p != 0)
}

pub fn find_devtools(pid: u32, known: &[isize]) -> Option<isize> {
    struct Ctx<'a> {
        pid: u32,
        known: &'a [isize],
        found: Option<isize>,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(l.0 as *mut Ctx) };
        let mut p = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        if p != ctx.pid || ctx.known.contains(&(h.0 as isize)) {
            return BOOL(1);
        }
        let mut buf = [0u16; 128];
        let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
        if String::from_utf16_lossy(&buf[..n]).starts_with("DevTools") {
            ctx.found = Some(h.0 as isize);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx { pid, known, found: None };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found
}

pub fn is_window(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}

pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

unsafe fn profile7(pv: &tauri::webview::PlatformWebview) -> Option<ICoreWebView2Profile7> {
    let core = pv.controller().CoreWebView2().ok()?;
    let c13 = core.cast::<ICoreWebView2_13>().ok()?;
    c13.Profile().ok()?.cast::<ICoreWebView2Profile7>().ok()
}

pub struct ExtState {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

unsafe fn ext_info(e: &ICoreWebView2BrowserExtension) -> ExtState {
    let mut id = PWSTR::null();
    let mut name = PWSTR::null();
    let mut on = BOOL(0);
    let _ = e.Id(&mut id);
    let _ = e.Name(&mut name);
    let _ = e.IsEnabled(&mut on);
    ExtState { id: take_pwstr(id), name: take_pwstr(name), enabled: on.as_bool() }
}

pub fn ext_add(view: &Webview, folder: String, done: impl FnOnce(Result<ExtState, String>) + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        let done = Rc::new(RefCell::new(Some(done)));
        let finish = move |r: Result<ExtState, String>| { if let Some(f) = done.borrow_mut().take() { f(r) } };
        let Some(p7) = profile7(&pv) else { return finish(Err("Движок не поддерживает расширения".into())) };
        let path = windows_core::HSTRING::from(folder);
        let cb = finish.clone();
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |res, ext| {
            match (res, ext) {
                (Ok(()), Some(e)) => cb(Ok(ext_info(&e))),
                (Err(e), _) => cb(Err(e.message().to_string())),
                _ => cb(Err("Неизвестная ошибка".into())),
            }
            Ok(())
        }));
        if let Err(e) = p7.AddBrowserExtension(&path, &handler) {
            finish(Err(e.message().to_string()));
        }
    });
}

fn ext_each(view: &Webview, then: impl FnOnce(Vec<(ExtState, ICoreWebView2BrowserExtension)>) + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        let Some(p7) = profile7(&pv) else { return then(vec![]) };
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
            let mut out = vec![];
            if let Some(list) = list {
                let mut n = 0u32;
                let _ = list.Count(&mut n);
                for i in 0..n {
                    if let Ok(e) = list.GetValueAtIndex(i) {
                        out.push((ext_info(&e), e));
                    }
                }
            }
            then(out);
            Ok(())
        }));
        if p7.GetBrowserExtensions(&handler).is_err() {
        }
    });
}

pub fn ext_list(view: &Webview, done: impl FnOnce(Vec<ExtState>) + Send + 'static) {
    ext_each(view, move |all| done(all.into_iter().map(|(s, _)| s).collect()));
}

pub fn ext_enable(view: &Webview, id: String, on: bool, done: impl FnOnce() + Send + 'static) {
    ext_each(view, move |all| unsafe {
        match all.into_iter().find(|(s, _)| s.id == id) {
            Some((_, e)) => {
                let done = Rc::new(RefCell::new(Some(done)));
                let d2 = done.clone();
                let h = BrowserExtensionEnableCompletedHandler::create(Box::new(move |_| {
                    if let Some(f) = d2.borrow_mut().take() { f() }
                    Ok(())
                }));
                if e.Enable(on, &h).is_err() {
                    if let Some(f) = done.borrow_mut().take() { f() }
                }
            }
            None => done(),
        }
    });
}

pub fn ext_remove(view: &Webview, id: String, done: impl FnOnce() + Send + 'static) {
    ext_each(view, move |all| unsafe {
        match all.into_iter().find(|(s, _)| s.id == id) {
            Some((_, e)) => {
                let done = Rc::new(RefCell::new(Some(done)));
                let d2 = done.clone();
                let h = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| {
                    if let Some(f) = d2.borrow_mut().take() { f() }
                    Ok(())
                }));
                if e.Remove(&h).is_err() {
                    if let Some(f) = done.borrow_mut().take() { f() }
                }
            }
            None => done(),
        }
    });
}

pub fn on_lost_focus(view: &Webview, f: impl Fn() + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        let mut token = 0i64;
        let h = FocusChangedEventHandler::create(Box::new(move |_, _| { f(); Ok(()) }));
        let _ = pv.controller().add_LostFocus(&h, &mut token);
    });
}

pub fn eval(view: &Webview, script: String, done: impl FnOnce(String) + Send + 'static) {
    let _ = view.with_webview(move |pv| unsafe {
        let Ok(core) = pv.controller().CoreWebView2() else { return };
        let h = ExecuteScriptCompletedHandler::create(Box::new(move |_, json| { done(json); Ok(()) }));
        let _ = core.ExecuteScript(&windows_core::HSTRING::from(script), &h);
    });
}

static JOB: AtomicIsize = AtomicIsize::new(0);

pub fn kill_with_app(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::*;
    unsafe {
        let mut job = JOB.load(Ordering::Relaxed);
        if job == 0 {
            let Ok(h) = CreateJobObjectW(None, windows_core::PCWSTR::null()) else { return };
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let _ = SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            job = h.0 as isize;
            JOB.store(job, Ordering::Relaxed);
        }
        let _ = AssignProcessToJobObject(HANDLE(job as _), HANDLE(child.as_raw_handle() as _));
    }
}

pub fn playing_audio(view: &Webview, done: impl FnOnce(bool) + Send + 'static) {
    let done = std::sync::Mutex::new(Some(done));
    let res = view.with_webview(move |pv| unsafe {
        let mut on = windows::core::BOOL::default();
        let playing = pv
            .controller()
            .CoreWebView2()
            .ok()
            .and_then(|c| c.cast::<ICoreWebView2_8>().ok())
            .map(|c8| c8.IsDocumentPlayingAudio(&mut on).is_ok() && on.as_bool())
            .unwrap_or(false);
        if let Some(f) = done.lock().unwrap().take() {
            f(playing);
        }
    });
    let _ = res;
}

pub fn mouse_down() -> bool {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x01) < 0 }
}

pub fn start_resize(h: isize) {
    unsafe {
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        let _ = PostMessageW(Some(hwnd(h)), WM_NCLBUTTONDOWN, WPARAM(HTBOTTOMRIGHT as usize), LPARAM(0));
    }
}
