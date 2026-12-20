#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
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
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod defaults;
#[cfg(windows)]
mod launch;

const UI: &str = "ui";
const MAIN: &str = "main";
const OVERLAY: &str = "overlay";
const HOME: &str = "home.html";
const PAGES: &[&str] = &["settings", "history", "downloads", "extensions"];
const ZOOMS: &[f64] = &[0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0];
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

#[derive(Default)]
struct Win {
    order: Vec<u32>,
    active: Option<u32>,
    ui_extra: f64,
    top: Option<f64>,
    overlay: (f64, f64, f64),
    f11: bool,
    page_full: Option<u32>,
    split: Vec<u32>,
    ratios: Vec<f64>,
    side: bool,
}

impl Win {
    fn full(&self) -> bool {
        self.f11 || self.page_full.is_some()
    }
}

struct Tabs {
    wins: HashMap<String, Win>,
    owner: HashMap<u32, String>,
    meta: HashMap<u32, TabInfo>,
    focused: String,
    next: u32,
    next_win: u32,
    spare: Option<String>,
    top: f64,
    devtools: HashMap<u32, isize>,
    thumbs: HashMap<u32, String>,
    files: HashSet<String>,
    search: &'static str,
    tr_lang: String,
    tr_sel: bool,
    tr_ui: String,
    bg: tauri::window::Color,
    asleep: HashMap<u32, String>,
    minis: HashSet<u32>,
    hidden_at: HashMap<u32, std::time::Instant>,
    sleep_mins: u64,
    zoom: f64,
    sites: HashMap<String, f64>,
    zooms: HashMap<u32, f64>,
    mail: String,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            wins: HashMap::new(),
            owner: HashMap::new(),
            meta: HashMap::new(),
            focused: MAIN.into(),
            next: 0,
            next_win: 1,
            spare: None,
            top: 118.0,
            devtools: HashMap::new(),
            thumbs: HashMap::new(),
            files: HashSet::new(),
            search: SEARCH_ENGINES[0].1,
            tr_lang: "ru".into(),
            tr_sel: true,
            tr_ui: "ru".into(),
            bg: BG,
            asleep: HashMap::new(),
            minis: HashSet::new(),
            hidden_at: HashMap::new(),
            sleep_mins: 15,
            zoom: 1.0,
            sites: HashMap::new(),
            zooms: HashMap::new(),
            mail: "yandex".into(),
        }
    }
}

impl Tabs {
    fn win(&mut self, w: &str) -> &mut Win {
        self.wins.entry(w.to_string()).or_default()
    }
    fn top_in(&self, w: &str) -> f64 {
        self.wins.get(w).and_then(|x| x.top).unwrap_or(self.top)
    }
    fn active_in(&self, w: &str) -> Option<u32> {
        self.wins.get(w).and_then(|x| x.active)
    }
    fn is_active(&self, id: u32) -> bool {
        self.owner.get(&id).is_some_and(|w| self.active_in(w) == Some(id))
    }
    fn split_shown(&self, w: &str) -> Vec<u32> {
        match self.wins.get(w) {
            Some(x) if x.page_full.is_none() && x.split.len() >= 2 && x.active.is_some_and(|a| x.split.contains(&a)) => x.split.clone(),
            _ => Vec::new(),
        }
    }
    fn in_split(&self, id: u32) -> bool {
        self.owner.get(&id).and_then(|w| self.wins.get(w)).is_some_and(|x| x.split.contains(&id))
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

fn ui_label(w: &str) -> String {
    if w == MAIN { UI.into() } else { format!("{UI}-{w}") }
}

fn ov_label(w: &str) -> String {
    if w == MAIN { OVERLAY.into() } else { format!("{OVERLAY}-{w}") }
}

fn pop_label(w: &str) -> String {
    if w == MAIN { EXT_POPUP.into() } else { format!("{EXT_POPUP}-{w}") }
}

fn owner(app: &AppHandle, id: u32) -> Option<String> {
    state(app).owner.get(&id).cloned()
}

fn tab_ui(app: &AppHandle, id: u32) -> String {
    ui_label(&owner(app, id).unwrap_or_else(|| MAIN.into()))
}

fn win_of(wv: &tauri::Webview) -> String {
    wv.window().label().to_string()
}

fn emit(app: &AppHandle, info: TabInfo) {
    {
        let mut t = state(app);
        let m = t.meta.entry(info.id).or_insert_with(|| TabInfo { id: info.id, ..Default::default() });
        if info.url.is_some() { m.url = info.url.clone(); }
        if info.title.is_some() { m.title = info.title.clone(); }
        if info.loading.is_some() { m.loading = info.loading; }
        if info.favicon.is_some() { m.favicon = info.favicon.clone(); }
    }
    let ui = tab_ui(app, info.id);
    let _ = app.emit_to(ui.as_str(), "tab-updated", info);
}

fn state(app: &AppHandle) -> std::sync::MutexGuard<'_, Tabs> {
    app.state::<State>().inner().0.lock().unwrap()
}

pub(crate) fn data_dir(app: &AppHandle) -> std::path::PathBuf {
    let dir = app.path().app_local_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    if cfg!(debug_assertions) { dir.with_file_name("ru.vela.browser.dev") } else { dir }
}

fn app_url(app: &AppHandle, file: &str) -> Option<Url> {
    ui_view(app).ok()?.url().ok()?.join(file).ok()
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

fn content_rect(app: &AppHandle, win: &Window) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let scale = win.scale_factor().unwrap_or(1.0);
    let size = win.inner_size().unwrap_or_default();
    let (top, side) = {
        let t = state(app);
        let full = t.wins.get(win.label()).is_some_and(|w| w.full());
        let side = !full && t.wins.get(win.label()).is_some_and(|w| w.side);
        (if full { 0 } else { (t.top_in(win.label()) * scale).round() as u32 }, if side { (SIDE_W * scale).round() as u32 } else { 0 })
    };
    (PhysicalPosition::new(0, top as i32), PhysicalSize::new(size.width.saturating_sub(side).max(1), size.height.saturating_sub(top)))
}

fn layout(app: &AppHandle, w: &str) {
    let Some(win) = app.get_window(w) else { return };
    let size = win.inner_size().unwrap_or_default();
    let scale = win.scale_factor().unwrap_or(1.0);
    let (active, top, extra) = {
        let t = state(app);
        (t.active_in(w), t.top_in(w), t.wins.get(w).map(|x| x.ui_extra).unwrap_or(0.0))
    };
    if let Some(ui) = app.get_webview(&ui_label(w)) {
        let h = ((top + extra) * scale).round() as u32;
        let _ = ui.set_position(PhysicalPosition::new(0, 0));
        let _ = ui.set_size(PhysicalSize::new(size.width, h.min(size.height)));
    }
    if let Some(wv) = app.get_webview(WELCOME).filter(|_| w == MAIN) {
        let _ = wv.set_position(PhysicalPosition::new(0, 0));
        let _ = wv.set_size(size);
        #[cfg(windows)]
        native::raise(&wv, 0, 0, 0);
    }
    let (shown, ratios, side) = {
        let t = state(app);
        let x = t.wins.get(w);
        (t.split_shown(w), x.map(|x| x.ratios.clone()).unwrap_or_default(), x.is_some_and(|x| x.side && !x.full()))
    };
    if let Some(sv) = app.get_webview(&side_label(w)) {
        if side {
            let (p, s) = content_rect(app, &win);
            let sw = (SIDE_W * scale).round() as u32;
            let _ = sv.set_position(PhysicalPosition::new(size.width.saturating_sub(sw) as i32, p.y));
            let _ = sv.set_size(PhysicalSize::new(sw, s.height));
            let _ = sv.show();
        } else {
            let _ = sv.hide();
        }
    }
    if shown.len() >= 2 {
        for (id, (p, s)) in shown.iter().zip(split_rects(app, &win, &ratios, shown.len())) {
            if let Some(view) = app.get_webview(&label(*id)) {
                let _ = view.set_position(p);
                let _ = view.set_size(s);
                let _ = view.show();
            }
        }
        return;
    }
    let (pos, sz) = content_rect(app, &win);
    if let Some(view) = active.and_then(|id| app.get_webview(&label(id))) {
        let _ = view.set_position(pos);
        let _ = view.set_size(sz);
    }
}

const SPLIT_GAP: f64 = 6.0;
const SIDE_W: f64 = 400.0;

fn side_label(w: &str) -> String {
    format!("side-{w}")
}

#[tauri::command]
async fn side_toggle(app: AppHandle, webview: tauri::Webview) -> bool {
    let w = if webview.label().starts_with("side-") { webview.label()["side-".len()..].to_string() } else { win_of(&webview) };
    let Some(win) = app.get_window(&w) else { return false };
    let on = {
        let mut t = state(&app);
        let x = t.win(&w);
        x.side = !x.side;
        x.side
    };
    if on && app.get_webview(&side_label(&w)).is_none() {
        let bg = state(&app).bg;
        let builder = WebviewBuilder::new(side_label(&w), WebviewUrl::App("tpanel.html".into()))
            .additional_browser_args(browser_args())
            .browser_extensions_enabled(true)
            .background_color(bg);
        if let Ok(view) = win.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(SIDE_W, 400.0)) {
            let _ = view.hide();
        }
    }
    layout(&app, &w);
    if on {
        if let Some(sv) = app.get_webview(&side_label(&w)) {
            let _ = sv.set_focus();
            let _ = sv.eval("window.__sideFocus && window.__sideFocus()");
        }
    } else {
        let active = state(&app).active_in(&w);
        if let Some(v) = active.and_then(|id| app.get_webview(&label(id))) {
            let _ = v.set_focus();
        }
    }
    let _ = app.emit_to(ui_label(&w).as_str(), "side", on);
    on
}

fn split_rects(app: &AppHandle, win: &Window, ratios: &[f64], n: usize) -> Vec<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    let (pos, size) = content_rect(app, win);
    let scale = win.scale_factor().unwrap_or(1.0);
    let gap = (SPLIT_GAP * scale).round() as i32;
    let width = size.width as i32;
    let total = (width - gap * (n as i32 - 1)).max(n as i32) as f64;
    let mut x = 0;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = ratios.get(i).copied().unwrap_or(1.0 / n as f64);
        let w = if i + 1 == n { (width - x).max(1) } else { (total * r).round().max(1.0) as i32 };
        out.push((PhysicalPosition::new(pos.x + x, pos.y), PhysicalSize::new(w as u32, size.height)));
        x += w + gap;
    }
    out
}

fn emit_split(app: &AppHandle, w: &str) {
    let (ids, ratios) = {
        let t = state(app);
        t.wins.get(w).map(|x| (x.split.clone(), x.ratios.clone())).unwrap_or_default()
    };
    let _ = app.emit_to(ui_label(w).as_str(), "split", serde_json::json!({ "ids": ids, "ratios": ratios }));
}

fn hide_tabs(app: &AppHandle, ids: &[u32]) {
    let now = std::time::Instant::now();
    for id in ids {
        state(app).hidden_at.insert(*id, now);
        if let Some(view) = app.get_webview(&label(*id)) {
            let _ = view.hide();
            #[cfg(windows)]
            native::set_memory_low(&view, true);
        }
    }
}

fn split_drop(app: &AppHandle, id: u32) -> Option<u32> {
    let w = owner(app, id)?;
    let (hide, mate) = {
        let mut t = state(app);
        let before = t.split_shown(&w);
        let win = t.win(&w);
        let pos = win.split.iter().position(|x| *x == id)?;
        win.split.remove(pos);
        if win.ratios.len() > pos {
            win.ratios.remove(pos);
        }
        let mate = win.split.first().copied();
        if win.split.len() < 2 {
            win.split.clear();
            win.ratios.clear();
        } else {
            let sum: f64 = win.ratios.iter().sum();
            win.ratios.iter_mut().for_each(|r| *r /= sum);
        }
        let active = win.active;
        let after = t.split_shown(&w);
        let hide: Vec<u32> = before.into_iter().filter(|x| *x != id && Some(*x) != active && !after.contains(x) && Some(*x) != mate).collect();
        (hide, mate)
    };
    hide_tabs(app, &hide);
    emit_split(app, &w);
    layout(app, &w);
    mate
}

fn split_clear(app: &AppHandle, w: &str) {
    let hide = {
        let mut t = state(app);
        let before = t.split_shown(w);
        let win = t.win(w);
        win.split.clear();
        win.ratios.clear();
        let active = win.active;
        before.into_iter().filter(|x| Some(*x) != active).collect::<Vec<_>>()
    };
    hide_tabs(app, &hide);
    emit_split(app, w);
    layout(app, w);
}

#[tauri::command]
async fn split_set(app: AppHandle, webview: tauri::Webview, ids: Vec<u32>, ratios: Option<Vec<f64>>) {
    let w = win_of(&webview);
    let focus = {
        let mut t = state(&app);
        let mut list: Vec<u32> = Vec::new();
        for id in ids {
            if t.owner.get(&id).is_some_and(|o| *o == w) && !t.minis.contains(&id) && !list.contains(&id) && list.len() < 4 {
                list.push(id);
            }
        }
        if list.len() < 2 {
            None
        } else {
            let n = list.len();
            let ratios = ratios
                .filter(|r| r.len() == n && r.iter().all(|x| x.is_finite() && *x > 0.05))
                .map(|r| {
                    let sum: f64 = r.iter().sum();
                    r.into_iter().map(|x| x / sum).collect()
                })
                .unwrap_or_else(|| vec![1.0 / n as f64; n]);
            let win = t.win(&w);
            let focus = win.active.filter(|a| list.contains(a)).unwrap_or(list[0]);
            win.split = list;
            win.ratios = ratios;
            Some(focus)
        }
    };
    match focus {
        Some(id) => {
            emit_split(&app, &w);
            activate_tab(&app, id);
            layout(&app, &w);
        }
        None => split_clear(&app, &w),
    }
}

#[tauri::command]
async fn split_ratios(app: AppHandle, webview: tauri::Webview, ratios: Vec<f64>) {
    let w = win_of(&webview);
    {
        let mut t = state(&app);
        let win = t.win(&w);
        if ratios.len() != win.split.len() || ratios.iter().any(|x| !x.is_finite() || *x <= 0.05) {
            return;
        }
        let sum: f64 = ratios.iter().sum();
        win.ratios = ratios.into_iter().map(|x| x / sum).collect();
    }
    layout(&app, &w);
}

#[tauri::command]
async fn split_exit(app: AppHandle, webview: tauri::Webview) {
    split_clear(&app, &win_of(&webview));
}

pub fn on_tab_focus(app: &AppHandle, id: u32) {
    let Some(w) = owner(app, id) else { return };
    let hit = {
        let mut t = state(app);
        if t.split_shown(&w).contains(&id) && t.active_in(&w) != Some(id) {
            t.win(&w).active = Some(id);
            true
        } else {
            false
        }
    };
    if hit {
        let _ = app.emit_to(ui_label(&w).as_str(), "tab-activated", id);
    }
}

fn apply_full(app: &AppHandle, w: &str) {
    let full = state(app).wins.get(w).is_some_and(|x| x.full());
    let Some(win) = app.get_window(w) else { return };
    if win.is_fullscreen().unwrap_or(false) != full {
        let _ = win.set_fullscreen(full);
    }
    if let Some(ov) = app.get_webview(&ov_label(w)) {
        let _ = ov.hide();
        let _ = app.emit_to(ui_label(w).as_str(), "overlay-hidden", ());
    }
    if let Some(ui) = app.get_webview(&ui_label(w)) {
        let _ = if full { ui.hide() } else { ui.show() };
    }
    layout(app, w);
    if full {
        let active = state(app).active_in(w);
        if let Some(v) = active.and_then(|id| app.get_webview(&label(id))) {
            let _ = v.set_focus();
        }
    }
}

fn toggle_f11(app: &AppHandle, w: &str) {
    if w == MAIN && app.get_webview(WELCOME).is_some() {
        return;
    }
    {
        let mut t = state(app);
        let win = t.win(w);
        if win.full() {
            win.f11 = false;
            let page = win.page_full.take();
            drop(t);
            if let Some(v) = page.and_then(|id| app.get_webview(&label(id))) {
                let _ = v.eval("document.exitFullscreen&&document.exitFullscreen().catch(()=>{})");
            }
        } else {
            win.f11 = true;
        }
    }
    apply_full(app, w);
}

pub(crate) fn on_page_fullscreen(app: &AppHandle, id: u32, on: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(w) = owner(&app, id) else { return };
        {
            let mut t = state(&app);
            if t.minis.contains(&id) || (on && t.active_in(&w) != Some(id)) {
                return;
            }
            let win = t.win(&w);
            if on {
                win.page_full = Some(id);
            } else if win.page_full == Some(id) {
                win.page_full = None;
            } else {
                return;
            }
        }
        apply_full(&app, &w);
    });
}

#[tauri::command]
async fn toggle_fullscreen(app: AppHandle, webview: tauri::Webview) {
    toggle_f11(&app, &win_of(&webview));
}

pub(crate) fn on_page_closed(app: &AppHandle, id: u32) {
    let _ = app.emit_to(tab_ui(app, id).as_str(), "tab-close", id);
}

fn site_of(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    match u.scheme() {
        "http" | "https" => u.host_str().map(|h| h.trim_start_matches("www.").to_string()),
        "file" => Some("file".into()),
        _ => None,
    }
}

fn zoom_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    Some(data_dir(app).join("zoom.json"))
}

fn emit_zoom(app: &AppHandle, id: u32, zoom: f64, user: bool) {
    let base = state(app).zoom;
    let _ = app.emit_to(
        tab_ui(app, id).as_str(),
        "tab-zoom",
        serde_json::json!({ "id": id, "zoom": (zoom * 100.0).round(), "base": (base * 100.0).round(), "user": user }),
    );
}

pub(crate) fn page_zoom(app: &AppHandle, id: u32, url: &str) -> f64 {
    let z = {
        let mut t = state(app);
        let z = site_of(url).and_then(|s| t.sites.get(&s).copied()).unwrap_or(t.zoom);
        t.zooms.insert(id, z);
        z
    };
    emit_zoom(app, id, z, false);
    z
}

pub(crate) fn on_zoom(app: &AppHandle, id: u32, url: &str, z: f64) {
    let site = site_of(url);
    let same: Vec<u32> = {
        let mut t = state(app);
        if t.zooms.get(&id).is_some_and(|old| (old - z).abs() < 0.005) {
            return;
        }
        t.zooms.insert(id, z);
        let Some(s) = &site else {
            drop(t);
            emit_zoom(app, id, z, true);
            return;
        };
        if (z - t.zoom).abs() < 0.005 {
            t.sites.remove(s);
        } else {
            t.sites.insert(s.clone(), z);
        }
        if let Some((p, data)) = zoom_path(app).zip(serde_json::to_vec(&t.sites).ok()) {
            let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
            let _ = std::fs::write(p, data);
        }
        let ids: Vec<u32> = t
            .meta
            .iter()
            .filter(|(k, m)| **k != id && m.url.as_deref().and_then(site_of) == site)
            .map(|(k, _)| *k)
            .collect();
        for i in &ids {
            t.zooms.insert(*i, z);
        }
        ids
    };
    emit_zoom(app, id, z, true);
    #[cfg(windows)]
    for i in same {
        if let Some(v) = app.get_webview(&label(i)) {
            native::set_zoom(&v, z);
            emit_zoom(app, i, z, false);
        }
    }
}

fn zoom_step(app: &AppHandle, id: u32, step: &str) {
    let Some(view) = app.get_webview(&label(id)) else { return };
    let Ok(url) = view.url() else { return };
    let (now, base) = {
        let t = state(app);
        (t.zooms.get(&id).copied().unwrap_or(t.zoom), t.zoom)
    };
    let z = match step {
        "in" => ZOOMS.iter().copied().find(|z| *z > now + 0.005).unwrap_or(now),
        "out" => ZOOMS.iter().rev().copied().find(|z| *z < now - 0.005).unwrap_or(now),
        _ => base,
    };
    if (z - now).abs() < 0.005 {
        emit_zoom(app, id, z, true);
        return;
    }
    #[cfg(windows)]
    native::set_zoom(&view, z);
    on_zoom(app, id, url.as_str(), z);
}

#[tauri::command]
async fn tab_zoom(app: AppHandle, id: u32, step: String) {
    zoom_step(&app, id, &step);
}

#[tauri::command]
async fn set_zoom_base(app: AppHandle, pct: f64) {
    let z = (pct / 100.0).clamp(0.25, 5.0);
    let ids: Vec<(u32, String)> = {
        let mut t = state(&app);
        if (t.zoom - z).abs() < 0.005 {
            return;
        }
        t.zoom = z;
        t.meta.iter().filter_map(|(k, m)| Some((*k, m.url.clone()?))).collect()
    };
    #[cfg(windows)]
    for (id, url) in ids {
        if let Some(v) = app.get_webview(&label(id)) {
            let z = page_zoom(&app, id, &url);
            native::set_zoom(&v, z);
        }
    }
}

#[tauri::command]
async fn tab_mute(app: AppHandle, id: u32, on: bool) {
    #[cfg(windows)]
    if let Some(v) = app.get_webview(&label(id)) {
        native::set_muted(&v, on);
    }
}

#[tauri::command]
async fn set_color_scheme(app: AppHandle, scheme: String) {
    #[cfg(windows)]
    if let Ok(ui) = ui_view(&app) {
        native::set_color_scheme(&ui, &scheme);
    }
}

fn open_external(app: &AppHandle, urls: Vec<String>) {
    let (w, mail) = {
        let t = state(app);
        let ok = |k: &String| t.wins.contains_key(k) && t.spare.as_ref() != Some(k);
        let w = if ok(&t.focused) { Some(t.focused.clone()) } else { t.wins.keys().find(|k| ok(k)).cloned() };
        (w, t.mail.clone())
    };
    let Some(w) = w else { return };
    for u in urls.iter().take(20).filter_map(|u| defaults::target(u, &mail)) {
        if let Ok(id) = create_tab(app, &w, Some(u)) {
            let _ = app.emit_to(ui_label(&w).as_str(), "tab-opened", id);
            activate_tab(app, id);
        }
    }
    if let Some(win) = app.get_window(&w) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

static STARTUP: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[tauri::command]
async fn startup_urls(app: AppHandle, mail: String) -> Vec<String> {
    state(&app).mail = mail.clone();
    let raw = std::mem::take(&mut *STARTUP.lock().unwrap());
    raw.iter().filter_map(|u| defaults::target(u, &mail)).map(|u| u.to_string()).collect()
}

#[tauri::command]
async fn set_mail(app: AppHandle, mail: String) {
    state(&app).mail = mail;
}

#[tauri::command]
async fn default_status() -> defaults::Status {
    defaults::status()
}

#[tauri::command]
async fn default_set() -> Result<(), String> {
    defaults::register().map_err(|e| format!("Не удалось зарегистрировать браузер: {e}"))?;
    defaults::open_settings();
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExtMsg {
    vela_ext: String,
    id: String,
}

pub(crate) fn on_ext_msg(app: &AppHandle, tab: u32, source: String, json: String) {
    let Some(store) = store_of(&source) else { return };
    let Ok(m) = serde_json::from_str::<ExtMsg>(&json) else { return };
    if !ext::valid_id(store, &m.id) || !matches!(m.vela_ext.as_str(), "query" | "install") {
        return;
    }
    let _ = app.emit_to(
        tab_ui(app, tab).as_str(),
        "ext-page",
        serde_json::json!({ "tab": tab, "action": m.vela_ext, "store": store, "id": m.id }),
    );
}

fn store_of(url: &str) -> Option<&'static str> {
    let u = Url::parse(url).ok().filter(|u| u.scheme() == "https")?;
    match u.host_str()? {
        "chromewebstore.google.com" => Some("chrome"),
        "addons.mozilla.org" => Some("firefox"),
        _ => None,
    }
}

#[tauri::command]
async fn ext_page_state(app: AppHandle, tab: u32, id: String, state: String) {
    let Some(view) = app.get_webview(&label(tab)) else { return };
    if view.url().ok().and_then(|u| store_of(u.as_str())).is_none() {
        return;
    }
    let detail = serde_json::json!({ "id": id, "state": state });
    let _ = view.eval(format!("window.dispatchEvent(new CustomEvent('vela-ext',{{detail:{detail}}}))"));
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
            if t.owner.contains_key(&id) {
                t.thumbs.insert(id, data);
            }
        });
    }
}

fn create_tab(app: &AppHandle, w: &str, url: Option<Url>) -> tauri::Result<u32> {
    let id = {
        let mut t = state(app);
        t.next += 1;
        let id = t.next;
        t.owner.insert(id, w.to_string());
        id
    };
    if let Err(e) = build_tab(app, id, url) {
        state(app).owner.remove(&id);
        return Err(e);
    }
    state(app).win(w).order.push(id);
    Ok(id)
}

fn build_tab(app: &AppHandle, id: u32, url: Option<Url>) -> tauri::Result<()> {
    let w = owner(app, id).unwrap_or_else(|| MAIN.into());
    let win = app.get_window(&w).ok_or(tauri::Error::WindowNotFound)?;
    let target = match url {
        Some(u) => WebviewUrl::External(u),
        None => WebviewUrl::App(HOME.into()),
    };

    let tr = { let t = state(app); translator_script(&t.tr_lang, t.tr_sel, &t.tr_ui) };
    let (a1, a2, a3, a4) = (app.clone(), app.clone(), app.clone(), app.clone());
    let builder = WebviewBuilder::new(label(id), target)
        .initialization_script(tr)
        .initialization_script(PASSWORDS_JS)
        .initialization_script(MINI_JS)
        .initialization_script(STORE_JS)
        .zoom_hotkeys_enabled(true)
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
                    if state(&app).is_active(id) {
                        snapshot(&app, id);
                    }
                });
            }
        })
        .on_navigation(move |u| {
            emit(&a3, TabInfo { id, url: Some(u.to_string()), loading: Some(true), ..Default::default() });
            true
        })
        .on_new_window(move |u, features| {
            let app = a4.clone();
            if features.size().is_some() {
                if let Some(window) = open_popup(&app, features) {
                    return NewWindowResponse::Create { window };
                }
            }
            tauri::async_runtime::spawn(async move {
                let w = owner(&app, id).unwrap_or_else(|| MAIN.into());
                if let Ok(nid) = create_tab(&app, &w, Some(u)) {
                    let _ = app.emit_to(ui_label(&w).as_str(), "tab-opened", nid);
                    activate_tab(&app, nid);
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

fn open_popup(app: &AppHandle, features: tauri::webview::NewWindowFeatures) -> Option<tauri::WebviewWindow> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let bg = state(app).bg;
    let name = format!("popup-{n}");
    let win = tauri::WebviewWindowBuilder::new(app, &name, WebviewUrl::External("about:blank".parse().ok()?))
        .window_features(features)
        .title("Vela")
        .background_color(bg)
        .browser_extensions_enabled(true)
        .on_document_title_changed(|w, title| {
            let _ = w.set_title(&title);
        })
        .build()
        .ok()?;
    #[cfg(windows)]
    {
        let a = app.clone();
        native::on_close_requested(win.as_ref(), move || {
            let (a, name) = (a.clone(), name.clone());
            tauri::async_runtime::spawn(async move {
                if let Some(w) = a.get_window(&name) {
                    let _ = w.destroy();
                }
            });
        });
        let (a, label) = (app.clone(), win.label().to_string());
        native::on_launch(win.as_ref(), app.clone(), 0x8000_0000 | n, move |info| {
            let (a, label) = (a.clone(), label.clone());
            tauri::async_runtime::spawn(async move { show_launch(&a, &label, info) });
        });
    }
    Some(win)
}

fn show_launch(app: &AppHandle, popup: &str, info: DialogInfo) {
    let Some(win) = app.get_window(popup) else { return };
    let mut url = app_url(app, "launch.html").unwrap_or_else(|| "about:blank".parse().unwrap());
    url.query_pairs_mut()
        .append_pair("id", &info.id.to_string())
        .append_pair("name", &info.message)
        .append_pair("site", &info.uri);
    let label = format!("launch-{popup}");
    let scale = win.scale_factor().unwrap_or(1.0);
    let size = win.inner_size().unwrap_or_default().to_logical::<f64>(scale);
    let w = 400f64.min(size.width - 16.0);
    let pos = LogicalPosition::new(((size.width - w) / 2.0).max(8.0), 10.0);
    if let Some(old) = app.get_webview(&label) {
        let _ = old.set_position(pos);
        let _ = old.navigate(url);
        let _ = old.show();
        let _ = old.set_focus();
        return;
    }
    let builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(tauri::window::Color(28, 28, 28, 255));
    if let Ok(view) = win.add_child(builder, pos, LogicalSize::new(w, 188.0)) {
        #[cfg(windows)]
        native::raise(&view, (w * scale).round() as i32, (188.0 * scale).round() as i32, (12.0 * scale) as i32);
        let _ = view.set_focus();
    }
}

#[tauri::command]
async fn launch_reply(app: AppHandle, webview: tauri::Webview, id: u32, ok: bool, mode: String) {
    if !webview.label().starts_with("launch-") {
        return;
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || native::dialog_reply(&a, id, ok, Some(mode)));
    let _ = webview.hide();
    if let Some(p) = app.get_webview_window(webview.window().label()) {
        let _ = p.set_focus();
    }
}

fn activate_tab(app: &AppHandle, id: u32) {
    if state(app).minis.contains(&id) {
        mini_back(app, id, true);
        return;
    }
    let Some(w) = owner(app, id) else { return };
    let before = state(app).split_shown(&w);
    let prev = {
        let mut t = state(app);
        let win = t.win(&w);
        if !win.order.contains(&id) {
            return;
        }
        let prev = win.active.replace(id);
        t.hidden_at.remove(&id);
        if let Some(p) = prev.filter(|p| *p != id) {
            t.hidden_at.insert(p, std::time::Instant::now());
        }
        prev
    };
    let left = {
        let mut t = state(app);
        let win = t.win(&w);
        let left = win.page_full.filter(|p| *p != id);
        if left.is_some() {
            win.page_full = None;
        }
        left
    };
    if let Some(p) = left {
        if let Some(v) = app.get_webview(&label(p)) {
            let _ = v.eval("document.exitFullscreen&&document.exitFullscreen().catch(()=>{})");
        }
        apply_full(app, &w);
    }
    let woke = state(app).asleep.remove(&id);
    if let Some(u) = woke {
        let target = Url::parse(&u).ok().filter(|x| x.scheme() == "https" || x.scheme() == "http");
        if build_tab(app, id, target).is_ok() {
            let _ = app.emit_to(ui_label(&w).as_str(), "tab-sleep", serde_json::json!({ "id": id, "on": false }));
        }
    }
    if let Some(prev) = prev.filter(|p| *p != id) {
        snapshot(app, prev);
    }
    let Some(window) = app.get_window(&w) else { return };
    let after = {
        let mut t = state(app);
        let after = t.split_shown(&w);
        for x in &after {
            t.hidden_at.remove(x);
        }
        after
    };
    if after.is_empty() {
        if let Some(view) = app.get_webview(&label(id)) {
            let (pos, size) = content_rect(app, &window);
            let _ = view.set_position(pos);
            let _ = view.set_size(size);
            let _ = view.show();
        }
    } else {
        layout(app, &w);
        #[cfg(windows)]
        for x in &after {
            if let Some(view) = app.get_webview(&label(*x)) {
                native::set_memory_low(&view, false);
            }
        }
    }
    if let Some(view) = app.get_webview(&label(id)) {
        #[cfg(windows)]
        native::set_memory_low(&view, false);
        let _ = view.set_focus();
    }
    let mut gone: Vec<u32> = before.into_iter().chain(prev).filter(|x| *x != id && !after.contains(x)).collect();
    gone.dedup();
    for x in gone {
        if let Some(view) = app.get_webview(&label(x)) {
            let _ = view.hide();
            #[cfg(windows)]
            native::set_memory_low(&view, true);
        }
    }
    layout(app, &w);
    let _ = app.emit_to(ui_label(&w).as_str(), "tab-activated", id);
    if w == MAIN && app.get_webview(WELCOME).is_some() {
        set_chrome_visible(app, false);
    }
}

#[tauri::command]
async fn new_tab(app: AppHandle, webview: tauri::Webview, url: Option<String>) -> Result<u32, String> {
    let target = url.as_deref().map(|u| resolve(&app, u));
    let id = create_tab(&app, &win_of(&webview), target).map_err(|e| e.to_string())?;
    activate_tab(&app, id);
    if url.is_none() {
        if let Some(ui) = app.get_webview(webview.label()) {
            let _ = ui.set_focus();
        }
    }
    Ok(id)
}

#[tauri::command]
async fn activate(app: AppHandle, id: u32) {
    activate_tab(&app, id);
}

#[tauri::command]
async fn close_tab(app: AppHandle, id: u32) {
    let mate = split_drop(&app, id);
    if state(&app).minis.remove(&id) {
        if let Some(v) = app.get_webview(&label(id)) {
            let _ = v.close();
        }
        if let Some(m) = app.get_window(&mini_label(id)) {
            let _ = m.destroy();
        }
    }
    let Some(w) = owner(&app, id) else { return };
    let (next, last, full) = {
        let mut t = state(&app);
        let win = t.win(&w);
        let Some(pos) = win.order.iter().position(|x| *x == id) else { return };
        win.order.remove(pos);
        let next = if win.active.is_none_or(|a| a == id) {
            win.active = None;
            win.order.get(pos).or(win.order.last()).copied()
        } else {
            None
        };
        let last = win.order.is_empty();
        t.devtools.remove(&id);
        t.thumbs.remove(&id);
        t.asleep.remove(&id);
        t.hidden_at.remove(&id);
        t.meta.remove(&id);
        t.zooms.remove(&id);
        let full = t.wins.get_mut(&w).is_some_and(|x| x.page_full.take_if(|p| *p == id).is_some());
        (next, last, full)
    };
    if full {
        apply_full(&app, &w);
    }
    if last && w != MAIN {
        state(&app).owner.remove(&id);
        if let Some(win) = app.get_window(&w) {
            let _ = win.destroy();
        }
        return;
    }
    let next = if last { create_tab(&app, &w, None).ok() } else { next.map(|n| mate.filter(|m| *m != id).unwrap_or(n)) };
    if let Some(n) = next {
        activate_tab(&app, n);
    }
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.close();
    }
    state(&app).owner.remove(&id);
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
async fn set_top(app: AppHandle, webview: tauri::Webview, px: f64) {
    let w = win_of(&webview);
    state(&app).win(&w).top = Some(px.clamp(40.0, 200.0));
    layout(&app, &w);
}

#[tauri::command]
async fn set_search(app: AppHandle, engine: String) {
    if let Some((_, url)) = SEARCH_ENGINES.iter().find(|(k, _)| *k == engine) {
        state(&app).search = url;
    }
}

#[tauri::command]
async fn ui_extra(app: AppHandle, webview: tauri::Webview, px: f64) {
    let w = win_of(&webview);
    state(&app).win(&w).ui_extra = px.clamp(0.0, 600.0);
    layout(&app, &w);
    #[cfg(windows)]
    if px > 0.0 {
        if let Some(ui) = app.get_webview(&ui_label(&w)) {
            native::remember_ui(&ui);
        }
    }
}

fn place_overlay(app: &AppHandle, wl: &str, height: f64) {
    let Some(ov) = app.get_webview(&ov_label(wl)) else { return };
    let Some(win) = app.get_window(wl) else { return };
    let scale = win.scale_factor().unwrap_or(1.0);
    let max = win.inner_size().unwrap_or_default().to_logical::<f64>(scale);
    let (x, y, w) = state(app).win(wl).overlay;
    let x = x.clamp(4.0, (max.width - w - 4.0).max(4.0));
    let h = height.min(max.height - y - 8.0).max(24.0);
    let _ = ov.set_position(LogicalPosition::new(x, y));
    let _ = ov.set_size(LogicalSize::new(w, h));
    #[cfg(windows)]
    native::raise(&ov, (w * scale).round() as i32, (h * scale).round() as i32, (12.0 * scale) as i32);
}

#[tauri::command]
async fn overlay_show(app: AppHandle, webview: tauri::Webview, x: f64, y: f64, w: f64, h: f64, focus: bool) {
    let wl = win_of(&webview);
    state(&app).win(&wl).overlay = (x, y, w);
    place_overlay(&app, &wl, h);
    if let Some(ov) = app.get_webview(&ov_label(&wl)) {
        let _ = ov.show();
        if focus {
            let _ = ov.set_focus();
        }
    }
}

#[tauri::command]
async fn overlay_fit(app: AppHandle, webview: tauri::Webview, h: f64) {
    place_overlay(&app, &win_of(&webview), h);
}

#[tauri::command]
async fn overlay_hide(app: AppHandle, webview: tauri::Webview, back: Option<bool>) {
    let wl = win_of(&webview);
    if back == Some(true) {
        let active = state(&app).active_in(&wl);
        if let Some(v) = active.and_then(|id| app.get_webview(&label(id))) {
            let _ = v.set_focus();
        }
    }
    if let Some(ov) = app.get_webview(&ov_label(&wl)) {
        let _ = ov.hide();
    }
    let _ = app.emit_to(ui_label(&wl).as_str(), "overlay-hidden", ());
}

#[tauri::command]
async fn tab_preview(app: AppHandle, id: u32) -> Option<String> {
    state(&app).thumbs.get(&id).cloned()
}

pub(crate) fn on_dialog(app: &AppHandle, info: DialogInfo) {
    if !state(app).is_active(info.tab) {
        activate_tab(app, info.tab);
    }
    let ui = tab_ui(app, info.tab);
    let _ = app.emit_to(ui.as_str(), "dialog", info);
}

#[tauri::command]
async fn dialog_reply(app: AppHandle, id: u32, ok: bool, text: Option<String>) {
    #[cfg(windows)]
    let _ = app.run_on_main_thread({
        let app = app.clone();
        move || native::dialog_reply(&app, id, ok, text)
    });
}

pub(crate) fn on_download(app: &AppHandle, info: DownloadInfo) {
    let focused = {
        let mut t = state(app);
        if !info.path.is_empty() {
            t.files.insert(info.path.clone());
        }
        if t.wins.contains_key(&t.focused) { t.focused.clone() } else { t.wins.keys().next().cloned().unwrap_or_else(|| MAIN.into()) }
    };
    let _ = app.emit_to(ui_label(&focused).as_str(), "download", info);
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
    launch::forget(&app);
    #[cfg(windows)]
    if let Ok(ui) = ui_view(&app) {
        native::clear_browsing_data(&ui);
    }
}

const PASSWORDS_JS: &str = include_str!("../../ui/passwords.js");
const MINI_JS: &str = include_str!("../../ui/mini.js");
const STORE_JS: &str = include_str!("../../ui/storepage.js");

fn mini_label(id: u32) -> String {
    format!("mini-{id}")
}

fn mini_open(app: &AppHandle, id: u32) {
    let Some(w) = owner(app, id) else { return };
    if state(app).minis.contains(&id) || app.get_webview(&label(id)).is_none() {
        return;
    }
    split_drop(app, id);
    let Some(src) = app.get_window(&w) else { return };
    let (mw, mh) = (480.0, 270.0);
    let (x, y) = src
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let s = m.scale_factor();
            let wa = m.work_area();
            (
                (wa.position.x as f64 + wa.size.width as f64) / s - mw - 24.0,
                (wa.position.y as f64 + wa.size.height as f64) / s - mh - 24.0,
            )
        })
        .unwrap_or((120.0, 120.0));
    let Ok(win) = tauri::window::WindowBuilder::new(app, mini_label(id))
        .title("Vela — мини-плеер")
        .inner_size(mw, mh)
        .min_inner_size(240.0, 135.0)
        .position(x, y)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .build()
    else {
        return;
    };
    let next = {
        let mut t = state(app);
        t.minis.insert(id);
        t.wins.get(&w).filter(|x| x.active == Some(id)).map(|x| {
            x.order.iter().rev().find(|o| **o != id && !t.minis.contains(o)).copied()
        })
    };
    match next {
        Some(Some(n)) => activate_tab(app, n),
        Some(None) => {
            if let Ok(n) = create_tab(app, &w, None) {
                let _ = app.emit_to(ui_label(&w).as_str(), "tab-opened", n);
                activate_tab(app, n);
            }
        }
        None => {}
    }
    {
        let mut t = state(app);
        if let Some(x) = t.wins.get_mut(&w).filter(|x| x.active == Some(id)) {
            x.active = None;
        }
        t.hidden_at.remove(&id);
    }
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.reparent(&win);
        let _ = view.set_position(PhysicalPosition::new(0, 0));
        if let Ok(sz) = win.inner_size() {
            let _ = view.set_size(sz);
        }
        let _ = view.show();
        #[cfg(windows)]
        {
            native::set_memory_low(&view, false);
            native::eval(&view, "window.__velaMini && window.__velaMini(true, true)".into(), |_| {});
        }
    }
    let _ = app.emit_to(ui_label(&w).as_str(), "tab-mini", serde_json::json!({ "id": id, "on": true }));
    let handle = app.clone();
    win.on_window_event(move |e| match e {
        WindowEvent::Resized(sz) => {
            if let Some(v) = handle.get_webview(&label(id)) {
                let _ = v.set_size(*sz);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let h = handle.clone();
            tauri::async_runtime::spawn(async move { mini_back(&h, id, false) });
        }
        _ => {}
    });
}

fn mini_back(app: &AppHandle, id: u32, activate: bool) {
    if !state(app).minis.remove(&id) {
        return;
    }
    let w = owner(app, id);
    let target = w.as_ref().and_then(|w| app.get_window(w));
    if let Some(view) = app.get_webview(&label(id)) {
        #[cfg(windows)]
        native::eval(&view, "window.__velaMini && window.__velaMini(false)".into(), |_| {});
        match &target {
            Some(t) => {
                let _ = view.hide();
                let _ = view.reparent(t);
                #[cfg(windows)]
                if !activate {
                    native::set_memory_low(&view, true);
                }
            }
            None => {
                let _ = view.close();
            }
        }
    }
    if let Some(m) = app.get_window(&mini_label(id)) {
        let _ = m.destroy();
    }
    let Some(w) = w.filter(|_| target.is_some()) else { return };
    let _ = app.emit_to(ui_label(&w).as_str(), "tab-mini", serde_json::json!({ "id": id, "on": false }));
    if activate {
        activate_tab(app, id);
        if let Some(t) = target {
            let _ = t.set_focus();
        }
    } else {
        state(app).hidden_at.insert(id, std::time::Instant::now());
    }
}

fn on_mini_msg(app: &AppHandle, tab: u32, json: String) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return };
    let Some(kind) = v.get("velaMini").and_then(|k| k.as_str()).map(String::from) else { return };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mini = app.get_window(&mini_label(tab));
        match kind.as_str() {
            "open" => mini_open(&app, tab),
            "back" => mini_back(&app, tab, true),
            "close" => {
                #[cfg(windows)]
                if let Some(view) = app.get_webview(&label(tab)) {
                    native::eval(&view, "window.__velaMiniPause && window.__velaMiniPause()".into(), |_| {});
                }
                mini_back(&app, tab, false);
            }
            "pin" => {
                if let Some(m) = mini {
                    let on = !m.is_always_on_top().unwrap_or(true);
                    let _ = m.set_always_on_top(on);
                    #[cfg(windows)]
                    if let Some(view) = app.get_webview(&label(tab)) {
                        native::eval(&view, format!("window.__velaMiniPin && window.__velaMiniPin({on})"), |_| {});
                    }
                }
            }
            "drag" => {
                if let Some(m) = mini {
                    let _ = m.start_dragging();
                }
            }
            "resize" => {
                if let Some(m) = mini {
                    #[cfg(windows)]
                    if let Ok(h) = m.hwnd() {
                        let h = h.0 as isize;
                        let _ = app.run_on_main_thread(move || native::start_resize(h));
                    }
                }
            }
            _ => {}
        }
    });
}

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
                let _ = app.emit_to(tab_ui(app, tab).as_str(), "pw-offer", serde_json::json!({ "token": token, "host": host, "username": req.u, "update": update, "tab": tab }));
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
    translate_from(texts, "auto", to)
}

fn translate_from(texts: &[String], from: &str, to: &str) -> Option<(Vec<String>, String)> {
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
            .query("sl", from)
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

#[tauri::command]
async fn translate_text(text: String, to: String, from: Option<String>) -> Option<(String, String)> {
    let from = from.filter(|f| valid_lang(f)).unwrap_or_else(|| "auto".into());
    if !valid_lang(&to) || text.trim().is_empty() || text.len() > 5000 {
        return None;
    }
    let esc = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (mut out, from) = tauri::async_runtime::spawn_blocking(move || translate_from(&[esc], &from, &to)).await.ok().flatten()?;
    Some((out.pop()?, from))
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
        t.owner.keys().copied().collect::<Vec<_>>()
    };
    let script = format!("window.__velaCfg && window.__velaCfg({})", serde_json::json!({ "lang": lang, "sel": sel, "ui": ui }));
    for id in ids {
        if let Some(wv) = app.get_webview(&label(id)) {
            native::eval(&wv, script.clone(), |_| {});
        }
    }
}

#[tauri::command]
async fn translate_page(app: AppHandle, id: u32, on: bool, lang: Option<String>) {
    let lang = lang.filter(|l| valid_lang(l)).unwrap_or_else(|| state(&app).tr_lang.clone());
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
    let (ids, wins) = {
        let mut t = state(&app);
        t.bg = c;
        (t.owner.keys().copied().collect::<Vec<_>>(), t.wins.keys().cloned().collect::<Vec<_>>())
    };
    for id in ids {
        if let Some(wv) = app.get_webview(&label(id)) {
            let _ = wv.set_background_color(Some(c));
        }
    }
    for w in wins {
        if let Some(win) = app.get_window(&w) { let _ = win.set_background_color(Some(c)); }
        if let Some(ui) = app.get_webview(&ui_label(&w)) { let _ = ui.set_background_color(Some(p)); }
        if let Some(ov) = app.get_webview(&ov_label(&w)) { let _ = ov.set_background_color(Some(p)); }
        if let Some(sv) = app.get_webview(&side_label(&w)) { let _ = sv.set_background_color(Some(c)); }
    }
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
    if let Some(v) = app.get_webview(UI) {
        return Ok(v);
    }
    let wins: Vec<String> = state(app).wins.keys().cloned().collect();
    wins.iter().find_map(|w| app.get_webview(&ui_label(w))).ok_or_else(|| "Окно недоступно".to_string())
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

    if let Some(old) = ext::load(&app).iter().find(|m| m.store == store && m.sid == id) {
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
            let mut list = ext::load(&app);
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
async fn ext_popup(app: AppHandle, webview: tauri::Webview, id: String, page: String, x: f64, y: f64) -> Result<(), String> {
    if !id.bytes().all(|c| c.is_ascii_lowercase()) || page.contains("..") {
        return Err("bad id".into());
    }
    let url: Url = format!("chrome-extension://{id}/{page}").parse().map_err(|_| "bad url")?;
    *POPUP_AT.lock().unwrap() = (x, y);
    let wl = win_of(&webview);
    let pl = pop_label(&wl);
    let win = app.get_window(&wl).ok_or("Окно недоступно")?;
    if let Some(pop) = app.get_webview(&pl) {
        let _ = pop.hide();
        let _ = pop.set_size(LogicalSize::new(200.0, 60.0));
        let _ = pop.navigate(url);
        return Ok(());
    }
    let a2 = app.clone();
    let builder = WebviewBuilder::new(&pl, WebviewUrl::External(url))
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(tauri::window::Color(28, 28, 28, 255))
        .focused(false)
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
        if let Some(p) = a3.get_webview(&pl) {
            let _ = p.hide();
        }
        let _ = a3.emit_to(ui_label(&wl).as_str(), "ext-popup", false);
    });
    Ok(())
}

fn fit_popup(app: &AppHandle, wv: &tauri::Webview, first: bool) {
    const MEASURE: &str = "(()=>{const d=document.documentElement,b=document.body||d;\
        return [Math.max(d.scrollWidth,b.scrollWidth),Math.max(d.scrollHeight,b.scrollHeight)]})()";
    let app = app.clone();
    let pl = wv.label().to_string();
    native::eval(wv, MEASURE.to_string(), move |json| {
        let Some(pop) = app.get_webview(&pl) else { return };
        let v: Vec<f64> = serde_json::from_str(&json).unwrap_or_default();
        let (w, h) = (v.first().copied().unwrap_or(320.0), v.get(1).copied().unwrap_or(400.0));
        let win = pop.window();
        let scale = win.scale_factor().unwrap_or(1.0);
        let max = win.inner_size().unwrap_or_default().to_logical::<f64>(scale);
        let (x, y) = *POPUP_AT.lock().unwrap();
        let w = w.clamp(160.0, 800.0);
        let h = h.clamp(40.0, 600f64.min(max.height - y - 8.0));
        let _ = pop.set_position(LogicalPosition::new((x - w).clamp(4.0, max.width - w - 4.0), y));
        let _ = pop.set_size(LogicalSize::new(w, h));
        native::raise(&pop, (w * scale).round() as i32, (h * scale).round() as i32, (12.0 * scale) as i32);
        if first {
            let _ = app.emit_to(ui_label(win.label()).as_str(), "ext-popup", true);
            let _ = pop.show();
            let _ = pop.set_focus();
            let a2 = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(350));
                let a3 = a2.clone();
                let _ = a2.run_on_main_thread(move || {
                    if let Some(p) = a3.get_webview(&pl) {
                        fit_popup(&a3, &p, false);
                    }
                });
            });
        }
    });
}

#[tauri::command]
async fn ext_popup_hide(app: AppHandle, webview: tauri::Webview) {
    let wl = win_of(&webview);
    if let Some(p) = app.get_webview(&pop_label(&wl)) {
        let _ = p.hide();
        let _ = app.emit_to(ui_label(&wl).as_str(), "ext-popup", false);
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
            return;
        }
        let Some(view) = app.get_webview(&label(id)) else { return };
        let home = app_url(&app, HOME);
        if view.url().is_ok_and(|u| home.is_some_and(|h| h.host_str() == u.host_str() && h.path() == u.path())) {
            return;
        }
        let Some(pid) = native::open_devtools(&view) else { return };
        let known: Vec<isize> = state(&app).devtools.values().copied().collect();
        for _ in 0..40 {
            sleep(75).await;
            if let Some(h) = native::find_devtools(pid, &known) {
                state(&app).devtools.insert(id, h);
                return;
            }
        }
    }
}

async fn sleep(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(Duration::from_millis(ms))).await;
}

pub(crate) fn on_shortcut(app: &AppHandle, id: u32, action: &'static str) {
    match action {
        "devtools" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { toggle_devtools(app, id).await });
        }
        "fullscreen" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(w) = owner(&app, id) {
                    toggle_f11(&app, &w);
                }
            });
        }
        "zoom-in" | "zoom-out" | "zoom-reset" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { zoom_step(&app, id, &action[5..]) });
        }
        "focus-address" => {
            if let Some(w) = owner(app, id).filter(|w| state(app).wins.get(w).is_some_and(|x| x.full())) {
                toggle_f11(app, &w);
            }
            let ui = tab_ui(app, id);
            if let Some(v) = app.get_webview(&ui) {
                let _ = v.set_focus();
            }
            let _ = app.emit_to(ui.as_str(), "shortcut", action);
        }
        _ => {
            let _ = app.emit_to(tab_ui(app, id).as_str(), "shortcut", action);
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
    let dir = data_dir(&app).join("vpn");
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
async fn vpn_traffic() -> (u64, u64) {
    vpn::traffic()
}

#[tauri::command]
async fn vpn_status() -> bool {
    if vpn::is_on() && !vpn::core_alive() {
        vpn::stop();
    }
    vpn::is_on()
}

static PENDING_UPDATE: Mutex<Option<tauri_plugin_updater::Update>> = Mutex::new(None);
static LAST_UPDATE: Mutex<Option<UpdateInfo>> = Mutex::new(None);

#[derive(Serialize, Clone)]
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
    *LAST_UPDATE.lock().unwrap() = info.clone();
    if let Some(i) = &info {
        let _ = app.emit("update-available", i);
    }
    Ok(info)
}

#[tauri::command]
fn update_status() -> Option<UpdateInfo> {
    LAST_UPDATE.lock().unwrap().clone()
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
    #[cfg(windows)]
    instance::release();
    update.install(bytes).map_err(|e| format!("Не удалось установить обновление: {e}"))?;
    app.restart();
}

static AUTO_UPDATE: AtomicBool = AtomicBool::new(false);
static STAGING: AtomicBool = AtomicBool::new(false);
static STAGED: Mutex<Option<(String, std::path::PathBuf)>> = Mutex::new(None);

#[tauri::command]
fn set_auto_update(on: bool) {
    AUTO_UPDATE.store(on, Ordering::Relaxed);
}

#[tauri::command]
async fn update_stage(app: AppHandle) -> Result<(), String> {
    let Some(update) = PENDING_UPDATE.lock().unwrap().clone() else { return Ok(()) };
    if STAGED.lock().unwrap().as_ref().is_some_and(|(v, _)| *v == update.version) || STAGING.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    let res = async {
        let bytes = update.download(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
        let dir = data_dir(&app).join("update");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("Vela_{}_setup.exe", update.version));
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        *STAGED.lock().unwrap() = Some((update.version.clone(), path));
        Ok(())
    }
    .await;
    STAGING.store(false, Ordering::Relaxed);
    res
}

fn install_staged() {
    use std::os::windows::process::CommandExt;
    if !AUTO_UPDATE.load(Ordering::Relaxed) {
        return;
    }
    let Some((_, path)) = STAGED.lock().unwrap().take() else { return };
    if cfg!(debug_assertions) {
        println!("update: {} /S /UPDATE", path.display());
        return;
    }
    let _ = std::process::Command::new(path).args(["/S", "/UPDATE"]).creation_flags(0x0000_0008).spawn();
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
            .owner
            .keys()
            .copied()
            .filter(|id| !t.is_active(*id) && !t.in_split(*id) && !t.asleep.contains_key(id) && !t.devtools.get(id).is_some_and(|h| native::is_window(*h)) && !t.minis.contains(id))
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
                if t.is_active(id) || !t.owner.contains_key(&id) {
                    return;
                }
                t.asleep.insert(id, url.to_string());
                t.hidden_at.remove(&id);
            }
            let v = view.clone();
            let _ = app.run_on_main_thread(move || { let _ = v.close(); });
            let _ = app.emit_to(tab_ui(&app, id).as_str(), "tab-sleep", serde_json::json!({ "id": id, "on": true }));
        });
    }
}

#[tauri::command]
async fn reorder_tabs(app: AppHandle, webview: tauri::Webview, ids: Vec<u32>) {
    let w = win_of(&webview);
    let mut t = state(&app);
    let win = t.win(&w);
    if ids.len() == win.order.len() && ids.iter().all(|i| win.order.contains(i)) {
        win.order = ids;
    }
}

fn set_chrome_visible(app: &AppHandle, on: bool) {
    let active = state(app).active_in(MAIN);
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
        layout(app, MAIN);
    }
}

#[tauri::command]
async fn welcome_show(app: AppHandle) -> Result<(), String> {
    if app.get_webview(WELCOME).is_some() {
        return Ok(());
    }
    let win = app.get_window(MAIN).ok_or("Окно недоступно")?;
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

fn build_window(app: &AppHandle, w: &str, at: Option<LogicalPosition<f64>>, size: LogicalSize<f64>) -> tauri::Result<Window> {
    let bg = state(app).bg;
    let mut b = tauri::window::WindowBuilder::new(app, w)
        .title("Vela")
        .visible(at.is_none() || w == MAIN)
        .inner_size(size.width, size.height)
        .min_inner_size(640.0, 400.0)
        .decorations(false)
        .shadow(true)
        .background_color(bg);
    b = match at {
        Some(p) => b.position(p.x, p.y),
        None => b.center(),
    };
    let win = b.build()?;
    state(app).win(w);
    let top = state(app).top;
    let ui = WebviewBuilder::new(ui_label(w), WebviewUrl::App("index.html".into()))
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(tauri::window::Color(11, 11, 11, 255))
        .devtools(cfg!(debug_assertions));
    win.add_child(ui, LogicalPosition::new(0.0, 0.0), LogicalSize::new(size.width, top))?;
    let overlay = WebviewBuilder::new(ov_label(w), WebviewUrl::App("overlay.html".into()))
        .additional_browser_args(browser_args())
        .browser_extensions_enabled(true)
        .background_color(tauri::window::Color(28, 28, 28, 255))
        .devtools(cfg!(debug_assertions));
    let ov = win.add_child(overlay, LogicalPosition::new(0.0, 0.0), LogicalSize::new(10.0, 10.0))?;
    ov.hide()?;
    let (handle, wl) = (app.clone(), w.to_string());
    win.on_window_event(move |e| match e {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            layout(&handle, &wl);
            let _ = handle.emit_to(ui_label(&wl).as_str(), "resized", ());
        }
        WindowEvent::Focused(true) => state(&handle).focused = wl.clone(),
        WindowEvent::Destroyed => forget_window(&handle, &wl),
        _ => {}
    });
    Ok(win)
}

fn forget_window(app: &AppHandle, w: &str) {
    let mut t = state(app);
    t.wins.remove(w);
    if t.spare.as_deref() == Some(w) {
        t.spare = None;
    }
    if let Some(s) = t.spare.clone() {
        if t.wins.keys().all(|k| *k == s) {
            t.spare = None;
            if let Some(win) = app.get_window(&s) {
                let _ = win.destroy();
            }
        }
    }
    let gone: Vec<u32> = t.owner.iter().filter(|(_, o)| *o == w).map(|(id, _)| *id).collect();
    for id in gone {
        t.owner.remove(&id);
        t.devtools.remove(&id);
        t.thumbs.remove(&id);
        t.asleep.remove(&id);
        t.hidden_at.remove(&id);
        t.meta.remove(&id);
    }
}

#[tauri::command]
async fn window_tabs(app: AppHandle, webview: tauri::Webview) -> serde_json::Value {
    let w = win_of(&webview);
    let t = state(&app);
    let Some(win) = t.wins.get(&w) else { return serde_json::Value::Null };
    let tabs: Vec<TabInfo> = win
        .order
        .iter()
        .map(|id| t.meta.get(id).cloned().unwrap_or(TabInfo { id: *id, ..Default::default() }))
        .collect();
    let asleep: Vec<u32> = win.order.iter().copied().filter(|id| t.asleep.contains_key(id)).collect();
    serde_json::json!({ "tabs": tabs, "active": win.active, "asleep": asleep })
}

fn move_tab(app: &AppHandle, id: u32, to: &str) -> bool {
    let Some(from) = owner(app, id) else { return false };
    if from == to {
        return false;
    }
    split_drop(app, id);
    let Some(target) = app.get_window(to) else { return false };
    let (next, empty) = {
        let mut t = state(app);
        let src = t.win(&from);
        src.order.retain(|x| *x != id);
        let next = if src.active == Some(id) {
            src.active = None;
            src.order.last().copied()
        } else {
            None
        };
        let empty = src.order.is_empty();
        t.owner.insert(id, to.to_string());
        t.win(to).order.push(id);
        (next, empty)
    };
    if let Some(view) = app.get_webview(&label(id)) {
        let _ = view.hide();
        let _ = view.reparent(&target);
    }
    let _ = app.emit_to(ui_label(&from).as_str(), "tab-gone", id);
    if empty {
        if let Some(win) = app.get_window(&from) {
            let _ = win.destroy();
        }
    } else if let Some(n) = next {
        activate_tab(app, n);
    }
    true
}

fn strip_at(app: &AppHandle, skip: &str, x: f64, y: f64) -> Option<(String, f64)> {
    let labels: Vec<(String, f64)> = {
        let t = state(app);
        t.wins.keys().map(|w| (w.clone(), t.top_in(w))).collect()
    };
    for (w, top) in labels.into_iter().filter(|(w, _)| w != skip) {
        let Some(win) = app.get_window(&w) else { continue };
        if win.is_minimized().unwrap_or(false) || !win.is_visible().unwrap_or(false) {
            continue;
        }
        let (Ok(p), Ok(sz), Ok(scale)) = (win.inner_position(), win.inner_size(), win.scale_factor()) else { continue };
        let strip = top.min(48.0) * scale;
        if x >= p.x as f64 && x <= p.x as f64 + sz.width as f64 && y >= p.y as f64 && y <= p.y as f64 + strip {
            return Some((w, (x - p.x as f64) / scale));
        }
    }
    None
}

fn adopt(app: &AppHandle, id: u32, to: &str, x: f64) {
    if !move_tab(app, id, to) {
        return;
    }
    let (info, asleep) = {
        let t = state(app);
        (t.meta.get(&id).cloned().unwrap_or(TabInfo { id, ..Default::default() }), t.asleep.contains_key(&id))
    };
    let _ = app.emit_to(ui_label(to).as_str(), "tab-adopt", serde_json::json!({ "info": info, "x": x, "asleep": asleep, "drag": drag_held() }));
    activate_tab(app, id);
    if let Some(win) = app.get_window(to) {
        let _ = win.set_focus();
    }
}

fn drag_held() -> bool {
    #[cfg(windows)]
    return native::mouse_down();
    #[cfg(not(windows))]
    false
}

fn watch_drop(app: AppHandle, w: String) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        let mut hit: Option<(String, f64)> = None;
        let mut dwell = 0;
        #[cfg(windows)]
        for _ in 0..2400 {
            let down = native::mouse_down();
            let over = app.cursor_position().ok().and_then(|c| strip_at(&app, &w, c.x, c.y));
            match (&over, &hit) {
                (Some((a, _)), Some((b, _))) if a == b => dwell += 1,
                _ => dwell = 0,
            }
            hit = over;
            if !down || dwell >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let Some((to, x)) = hit else { return };
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let ids = state(&a).wins.get(&w).map(|x| x.order.clone()).unwrap_or_default();
            for id in ids {
                adopt(&a, id, &to, x);
            }
        });
    });
}

#[tauri::command]
async fn tab_detach(app: AppHandle, webview: tauri::Webview, id: u32, gx: f64, gy: f64) -> Result<(), String> {
    let from = win_of(&webview);
    if owner(&app, id).as_deref() != Some(from.as_str()) {
        return Err("Вкладка не найдена".into());
    }
    let src = webview.window();
    let scale = src.scale_factor().unwrap_or(1.0);
    let size = src.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let c = app.cursor_position().map_err(|e| e.to_string())?;
    let (w, ready) = {
        let mut t = state(&app);
        match t.spare.take() {
            Some(s) => (s, true),
            None => {
                t.next_win += 1;
                (format!("w{}", t.next_win), false)
            }
        }
    };
    let at = LogicalPosition::new(c.x / scale - gx, c.y / scale - gy);
    let a = app.clone();
    let wl = w.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = app.run_on_main_thread(move || {
        let built = if ready {
            a.get_window(&wl).map(|win| {
                let _ = win.set_size(size);
                let _ = win.set_position(at);
            }).is_some()
        } else {
            build_window(&a, &wl, Some(at), size).is_ok()
        };
        let ok = built && move_tab(&a, id, &wl);
        if ok {
            activate_tab(&a, id);
            layout(&a, &wl);
            if let Some(win) = a.get_window(&wl) {
                let _ = win.show();
                let _ = win.set_focus();
                #[cfg(windows)]
                if native::mouse_down() {
                    let _ = win.start_dragging();
                }
            }
        }
        let _ = tx.send(ok);
    });
    if recv(rx).await != Some(true) {
        return Err("Не удалось открыть окно".into());
    }
    watch_drop(app, w);
    Ok(())
}

#[tauri::command]
async fn tab_prewarm(app: AppHandle, webview: tauri::Webview) {
    let src = webview.window();
    let scale = src.scale_factor().unwrap_or(1.0);
    let Ok(size) = src.inner_size().map(|s| s.to_logical::<f64>(scale)) else { return };
    let w = {
        let mut t = state(&app);
        if t.spare.is_some() {
            return;
        }
        t.next_win += 1;
        let w = format!("w{}", t.next_win);
        t.spare = Some(w.clone());
        w
    };
    let a = app.clone();
    let wl = w.clone();
    let _ = app.run_on_main_thread(move || {
        if build_window(&a, &wl, Some(LogicalPosition::new(-32000.0, -32000.0)), size).is_err() {
            state(&a).spare = None;
        }
    });
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let mut t = state(&a);
            if t.spare.as_deref() == Some(w.as_str()) {
                t.spare = None;
                drop(t);
                if let Some(win) = a.get_window(&w) {
                    let _ = win.destroy();
                }
            }
        });
    });
}

#[tauri::command]
async fn window_drag(app: AppHandle, webview: tauri::Webview) {
    let w = win_of(&webview);
    let _ = webview.window().start_dragging();
    watch_drop(app, w);
}

fn main() {
    let urls = defaults::from_args(std::env::args().skip(1));
    if !instance::claim(&urls) {
        return;
    }
    *STARTUP.lock().unwrap() = urls;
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
            app_version, update_check, update_status, update_install, update_stage, set_auto_update, launch_reply, split_set, split_ratios, split_exit, translate_text, side_toggle,
            pw_set_fill, pw_offer_reply, pw_list, pw_reveal, pw_delete, pw_clear, pw_edit, pw_add, pw_import_csv, pw_export_csv,
            import_scan, import_run, welcome_show, welcome_raise, welcome_close, reorder_tabs, set_tab_sleep,
            toggle_fullscreen, tab_zoom, set_zoom_base, tab_mute, set_color_scheme, vpn_traffic,
            startup_urls, set_mail, default_status, default_set, ext_page_state,
            window_tabs, tab_detach, tab_prewarm, window_drag
        ])
        .setup(|app| {
            if let Some(data) = zoom_path(app.handle()).and_then(|p| std::fs::read(p).ok()) {
                state(app.handle()).sites = serde_json::from_slice(&data).unwrap_or_default();
            }
            ext::patch_installed(app.handle());
            std::thread::spawn(defaults::refresh);
            let _ = std::fs::remove_dir_all(data_dir(app.handle()).join("update"));
            let opener = app.handle().clone();
            instance::serve(move |urls| {
                let a = opener.clone();
                tauri::async_runtime::spawn(async move { open_external(&a, urls) });
            });
            build_window(app.handle(), MAIN, None, LogicalSize::new(1280.0, 800.0))?;
            let sleeper = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    sleep(60_000).await;
                    let a = sleeper.clone();
                    let _ = sleeper.run_on_main_thread(move || sleep_idle_tabs(&a));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("не удалось запустить Vela")
        .run(|_, e| {
            if let tauri::RunEvent::Exit = e {
                vpn::stop();
                install_staged();
            }
        });
}
