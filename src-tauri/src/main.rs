#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use base64::Engine;
use serde::Serialize;
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize,
    Url, WebviewUrl, Window, WindowEvent,
};

#[cfg(windows)]
mod native;
#[cfg(windows)]
mod ext;
mod vpn;
#[cfg(windows)]
mod passwords;
#[cfg(windows)]
mod import;

const UI: &str = "ui";
const OVERLAY: &str = "overlay";
const HOME: &str = "home.html";
const PAGES: &[&str] = &["settings", "history", "downloads", "extensions"];
const DEVTOOLS_CAPTION: f64 = 29.0;
const BG: tauri::window::Color = tauri::window::Color(17, 17, 17, 255);
const SEARCH_ENGINES: &[(&str, &str)] = &[
    ("yandex", "https://yandex.ru/search/?text="),
    ("google", "https://www.google.com/search?q="),
    ("duckduckgo", "https://duckduckgo.com/?q="),
    ("bing", "https://www.bing.com/search?q="),
];

const BROWSER_ARGS: &str = "--lang=ru \
--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,msEdgeShoppingAssistant,msEdgeCollections \
--disable-background-networking";

struct Tabs {
    order: Vec<u32>,
    active: Option<u32>,
    next: u32,
    top: f64,
    ui_extra: f64,
    devtools: HashMap<u32, isize>,
    thumbs: HashMap<u32, String>,
    files: HashSet<String>,
    search: &'static str,
    overlay: (f64, f64, f64),
    tr_lang: String,
    tr_sel: bool,
    tr_ui: String,
    bg: tauri::window::Color,
    asleep: HashMap<u32, String>,
    hidden_at: HashMap<u32, std::time::Instant>,
    sleep_mins: u64,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            order: vec![],
            active: None,
            next: 0,
            top: 118.0,
            ui_extra: 0.0,
            devtools: HashMap::new(),
            thumbs: HashMap::new(),
            files: HashSet::new(),
            search: SEARCH_ENGINES[0].1,
            overlay: (0.0, 0.0, 0.0),
            tr_lang: "ru".into(),
            tr_sel: true,
            tr_ui: "ru".into(),
            bg: BG,
            asleep: HashMap::new(),
            hidden_at: HashMap::new(),
            sleep_mins: 15,
        }
    }
}

struct State(Mutex<Tabs>);

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct TabInfo {
    id: u32,
    url: Option<String>,
    title: Option<String>,
    loading: Option<bool>,
    favicon: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DialogInfo {
    pub id: u32,
    pub tab: u32,
    pub kind: &'static str,
    pub message: String,
    pub default_text: String,
    pub uri: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DownloadInfo {
    pub id: u32,
    pub url: String,
    pub path: String,
    pub name: String,
    pub total: i64,
    pub received: i64,
    pub state: &'static str,
    pub started: u64,
}

fn label(id: u32) -> String {
    format!("tab-{id}")
}

fn id_of(label: &str) -> Option<u32> {
    label.strip_prefix("tab-")?.parse().ok()
}

fn emit(app: &AppHandle, info: TabInfo) {
    let _ = app.emit_to(UI, "tab-updated", info);
}

fn state(app: &AppHandle) -> std::sync::MutexGuard<'_, Tabs> {
    app.state::<State>().inner().0.lock().unwrap()
}

fn app_url(app: &AppHandle, file: &str) -> Option<Url> {
    app.get_webview(UI)?.url().ok()?.join(file).ok()
}

fn resolve(app: &AppHandle, input: &str) -> Url {
    let s = input.trim();
    if let Some(page) = s.strip_prefix("vela://") {
        let (page, frag) = page.split_once('#').unwrap_or((page, ""));
        let page = page.trim_end_matches('/');
        let (page, frag) = if page == "extensions" { ("settings", "extensions") } else { (page, frag) };
        let file = if PAGES.contains(&page) { format!("{page}.html") } else { HOME.into() };
        if let Some(mut u) = app_url(app, &file) {
            if !frag.is_empty() && frag.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
                u.set_fragment(Some(frag));
            }
            return u;
        }
    }
    if let Ok(u) = Url::parse(s) {
        if matches!(u.scheme(), "http" | "https" | "file" | "about" | "chrome-extension") {
            return u;
        }
    }
    let looks_like_host = !s.contains(' ')
        && (s.contains('.') || s.starts_with("localhost"))
        && !s.ends_with('.');
    if looks_like_host {
        if let Ok(u) = Url::parse(&format!("https://{s}")) {
            return u;
        }
    }
    let base = state(app).search;
    let mut u = Url::parse(base).unwrap();
    let key = u.query_pairs().next().map(|(k, _)| k.into_owned()).unwrap_or("q".into());
    u.query_pairs_mut().clear().append_pair(&key, s);
    u
}

fn main_window(app: &AppHandle) -> Window {
    app.get_window("main").expect("main window")
}

fn devtools_width(app: &AppHandle, win: &Window) -> u32 {
    let open = {
        let t = state(app);
        t.active.and_then(|id| t.devtools.get(&id).copied())
    };
    match open {
        #[cfg(windows)]
        Some(h) if native::is_window(h) => {
            let w = win.inner_size().unwrap_or_default().width;
            let scale = win.scale_factor().unwrap_or(1.0);
            ((w as f64 * 0.38).max(380.0 * scale) as u32).min(w.saturating_sub(200))
        }
        _ => 0,
    }
}

fn content_rect(app: &AppHandle, win: &Window) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let scale = win.scale_factor().unwrap_or(1.0);
    let size = win.inner_size().unwrap_or_default();
    let top = (state(app).top * scale).round() as u32;
    let dev = devtools_width(app, win);
    (
        PhysicalPosition::new(0, top as i32),
        PhysicalSize::new(size.width.saturating_sub(dev), size.height.saturating_sub(top)),
    )
}

fn layout(app: &AppHandle) {
    let win = main_window(app);
    let size = win.inner_size().unwrap_or_default();
    let scale = win.scale_factor().unwrap_or(1.0);
    let (active, top, extra) = {
        let t = state(app);
        (t.active, t.top, t.ui_extra)
    };
    if let Some(ui) = app.get_webview(UI) {
        let h = ((top + extra) * scale).round() as u32;
        let _ = ui.set_position(PhysicalPosition::new(0, 0));
        let _ = ui.set_size(PhysicalSize::new(size.width, h.min(size.height)));
    }
    if let Some(w) = app.get_webview(WELCOME) {
        let _ = w.set_position(PhysicalPosition::new(0, 0));
        let _ = w.set_size(size);
        #[cfg(windows)]
        native::raise(&w, 0, 0, 0);
    }
    let (pos, sz) = content_rect(app, &win);
    if let Some(view) = active.and_then(|id| app.get_webview(&label(id))) {
        let _ = view.set_position(pos);
        let _ = view.set_size(sz);
    }
    #[cfg(windows)]
    {
        let t = state(app);
        for (id, h) in t.devtools.iter() {
            if Some(*id) == t.active {
                let caption = (DEVTOOLS_CAPTION * scale).round() as i32;
                native::place_child(*h, sz.width as i32, pos.y, (size.width - sz.width) as i32, sz.height as i32, caption);
            } else {
                native::show(*h, false);
            }
        }
    }
}

fn snapshot(app: &AppHandle, id: u32) {
    #[cfg(windows)]
    if let Some(view) = app.get_webview(&label(id)) {
        let app = app.clone();
        native::capture(&view, move |jpeg| {
            let data = format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(jpeg)
            );
            let mut t = state(&app);
            if t.order.contains(&id) {
                t.thumbs.insert(id, data);
            }
        });
    }
}

fn create_tab(app: &AppHandle, url: Option<Url>) -> tauri::Result<u32> {
    let id = {
        let mut t = state(app);
        t.next += 1;
        t.next
    };
    build_tab(app, id, url)?;
    state(app).order.push(id);
    Ok(id)
}

fn build_tab(app: &AppHandle, id: u32, url: Option<Url>) -> tauri::Result<()> {
    let win = main_window(app);
    let target = match url {
        Some(u) => WebviewUrl::External(u),
        None => WebviewUrl::App(HOME.into()),
    };

    let tr = { let t = state(app); translator_script(&t.tr_lang, t.tr_sel, &t.tr_ui) };
    let (a1, a2, a3, a4) = (app.clone(), app.clone(), app.clone(), app.clone());
    let builder = WebviewBuilder::new(label(id), target)
        .initialization_script(tr)
        .initialization_script(PASSWORDS_JS)
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(state(app).bg)
        .devtools(true)
        .on_document_title_changed(move |wv, title| {
            if let Some(id) = id_of(wv.label()) {
                let url = wv.url().ok().map(|u| u.to_string());
                emit(&a1, TabInfo { id, url, title: Some(title), ..Default::default() });
            }
        })
        .on_page_load(move |wv, p| {
            let Some(id) = id_of(wv.label()) else { return };
            let started = matches!(p.event(), PageLoadEvent::Started);
            emit(
                &a2,
                TabInfo { id, url: Some(p.url().to_string()), loading: Some(started), ..Default::default() },
            );
            if !started {
                let app = a2.clone();
                tauri::async_runtime::spawn(async move {
                    sleep(900).await;
                    if state(&app).active == Some(id) {
                        snapshot(&app, id);
                    }
                });
            }
        })
        .on_navigation(move |u| {
            emit(&a3, TabInfo { id, url: Some(u.to_string()), loading: Some(true), ..Default::default() });
            true
        })
        .on_new_window(move |u, _features| {
            let app = a4.clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(id) = create_tab(&app, Some(u)) {
                    let _ = app.emit_to(UI, "tab-opened", id);
                    activate_tab(&app, id);
                }
            });
            NewWindowResponse::Deny
        });

    let (pos, size) = content_rect(app, &win);
    let view = win.add_child(builder, pos, size)?;
    view.hide()?;
    #[cfg(windows)]
    native::install_tab_hooks(&view, app.clone(), id);
    Ok(())
}

fn activate_tab(app: &AppHandle, id: u32) {
    let prev = {
        let mut t = state(app);
        if !t.order.contains(&id) {
            return;
        }
        t.hidden_at.remove(&id);
        if let Some(p) = t.active.filter(|p| *p != id) {
            t.hidden_at.insert(p, std::time::Instant::now());
        }
        t.active.replace(id)
    };
    let woke = state(app).asleep.remove(&id);
    if let Some(u) = woke {
        let target = Url::parse(&u).ok().filter(|x| x.scheme() == "https" || x.scheme() == "http");
        if build_tab(app, id, target).is_ok() {
            let _ = app.emit_to(UI, "tab-sleep", serde_json::json!({ "id": id, "on": false }));
        }
    }
    if let Some(prev) = prev.filter(|p| *p != id) {
        snapshot(app, prev);
    }
    if let Some(view) = app.get_webview(&label(id)) {
        let (pos, size) = content_rect(app, &main_window(app));
        let _ = view.set_position(pos);
        let _ = view.set_size(size);
        let _ = view.show();
        #[cfg(windows)]
        native::set_memory_low(&view, false);
        let _ = view.set_focus();
    }
    if let Some(prev) = prev.filter(|p| *p != id) {
        if let Some(view) = app.get_webview(&label(prev)) {
            let _ = view.hide();
            #[cfg(windows)]
            native::set_memory_low(&view, true);
        }
    }
    layout(app);
    let _ = app.emit_to(UI, "tab-activated", id);
    if app.get_webview(WELCOME).is_some() {
        set_chrome_visible(app, false);
    }
}

#[tauri::command]
async fn new_tab(app: AppHandle, url: Option<String>) -> Result<u32, String> {
    let target = url.as_deref().map(|u| resolve(&app, u));
    let id = create_tab(&app, target).map_err(|e| e.to_string())?;
    activate_tab(&app, id);
    Ok(id)
}

#[tauri::command]
async fn activate(app: AppHandle, id: u32) {
    activate_tab(&app, id);
}

#[tauri::command]
async fn close_tab(app: AppHandle, id: u32) {
    let (next, last) = {
        let mut t = state(&app);
        let Some(pos) = t.order.iter().position(|x| *x == id) else { return };
        t.order.remove(pos);
        t.devtools.remove(&id);
        t.thumbs.remove(&id);
        t.asleep.remove(&id);
        t.hidden_at.remove(&id);
        let next = if t.active == Some(id) {
            t.order.get(pos).or(t.order.last()).copied()
        } else {
            None
        };
        (next, t.order.is_empty())
    };
    let next = if last { create_tab(&app, None).ok() } else { next };
    if let Some(n) = next {
        activate_tab(&app, n);
    }
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.close();
    }
}

#[tauri::command]
async fn navigate(app: AppHandle, id: u32, input: String) {
    {
        let mut t = state(&app);
        if t.asleep.contains_key(&id) {
            let u = resolve(&app, &input).to_string();
            t.asleep.insert(id, u);
            return;
        }
    }
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.navigate(resolve(&app, &input));
        let _ = view.set_focus();
    }
}

#[tauri::command]
async fn go_home(app: AppHandle, id: u32) {
    if let (Some(view), Some(home)) = (app.get_webview(&label(id)), app_url(&app, HOME)) {
        let _ = view.navigate(home);
    }
}

#[tauri::command]
async fn history(app: AppHandle, id: u32, step: i32) {
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = match step {
            0 => view.reload(),
            s => view.eval(format!("history.go({s})")),
        };
    }
}

#[tauri::command]
async fn set_top(app: AppHandle, px: f64) {
    state(&app).top = px.clamp(40.0, 200.0);
    layout(&app);
}

#[tauri::command]
async fn set_search(app: AppHandle, engine: String) {
    if let Some((_, url)) = SEARCH_ENGINES.iter().find(|(k, _)| *k == engine) {
        state(&app).search = url;
    }
}

#[tauri::command]
async fn ui_extra(app: AppHandle, px: f64) {
    state(&app).ui_extra = px.clamp(0.0, 600.0);
    layout(&app);
    #[cfg(windows)]
    if px > 0.0 {
        if let Some(ui) = app.get_webview(UI) {
            native::remember_ui(&ui);
        }
    }
}

fn place_overlay(app: &AppHandle, height: f64) {
    let Some(ov) = app.get_webview(OVERLAY) else { return };
    let win = main_window(app);
    let scale = win.scale_factor().unwrap_or(1.0);
    let max = win.inner_size().unwrap_or_default().to_logical::<f64>(scale);
    let (x, y, w) = state(app).overlay;
    let x = x.clamp(4.0, (max.width - w - 4.0).max(4.0));
    let h = height.min(max.height - y - 8.0).max(24.0);
    let _ = ov.set_position(LogicalPosition::new(x, y));
    let _ = ov.set_size(LogicalSize::new(w, h));
    #[cfg(windows)]
    native::raise(&ov, (w * scale).round() as i32, (h * scale).round() as i32, (12.0 * scale) as i32);
}

#[tauri::command]
async fn overlay_show(app: AppHandle, x: f64, y: f64, w: f64, h: f64, focus: bool) {
    state(&app).overlay = (x, y, w);
    place_overlay(&app, h);
    if let Some(ov) = app.get_webview(OVERLAY) {
        let _ = ov.show();
        if focus {
            let _ = ov.set_focus();
        }
    }
}

#[tauri::command]
async fn overlay_fit(app: AppHandle, h: f64) {
    place_overlay(&app, h);
}

#[tauri::command]
async fn overlay_hide(app: AppHandle) {
    if let Some(ov) = app.get_webview(OVERLAY) {
        let _ = ov.hide();
    }
    let _ = app.emit_to(UI, "overlay-hidden", ());
}

#[tauri::command]
async fn tab_preview(app: AppHandle, id: u32) -> Option<String> {
    state(&app).thumbs.get(&id).cloned()
}

pub(crate) fn on_dialog(app: &AppHandle, info: DialogInfo) {
    if state(app).active != Some(info.tab) {
        activate_tab(app, info.tab);
    }
    let _ = app.emit_to(UI, "dialog", info);
}

#[tauri::command]
async fn dialog_reply(app: AppHandle, id: u32, ok: bool, text: Option<String>) {
    #[cfg(windows)]
    let _ = app.run_on_main_thread(move || native::dialog_reply(id, ok, text));
}

pub(crate) fn on_download(app: &AppHandle, info: DownloadInfo) {
    if !info.path.is_empty() {
        state(app).files.insert(info.path.clone());
    }
    let _ = app.emit_to(UI, "download", info);
}

fn may_open(app: &AppHandle, path: &str) -> bool {
    let p = std::path::Path::new(path);
    if !p.exists() {
        return false;
    }
    if state(app).files.contains(path) {
        return true;
    }
    match app.path().download_dir() {
        Ok(dir) => p.canonicalize().ok().zip(dir.canonicalize().ok()).is_some_and(|(p, d)| p.starts_with(d)),
        Err(_) => false,
    }
}

#[tauri::command]
async fn download_action(app: AppHandle, id: u32, action: String, path: Option<String>) -> Option<String> {
    match action.as_str() {
        "open" | "folder" => {
            let path = path?;
            if !may_open(&app, &path) {
                return None;
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let mut cmd = std::process::Command::new("explorer.exe");
                if action == "open" {
                    cmd.arg(&path);
                } else {
                    cmd.raw_arg(format!("/select,\"{path}\""));
                }
                let _ = cmd.spawn();
            }
            None
        }
        #[cfg(windows)]
        "pause" | "resume" | "cancel" => {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = app.run_on_main_thread(move || {
                let _ = tx.send(native::download_control(id, &action).map(String::from));
            });
            rx.recv_timeout(Duration::from_secs(2)).ok().flatten()
        }
        _ => None,
    }
}

#[tauri::command]
async fn clear_browsing_data(app: AppHandle) {
    #[cfg(windows)]
    if let Some(ui) = app.get_webview(UI) {
        native::clear_browsing_data(&ui);
    }
}

const PASSWORDS_JS: &str = include_str!("../../ui/passwords.js");

fn on_pw_msg(app: &AppHandle, tab: u32, source: String, json: String) {
    #[derive(serde::Deserialize)]
    struct Req {
        #[serde(rename = "velaPw")]
        kind: String,
        #[serde(default)]
        u: String,
        #[serde(default)]
        p: String,
    }
    let Ok(req) = serde_json::from_str::<Req>(&json) else { return };
    let Some(origin) = passwords::origin_of(&source) else { return };
    match req.kind.as_str() {
        "query" => {
            if !passwords::fill_on() {
                return;
            }
            let list: Vec<_> = passwords::for_origin(app, &origin)
                .into_iter()
                .map(|(u, p)| serde_json::json!({ "u": u, "p": p }))
                .collect();
            if list.is_empty() {
                return;
            }
            let script = format!("window.__velaPwFill && window.__velaPwFill({}, {})", serde_json::json!(origin), serde_json::Value::Array(list));
            if let Some(wv) = app.get_webview(&label(tab)) {
                native::eval(&wv, script, |_| {});
            }
        }
        "used" => passwords::mark_used(app, &origin, &req.u),
        "save" => {
            if let Some((token, update)) = passwords::offer(app, origin.clone(), req.u.clone(), req.p) {
                let host = Url::parse(&origin).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
                let _ = app.emit_to(UI, "pw-offer", serde_json::json!({ "token": token, "host": host, "username": req.u, "update": update, "tab": tab }));
            }
        }
        _ => {}
    }
}

#[tauri::command]
async fn pw_set_fill(on: bool) {
    passwords::set_fill(on);
}

#[tauri::command]
async fn pw_offer_reply(app: AppHandle, token: u64, choice: String) {
    passwords::offer_reply(&app, token, &choice);
    let _ = app.emit("passwords-changed", ());
}

#[tauri::command]
async fn pw_list(app: AppHandle) -> Vec<passwords::LoginView> {
    passwords::list(&app)
}

#[tauri::command]
async fn pw_reveal(app: AppHandle, id: u64) -> Option<String> {
    passwords::reveal(&app, id)
}

#[tauri::command]
async fn pw_delete(app: AppHandle, id: u64) {
    passwords::delete(&app, id);
    let _ = app.emit("passwords-changed", ());
}

#[tauri::command]
async fn pw_clear(app: AppHandle) {
    passwords::clear(&app);
    let _ = app.emit("passwords-changed", ());
}

#[tauri::command]
async fn pw_edit(app: AppHandle, id: u64, username: String, password: String) -> bool {
    let ok = passwords::edit(&app, id, username, password);
    let _ = app.emit("passwords-changed", ());
    ok
}

#[tauri::command]
async fn pw_add(app: AppHandle, url: String, username: String, password: String) -> Result<(), String> {
    passwords::add(&app, &url, username, password)?;
    let _ = app.emit("passwords-changed", ());
    Ok(())
}

#[tauri::command]
async fn pw_import_csv(app: AppHandle, text: String) -> Result<(usize, usize), String> {
    let items = import::parse_csv(&text)?;
    let r = passwords::import(&app, items);
    let _ = app.emit("passwords-changed", ());
    Ok(r)
}

#[tauri::command]
async fn pw_export_csv(app: AppHandle) -> String {
    let list = passwords::list(&app);
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("name,url,username,password\n");
    for l in list {
        let p = passwords::reveal(&app, l.id).unwrap_or_default();
        out.push_str(&format!("{},{},{},{}\n", q(&l.host), q(&l.origin), q(&l.username), q(&p)));
    }
    out
}

#[tauri::command]
async fn import_scan() -> Vec<import::Source> {
    tauri::async_runtime::spawn_blocking(import::scan).await.unwrap_or_default()
}

#[tauri::command]
async fn import_run(app: AppHandle, id: String, bookmarks: bool, history: bool, passwords: bool) -> Result<import::Result, String> {
    let a2 = app.clone();
    let mut res = tauri::async_runtime::spawn_blocking(move || import::run(&id, bookmarks, history, passwords))
        .await
        .map_err(|e| e.to_string())??;
    if !res.logins.is_empty() {
        let (added, updated) = passwords::import(&a2, std::mem::take(&mut res.logins));
        res.passwords = added + updated;
        let _ = app.emit("passwords-changed", ());
    }
    Ok(res)
}

const TRANSLATOR_JS: &str = include_str!("../../ui/translator.js");

fn translator_script(lang: &str, sel: bool, ui: &str) -> String {
    TRANSLATOR_JS.replace("__VELA_CFG__", &serde_json::json!({ "lang": lang, "sel": sel, "ui": ui }).to_string())
}

fn valid_lang(l: &str) -> bool {
    (2..=7).contains(&l.len()) && l.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-')
}

fn translate(texts: &[String], to: &str) -> Option<(Vec<String>, String)> {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    let agent = AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .into()
    });
    let mut out = Vec::with_capacity(texts.len());
    let mut lang = String::new();
    let mut i = 0;
    while i < texts.len() {
        let mut j = i;
        let mut len = 0;
        while j < texts.len() && (j == i || len + texts[j].len() < 4500) {
            len += texts[j].len();
            j += 1;
        }
        let form: Vec<(&str, &str)> = texts[i..j].iter().map(|t| ("q", t.as_str())).collect();
        let mut resp = agent
            .post("https://translate.googleapis.com/translate_a/t")
            .query("client", "gtx")
            .query("sl", "auto")
            .query("tl", to)
            .query("dt", "t")
            .send_form(form)
            .ok()?;
        let v: serde_json::Value = serde_json::from_str(&resp.body_mut().read_to_string().ok()?).ok()?;
        let arr = v.as_array()?;
        let items: Vec<serde_json::Value> = if j - i == 1 && arr.first().is_some_and(|x| x.is_string()) {
            vec![v.clone()]
        } else {
            arr.clone()
        };
        for (k, it) in items.iter().enumerate() {
            let (t, l) = match it {
                serde_json::Value::String(s) => (s.clone(), String::new()),
                serde_json::Value::Array(a) => (
                    a.first().and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    a.get(1).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                ),
                _ => (texts[i + k].clone(), String::new()),
            };
            if lang.is_empty() && !l.is_empty() {
                lang = l;
            }
            out.push(t);
        }
        while out.len() < j {
            out.push(texts[out.len()].clone());
        }
        i = j;
    }
    Some((out, lang))
}

fn on_translate_msg(app: &AppHandle, tab: u32, json: String) {
    #[derive(serde::Deserialize)]
    struct Req {
        #[serde(rename = "velaTr")]
        id: u64,
        texts: Vec<String>,
        to: String,
    }
    let Ok(req) = serde_json::from_str::<Req>(&json) else { return };
    if !valid_lang(&req.to) || req.texts.len() > 400 {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let res = translate(&req.texts, &req.to)
            .map(|(t, l)| serde_json::json!({ "texts": t, "lang": l }))
            .unwrap_or(serde_json::Value::Null);
        let script = format!("window.__velaTrDone && window.__velaTrDone({}, {})", req.id, res);
        let a2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(wv) = a2.get_webview(&label(tab)) {
                native::eval(&wv, script, |_| {});
            }
        });
    });
}

#[tauri::command]
async fn set_translate(app: AppHandle, lang: String, sel: bool, ui: String) {
    if !valid_lang(&lang) || !valid_lang(&ui) {
        return;
    }
    let ids = {
        let mut t = state(&app);
        t.tr_lang = lang.clone();
        t.tr_sel = sel;
        t.tr_ui = ui.clone();
        t.order.clone()
    };
    let script = format!("window.__velaCfg && window.__velaCfg({})", serde_json::json!({ "lang": lang, "sel": sel, "ui": ui }));
    for id in ids {
        if let Some(wv) = app.get_webview(&label(id)) {
            native::eval(&wv, script.clone(), |_| {});
        }
    }
}

#[tauri::command]
async fn translate_page(app: AppHandle, id: u32, on: bool) {
    let lang = state(&app).tr_lang.clone();
    let script = if on {
        format!("window.__velaTranslatePage && window.__velaTranslatePage({})", serde_json::json!(lang))
    } else {
        "window.__velaRestore && window.__velaRestore()".to_string()
    };
    if let Some(wv) = app.get_webview(&label(id)) {
        native::eval(&wv, script, |_| {});
    }
}

#[tauri::command]
async fn set_theme_bg(app: AppHandle, rgb: [u8; 3], panel: [u8; 3]) {
    let c = tauri::window::Color(rgb[0], rgb[1], rgb[2], 255);
    let p = tauri::window::Color(panel[0], panel[1], panel[2], 255);
    let ids = { let mut t = state(&app); t.bg = c; t.order.clone() };
    let _ = main_window(&app).set_background_color(Some(c));
    for id in ids {
        if let Some(wv) = app.get_webview(&label(id)) {
            let _ = wv.set_background_color(Some(c));
        }
    }
    if let Some(ui) = app.get_webview(UI) { let _ = ui.set_background_color(Some(p)); }
    if let Some(ov) = app.get_webview(OVERLAY) { let _ = ov.set_background_color(Some(p)); }
}

const EXT_POPUP: &str = "extpop";
static POPUP_AT: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExtView {
    id: String,
    name: String,
    enabled: bool,
    store: String,
    sid: String,
    version: String,
    icon: String,
    popup: String,
    options: String,
}

async fn recv<T: Send + 'static>(rx: std::sync::mpsc::Receiver<T>) -> Option<T> {
    tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(Duration::from_secs(30)).ok())
        .await
        .ok()
        .flatten()
}

fn ui_view(app: &AppHandle) -> Result<tauri::Webview, String> {
    app.get_webview(UI).ok_or_else(|| "Окно недоступно".to_string())
}

async fn engine_list(app: &AppHandle) -> Vec<native::ExtState> {
    let Ok(ui) = ui_view(app) else { return vec![] };
    let (tx, rx) = std::sync::mpsc::channel();
    native::ext_list(&ui, move |l| { let _ = tx.send(l); });
    recv(rx).await.unwrap_or_default()
}

async fn engine_remove(app: &AppHandle, wid: String) {
    let Ok(ui) = ui_view(app) else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    native::ext_remove(&ui, wid, move || { let _ = tx.send(()); });
    recv(rx).await;
}

fn ext_changed(app: &AppHandle) {
    let _ = app.emit("extensions-changed", ());
}

#[tauri::command]
async fn ext_install(app: AppHandle, store: String, id: String) -> Result<String, String> {
    if !ext::valid_id(&store, &id) {
        return Err("Неверный адрес расширения".into());
    }
    let a2 = app.clone();
    let (s2, i2) = (store.clone(), id.clone());
    let mut meta = tauri::async_runtime::spawn_blocking(move || ext::download(&a2, &s2, &i2))
        .await
        .map_err(|e| e.to_string())??;

    let mut list = ext::load(&app);
    if let Some(old) = list.iter().find(|m| m.store == store && m.sid == id) {
        engine_remove(&app, old.wid.clone()).await;
    }
    let ui = ui_view(&app)?;
    let (tx, rx) = std::sync::mpsc::channel();
    native::ext_add(&ui, meta.dir.clone(), move |r| { let _ = tx.send(r); });
    match recv(rx).await {
        Some(Ok(st)) => {
            meta.wid = st.id;
            if !st.name.is_empty() && !st.name.starts_with("__MSG_") {
                meta.name = st.name;
            }
            let name = meta.name.clone();
            list.retain(|m| !(m.store == store && m.sid == id));
            list.push(meta);
            ext::save(&app, &list);
            ext_changed(&app);
            Ok(name)
        }
        other => {
            let _ = std::fs::remove_dir_all(&meta.dir);
            let msg = match other {
                Some(Err(e)) => e,
                _ => "Движок не ответил".into(),
            };
            Err(if msg.contains("anifest") && msg.contains('2') {
                "Это расширение устарело (Manifest V2): Chromium его больше не запускает".into()
            } else {
                format!("Не удалось подключить расширение: {msg}")
            })
        }
    }
}

#[tauri::command]
async fn ext_list(app: AppHandle) -> Vec<ExtView> {
    let metas = ext::load(&app);
    engine_list(&app)
        .await
        .into_iter()
        .filter(|s| metas.iter().any(|m| m.wid == s.id))
        .map(|s| {
            let m = metas.iter().find(|m| m.wid == s.id).cloned().unwrap_or_default();
            ExtView {
                name: if m.name.is_empty() { s.name.clone() } else { m.name.clone() },
                icon: ext::icon_data(&m),
                id: s.id,
                enabled: s.enabled,
                store: m.store,
                sid: m.sid,
                version: m.version,
                popup: m.popup,
                options: m.options,
            }
        })
        .collect()
}

#[tauri::command]
async fn ext_toggle(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    let ui = ui_view(&app)?;
    let (tx, rx) = std::sync::mpsc::channel();
    native::ext_enable(&ui, id, on, move || { let _ = tx.send(()); });
    recv(rx).await;
    ext_changed(&app);
    Ok(())
}

#[tauri::command]
async fn ext_uninstall(app: AppHandle, id: String) {
    engine_remove(&app, id.clone()).await;
    let mut list = ext::load(&app);
    if let Some(m) = list.iter().find(|m| m.wid == id) {
        let _ = std::fs::remove_dir_all(&m.dir);
    }
    list.retain(|m| m.wid != id);
    ext::save(&app, &list);
    ext_changed(&app);
}

#[tauri::command]
async fn ext_popup(app: AppHandle, id: String, page: String, x: f64, y: f64) -> Result<(), String> {
    if !id.bytes().all(|c| c.is_ascii_lowercase()) || page.contains("..") {
        return Err("bad id".into());
    }
    let url: Url = format!("chrome-extension://{id}/{page}").parse().map_err(|_| "bad url")?;
    *POPUP_AT.lock().unwrap() = (x, y);
    let win = main_window(&app);
    if let Some(pop) = app.get_webview(EXT_POPUP) {
        let _ = pop.hide();
        let _ = pop.set_size(LogicalSize::new(200.0, 60.0));
        let _ = pop.navigate(url);
        return Ok(());
    }
    let a2 = app.clone();
    let builder = WebviewBuilder::new(EXT_POPUP, WebviewUrl::External(url))
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(tauri::window::Color(28, 28, 28, 255))
        .on_page_load(move |wv, p| {
            if matches!(p.event(), PageLoadEvent::Finished) {
                fit_popup(&a2, &wv, true);
            }
        });
    let pop = win
        .add_child(builder, LogicalPosition::new(x - 200.0, y), LogicalSize::new(200.0, 60.0))
        .map_err(|e| e.to_string())?;
    let _ = pop.hide();
    let a3 = app.clone();
    native::on_lost_focus(&pop, move || {
        if let Some(p) = a3.get_webview(EXT_POPUP) {
            let _ = p.hide();
        }
    });
    Ok(())
}

fn fit_popup(app: &AppHandle, wv: &tauri::Webview, first: bool) {
    const MEASURE: &str = "(()=>{const d=document.documentElement,b=document.body||d;\
        return [Math.max(d.scrollWidth,b.scrollWidth),Math.max(d.scrollHeight,b.scrollHeight)]})()";
    let app = app.clone();
    native::eval(wv, MEASURE.to_string(), move |json| {
        let Some(pop) = app.get_webview(EXT_POPUP) else { return };
        let v: Vec<f64> = serde_json::from_str(&json).unwrap_or_default();
        let (w, h) = (v.first().copied().unwrap_or(320.0), v.get(1).copied().unwrap_or(400.0));
        let win = main_window(&app);
        let scale = win.scale_factor().unwrap_or(1.0);
        let max = win.inner_size().unwrap_or_default().to_logical::<f64>(scale);
        let (x, y) = *POPUP_AT.lock().unwrap();
        let w = w.clamp(160.0, 800.0);
        let h = h.clamp(40.0, 600f64.min(max.height - y - 8.0));
        let _ = pop.set_position(LogicalPosition::new((x - w).clamp(4.0, max.width - w - 4.0), y));
        let _ = pop.set_size(LogicalSize::new(w, h));
        native::raise(&pop, (w * scale).round() as i32, (h * scale).round() as i32, (12.0 * scale) as i32);
        if first {
            let _ = pop.show();
            let _ = pop.set_focus();
            let a2 = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(350));
                let a3 = a2.clone();
                let _ = a2.run_on_main_thread(move || {
                    if let Some(p) = a3.get_webview(EXT_POPUP) {
                        fit_popup(&a3, &p, false);
                    }
                });
            });
        }
    });
}

#[tauri::command]
async fn ext_popup_hide(app: AppHandle) {
    if let Some(p) = app.get_webview(EXT_POPUP) {
        let _ = p.hide();
    }
}

#[tauri::command]
async fn suggest(q: String) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || fetch_suggest(&q))
        .await
        .unwrap_or_default()
}

fn fetch_suggest(q: &str) -> Vec<String> {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    let agent = AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_millis(1500)))
            .build()
            .into()
    });
    let Ok(mut resp) = agent
        .get("https://suggest.yandex.ru/suggest-ff.cgi")
        .query("part", q)
        .query("uil", "ru")
        .call()
    else {
        return vec![];
    };
    let Ok(body) = resp.body_mut().read_to_string() else { return vec![] };
    serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get(1)?.as_array().cloned())
        .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).take(5).collect())
        .unwrap_or_default()
}

#[tauri::command]
async fn toggle_devtools(app: AppHandle, id: u32) {
    #[cfg(windows)]
    {
        let existing = state(&app).devtools.get(&id).copied();
        if let Some(h) = existing.filter(|h| native::is_window(*h)) {
            native::close(h);
            state(&app).devtools.remove(&id);
            layout(&app);
            return;
        }
        let Some(view) = app.get_webview(&label(id)) else { return };
        let Some(pid) = native::open_devtools(&view) else { return };
        let known: Vec<isize> = state(&app).devtools.values().copied().collect();
        let parent = main_window(&app).hwnd().map(|h| h.0 as isize).unwrap_or(0);
        for _ in 0..40 {
            sleep(75).await;
            if let Some(h) = native::find_devtools(pid, &known) {
                native::embed(h, parent);
                if let Some(ui) = app.get_webview(UI) {
                    native::remember_ui(&ui);
                }
                state(&app).devtools.insert(id, h);
                layout(&app);
                watch_devtools(app.clone(), id, h);
                return;
            }
        }
    }
}

async fn sleep(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(Duration::from_millis(ms))).await;
}

#[cfg(windows)]
fn watch_devtools(app: AppHandle, id: u32, h: isize) {
    tauri::async_runtime::spawn(async move {
        loop {
            sleep(400).await;
            if !native::is_window(h) {
                let removed = {
                    let mut t = state(&app);
                    if t.devtools.get(&id) == Some(&h) {
                        t.devtools.remove(&id);
                        true
                    } else {
                        false
                    }
                };
                if removed {
                    let a = app.clone();
                    let _ = app.run_on_main_thread(move || layout(&a));
                }
                return;
            }
            if !state(&app).devtools.values().any(|x| *x == h) {
                return;
            }
        }
    });
}

pub(crate) fn on_shortcut(app: &AppHandle, id: u32, action: &'static str) {
    match action {
        "devtools" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { toggle_devtools(app, id).await });
        }
        "focus-address" => {
            if let Some(ui) = app.get_webview(UI) {
                let _ = ui.set_focus();
            }
            let _ = app.emit_to(UI, "shortcut", action);
        }
        _ => {
            let _ = app.emit_to(UI, "shortcut", action);
        }
    }
}

pub(crate) fn on_favicon(app: &AppHandle, id: u32, uri: String) {
    emit(app, TabInfo { id, favicon: Some(uri), ..Default::default() });
}

#[tauri::command]
async fn vpn_fetch(url: String) -> Result<vpn::Subscription, String> {
    tauri::async_runtime::spawn_blocking(move || vpn::fetch(&url)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn vpn_ping(targets: Vec<(String, u16)>) -> Vec<Option<u32>> {
    tauri::async_runtime::spawn_blocking(move || vpn::ping(targets)).await.unwrap_or_default()
}

#[tauri::command]
async fn vpn_connect(app: AppHandle, uri: String, name: String) -> Result<u32, String> {
    let _ = app.emit("vpn-state", serde_json::json!({ "state": "connecting", "name": name }));
    let dir = app.path().app_local_data_dir().unwrap_or_default().join("vpn");
    let res = tauri::async_runtime::spawn_blocking(move || vpn::connect(&uri, &dir))
        .await
        .map_err(|e| e.to_string())?;
    match &res {
        Ok(ms) => { let _ = app.emit("vpn-state", serde_json::json!({ "state": "on", "name": name, "ms": ms })); }
        Err(e) => { let _ = app.emit("vpn-state", serde_json::json!({ "state": "off", "error": e })); }
    }
    res
}

#[tauri::command]
async fn vpn_disconnect(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(vpn::stop).await.ok();
    let _ = app.emit("vpn-state", serde_json::json!({ "state": "off" }));
}

#[tauri::command]
async fn vpn_status() -> bool {
    if vpn::is_on() && !vpn::core_alive() {
        vpn::stop();
    }
    vpn::is_on()
}

static PENDING_UPDATE: Mutex<Option<tauri_plugin_updater::Update>> = Mutex::new(None);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    version: String,
    current: String,
    notes: String,
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|_| "Не удалось проверить обновления".to_string())?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().unwrap_or_default(),
    });
    *PENDING_UPDATE.lock().unwrap() = update;
    Ok(info)
}

#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    let update = PENDING_UPDATE.lock().unwrap().take().ok_or("Обновление не найдено")?;
    let a1 = app.clone();
    let mut got: usize = 0;
    let bytes = update
        .download(
            move |chunk, total| {
                got += chunk;
                let _ = a1.emit("update-progress", serde_json::json!({ "got": got, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|_| "Не удалось скачать обновление".to_string())?;
    let _ = app.emit("update-ready", ());
    vpn::stop();
    update.install(bytes).map_err(|e| format!("Не удалось установить обновление: {e}"))?;
    app.restart();
}

const WELCOME: &str = "welcome";

#[tauri::command]
async fn set_tab_sleep(app: AppHandle, mins: u64) {
    state(&app).sleep_mins = mins;
}

fn sleep_idle_tabs(app: &AppHandle) {
    let (mins, list) = {
        let t = state(app);
        let list: Vec<u32> = t
            .order
            .iter()
            .copied()
            .filter(|id| Some(*id) != t.active && !t.asleep.contains_key(id) && !t.devtools.contains_key(id))
            .filter(|id| t.hidden_at.get(id).is_some_and(|h| h.elapsed() >= Duration::from_secs(t.sleep_mins * 60)))
            .collect();
        (t.sleep_mins, list)
    };
    if mins == 0 {
        return;
    }
    for id in list {
        let Some(view) = app.get_webview(&label(id)) else { continue };
        let Ok(url) = view.url() else { continue };
        if url.scheme() != "https" && url.scheme() != "http" || url.host_str().is_some_and(|h| h.ends_with("tauri.localhost")) {
            continue;
        }
        let app = app.clone();
        #[cfg(windows)]
        native::playing_audio(&view.clone(), move |playing| {
            if playing {
                return;
            }
            {
                let mut t = state(&app);
                if t.active == Some(id) || !t.order.contains(&id) {
                    return;
                }
                t.asleep.insert(id, url.to_string());
                t.hidden_at.remove(&id);
            }
            let v = view.clone();
            let _ = app.run_on_main_thread(move || { let _ = v.close(); });
            let _ = app.emit_to(UI, "tab-sleep", serde_json::json!({ "id": id, "on": true }));
        });
    }
}

#[tauri::command]
async fn reorder_tabs(app: AppHandle, ids: Vec<u32>) {
    let mut t = state(&app);
    if ids.len() == t.order.len() && ids.iter().all(|i| t.order.contains(i)) {
        t.order = ids;
    }
}

fn set_chrome_visible(app: &AppHandle, on: bool) {
    let active = state(app).active;
    let mut views: Vec<tauri::Webview> = [UI, OVERLAY].iter().filter_map(|l| app.get_webview(l)).collect();
    if let Some(v) = active.and_then(|id| app.get_webview(&label(id))) {
        views.push(v);
    }
    for v in views {
        if on {
            if v.label() != OVERLAY {
                let _ = v.show();
            }
        } else {
            let _ = v.hide();
        }
    }
    if on {
        layout(app);
    }
}

#[tauri::command]
async fn welcome_show(app: AppHandle) -> Result<(), String> {
    if app.get_webview(WELCOME).is_some() {
        return Ok(());
    }
    let win = main_window(&app);
    let scale = win.scale_factor().unwrap_or(1.0);
    let size = win.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let bg = state(&app).bg;
    let view = WebviewBuilder::new(WELCOME, WebviewUrl::App("welcome.html".into()))
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(bg)
        .devtools(cfg!(debug_assertions));
    let wv = win.add_child(view, LogicalPosition::new(0.0, 0.0), LogicalSize::new(size.width, size.height))
        .map_err(|e| e.to_string())?;
    set_chrome_visible(&app, false);
    #[cfg(windows)]
    native::raise(&wv, 0, 0, 0);
    let _ = wv.set_focus();
    Ok(())
}

#[tauri::command]
async fn welcome_raise(app: AppHandle) {
    #[cfg(windows)]
    if let Some(w) = app.get_webview(WELCOME) {
        native::raise(&w, 0, 0, 0);
        let _ = w.set_focus();
    }
}

#[tauri::command]
async fn welcome_close(app: AppHandle) {
    if let Some(w) = app.get_webview(WELCOME) {
        let _ = w.close();
    }
    set_chrome_visible(&app, true);
    if let Some(ui) = app.get_webview(UI) {
        let _ = ui.set_focus();
    }
}

fn browser_args() -> &'static str {
    static ARGS: OnceLock<String> = OnceLock::new();
    ARGS.get_or_init(|| {
        format!(
            "{BROWSER_ARGS} --proxy-server=http://127.0.0.1:{} --force-webrtc-ip-handling-policy=disable_non_proxied_udp",
            vpn::start_proxy()
        )
    })
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State(Mutex::new(Tabs::default())))
        .invoke_handler(tauri::generate_handler![
            new_tab, activate, close_tab, navigate, go_home, history, set_top, set_search,
            ui_extra, overlay_show, overlay_fit, overlay_hide, tab_preview, dialog_reply,
            download_action, clear_browsing_data, suggest, toggle_devtools,
            ext_install, ext_list, ext_toggle, ext_uninstall, ext_popup, ext_popup_hide,
            set_translate, translate_page, set_theme_bg,
            vpn_fetch, vpn_ping, vpn_connect, vpn_disconnect, vpn_status,
            app_version, update_check, update_install,
            pw_set_fill, pw_offer_reply, pw_list, pw_reveal, pw_delete, pw_clear, pw_edit, pw_add, pw_import_csv, pw_export_csv,
            import_scan, import_run, welcome_show, welcome_raise, welcome_close, reorder_tabs, set_tab_sleep
        ])
        .setup(|app| {
            let win = tauri::window::WindowBuilder::new(app, "main")
                .title("Vela")
                .inner_size(1280.0, 800.0)
                .min_inner_size(640.0, 400.0)
                .decorations(false)
                .shadow(true)
                .background_color(BG)
                .center()
                .build()?;

            let w = win.inner_size()?.to_logical::<f64>(win.scale_factor()?);
            let ui = WebviewBuilder::new(UI, WebviewUrl::App("index.html".into()))
                .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
                .background_color(tauri::window::Color(11, 11, 11, 255))
                .devtools(cfg!(debug_assertions));
            let top = state(app.handle()).top;
            win.add_child(ui, LogicalPosition::new(0.0, 0.0), LogicalSize::new(w.width, top))?;

            let overlay = WebviewBuilder::new(OVERLAY, WebviewUrl::App("overlay.html".into()))
                .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
                .background_color(tauri::window::Color(28, 28, 28, 255))
                .devtools(cfg!(debug_assertions));
            let ov = win.add_child(overlay, LogicalPosition::new(0.0, 0.0), LogicalSize::new(10.0, 10.0))?;
            ov.hide()?;

            let sleeper = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    sleep(60_000).await;
                    let a = sleeper.clone();
                    let _ = sleeper.run_on_main_thread(move || sleep_idle_tabs(&a));
                }
            });
            let handle = app.handle().clone();
            win.on_window_event(move |e| {
                if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
                    layout(&handle);
                    let _ = handle.emit_to(UI, "resized", ());
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("не удалось запустить Vela")
        .run(|_, e| {
            if let tauri::RunEvent::Exit = e {
                vpn::stop();
            }
        });
}
