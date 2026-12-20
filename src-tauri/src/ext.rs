use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use tauri::AppHandle;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub wid: String,
    pub store: String,
    pub sid: String,
    pub name: String,
    pub version: String,
    pub dir: String,
    pub icon: String,
    pub popup: String,
    pub options: String,
}

static LOCK: Mutex<()> = Mutex::new(());

pub fn root(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("extensions")
}

pub fn load(app: &AppHandle) -> Vec<Meta> {
    fs::read(root(app).join("index.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, list: &[Meta]) {
    let _g = LOCK.lock();
    let _ = fs::create_dir_all(root(app));
    let _ = fs::write(root(app).join("index.json"), serde_json::to_vec_pretty(list).unwrap_or_default());
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .into()
}

fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let mut resp = agent().get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => "Расширение не найдено или больше не поддерживается".to_string(),
        e => format!("Не удалось скачать: {e}"),
    })?;
    resp.body_mut()
        .with_config()
        .limit(300 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| format!("Не удалось скачать: {e}"))
}

pub fn valid_id(store: &str, id: &str) -> bool {
    match store {
        "chrome" => id.len() == 32 && id.bytes().all(|c| (b'a'..=b'p').contains(&c)),
        "firefox" => {
            !id.is_empty() && id.len() <= 100 && id.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        }
        _ => false,
    }
}

pub fn download(app: &AppHandle, store: &str, id: &str) -> Result<Meta, String> {
    let (zip, key) = match store {
        "chrome" => {
            let url = format!(
                "https://clients2.google.com/service/update2/crx?response=redirect&os=win&arch=x64\
                 &os_arch=x86_64&nacl_arch=x86-64&prod=chromecrx&prodchannel=&prodversion=159.0.0.0\
                 &lang=ru&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
            );
            let crx = get_bytes(&url)?;
            let (zip, key) = split_crx(&crx, id)?;
            (zip.to_vec(), key)
        }
        _ => {
            let info: Value = agent()
                .get(&format!("https://addons.mozilla.org/api/v5/addons/addon/{id}/"))
                .call()
                .map_err(|_| "Дополнение не найдено".to_string())?
                .body_mut()
                .read_to_string()
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .ok_or("Не удалось прочитать ответ магазина")?;
            let url = info["current_version"]["file"]["url"]
                .as_str()
                .ok_or("У дополнения нет файла для установки")?;
            if !url.starts_with("https://addons.mozilla.org/") {
                return Err("Неожиданный адрес файла".into());
            }
            (get_bytes(url)?, None)
        }
    };

    let dir = root(app).join(format!("{store}-{id}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    unzip(&zip, &dir)?;

    let mpath = dir.join("manifest.json");
    let raw = fs::read(&mpath).map_err(|_| "В расширении нет manifest.json".to_string())?;
    let raw = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&raw);
    let mut m: Value = serde_json::from_slice(raw).map_err(|e| format!("Повреждён manifest.json: {e}"))?;
    if store == "firefox" {
        adapt_firefox(&mut m, &dir)?;
    } else if m["manifest_version"].as_i64() == Some(2) {
        return Err("Это расширение устарело (Manifest V2): Chromium его больше не запускает".into());
    }
    if let Some(k) = key {
        m["key"] = Value::String(k);
    }
    keep_off_ui(&mut m);
    fs::write(&mpath, serde_json::to_vec_pretty(&m).unwrap()).map_err(|e| e.to_string())?;

    Ok(Meta {
        wid: String::new(),
        store: store.into(),
        sid: id.into(),
        name: localized(&m, &dir, "name"),
        version: m["version"].as_str().unwrap_or("").into(),
        dir: dir.to_string_lossy().into(),
        icon: pick_icon(&m),
        popup: m["action"]["default_popup"].as_str().unwrap_or("").trim_start_matches('/').into(),
        options: m["options_ui"]["page"]
            .as_str()
            .or(m["options_page"].as_str())
            .unwrap_or("")
            .trim_start_matches('/')
            .into(),
    })
}

fn keep_off_ui(m: &mut Value) -> bool {
    const UI: &str = "*://tauri.localhost/*";
    let mut changed = false;
    for cs in m.get_mut("content_scripts").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(o) = cs.as_object_mut() else { continue };
        let ex = o.entry("exclude_matches").or_insert_with(|| Value::Array(vec![]));
        if let Some(list) = ex.as_array_mut() {
            if !list.iter().any(|v| v == UI) {
                list.push(UI.into());
                changed = true;
            }
        }
    }
    changed
}

pub fn patch_installed(app: &AppHandle) {
    for meta in load(app) {
        let path = Path::new(&meta.dir).join("manifest.json");
        let Some(mut m) = fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        if keep_off_ui(&mut m) {
            let _ = fs::write(&path, serde_json::to_vec_pretty(&m).unwrap_or_default());
        }
    }
}

fn split_crx<'a>(crx: &'a [u8], id: &str) -> Result<(&'a [u8], Option<String>), String> {
    if crx.len() < 12 || &crx[..4] != b"Cr24" {
        return Err("Файл расширения повреждён".into());
    }
    let len = u32::from_le_bytes(crx[8..12].try_into().unwrap()) as usize;
    let header = crx.get(12..12 + len).ok_or("Файл расширения повреждён")?;
    let zip = &crx[12 + len..];
    let mut key = None;
    for (field, proof) in proto_fields(header) {
        if field != 2 {
            continue;
        }
        for (f, pk) in proto_fields(proof) {
            if f == 1 && crx_id(pk) == id {
                key = Some(base64::engine::general_purpose::STANDARD.encode(pk));
            }
        }
    }
    Ok((zip, key))
}

fn crx_id(key: &[u8]) -> String {
    Sha256::digest(key)[..16]
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .map(|n| (b'a' + n) as char)
        .collect()
}

fn proto_fields(mut b: &[u8]) -> Vec<(u64, &[u8])> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let (&c, rest) = b.split_first()?;
            *b = rest;
            v |= ((c & 0x7f) as u64) << (7 * i);
            if c & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let mut out = vec![];
    while let Some(tag) = varint(&mut b) {
        match tag & 7 {
            2 => {
                let Some(n) = varint(&mut b) else { break };
                let n = n as usize;
                if n > b.len() {
                    break;
                }
                out.push((tag >> 3, &b[..n]));
                b = &b[n..];
            }
            0 => {
                if varint(&mut b).is_none() {
                    break;
                }
            }
            _ => break,
        }
    }
    out
}

fn unzip(bytes: &[u8], dir: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Архив повреждён: {e}"))?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { continue };
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
        if first.starts_with('_') && first != "_locales" {
            continue;
        }
        let out = dir.join(rel);
        if f.is_dir() {
            let _ = fs::create_dir_all(&out);
            continue;
        }
        if let Some(p) = out.parent() {
            let _ = fs::create_dir_all(p);
        }
        let mut buf = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        fs::write(&out, buf).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const SHIM: &str = "if (typeof globalThis.browser === 'undefined') globalThis.browser = globalThis.chrome;\n";

fn adapt_firefox(m: &mut Value, dir: &Path) -> Result<(), String> {
    let Some(o) = m.as_object_mut() else { return Err("Повреждён manifest.json".into()) };
    for k in ["browser_specific_settings", "applications", "developer", "sidebar_action", "user_scripts",
              "theme_experiment", "protocol_handlers", "chrome_settings_overrides"] {
        o.remove(k);
    }
    let v2 = o.get("manifest_version").and_then(Value::as_i64) == Some(2);
    o.insert("manifest_version".into(), json!(3));
    fs::write(dir.join("vela-shim.js"), SHIM).map_err(|e| e.to_string())?;

    if v2 {
        if let Some(a) = o.remove("browser_action").or_else(|| o.remove("page_action")) {
            let mut a = a;
            if let Some(ao) = a.as_object_mut() {
                for k in ["browser_style", "show_matches", "hide_matches", "pinned", "theme_icons", "default_area"] {
                    ao.remove(k);
                }
            }
            o.insert("action".into(), a);
        }
        o.remove("page_action");
        o.remove("content_security_policy");
        if let Some(Value::Array(w)) = o.get("web_accessible_resources").cloned() {
            if w.iter().all(Value::is_string) {
                o.insert("web_accessible_resources".into(), json!([{ "resources": w, "matches": ["<all_urls>"] }]));
            }
        }
    }
    if let Some(a) = o.get_mut("action").and_then(Value::as_object_mut) {
        a.remove("browser_style");
        a.remove("theme_icons");
    }

    let mut hosts: Vec<Value> = o.get("host_permissions").and_then(Value::as_array).cloned().unwrap_or_default();
    for key in ["permissions", "optional_permissions"] {
        if let Some(Value::Array(list)) = o.get(key).cloned() {
            let mut keep = vec![];
            for p in list {
                let Some(s) = p.as_str() else { continue };
                if s == "<all_urls>" || s.contains("://") || s.starts_with('*') {
                    if key == "permissions" {
                        hosts.push(p.clone());
                    }
                    continue;
                }
                let s = match s {
                    "menus" => "contextMenus",
                    "webRequestBlocking" | "menus.overrideContext" | "find" | "pkcs11" | "dns" | "theme"
                    | "browserSettings" | "captivePortal" | "geckoProfiler" | "normandyAddonStudy"
                    | "telemetry" | "urlbar" => continue,
                    s => s,
                };
                keep.push(json!(s));
            }
            o.insert(key.into(), Value::Array(keep));
        }
    }
    if !hosts.is_empty() {
        o.insert("host_permissions".into(), Value::Array(hosts));
    }

    if let Some(bg) = o.get("background").cloned() {
        let mut scripts: Vec<String> = bg["scripts"]
            .as_array()
            .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        if let Some(page) = bg["page"].as_str() {
            if let Ok(html) = fs::read_to_string(dir.join(page.trim_start_matches('/'))) {
                for part in html.split("src=").skip(1) {
                    let q = part.chars().next().unwrap_or('"');
                    if let Some(src) = part[1..].split(q).next() {
                        if !src.starts_with("http") {
                            scripts.push(src.trim_start_matches('/').to_string());
                        }
                    }
                }
            }
        }
        if bg["service_worker"].is_null() && !scripts.is_empty() {
            let module = bg["type"].as_str() == Some("module");
            let body = if module {
                std::iter::once("import './vela-shim.js';".to_string())
                    .chain(scripts.iter().map(|s| format!("import '/{s}';")))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                let list = std::iter::once("'vela-shim.js'".to_string())
                    .chain(scripts.iter().map(|s| format!("'/{s}'")))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("self.window = self;\nimportScripts({list});\n")
            };
            fs::write(dir.join("vela-bg.js"), body).map_err(|e| e.to_string())?;
            let mut nb = Map::new();
            nb.insert("service_worker".into(), json!("vela-bg.js"));
            if module {
                nb.insert("type".into(), json!("module"));
            }
            o.insert("background".into(), Value::Object(nb));
        }
    }

    if let Some(Value::Array(cs)) = o.get_mut("content_scripts") {
        for c in cs.iter_mut() {
            if let Some(Value::Array(js)) = c.get_mut("js") {
                js.insert(0, json!("vela-shim.js"));
            }
        }
    }
    shim_html(dir, dir);
    Ok(())
}

fn shim_html(root: &Path, dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            shim_html(root, &p);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("html")) {
            let Ok(s) = fs::read_to_string(&p) else { continue };
            let lower = s.to_ascii_lowercase();
            let tag = "<script src=\"/vela-shim.js\"></script>";
            let out = match lower.find("<head") .and_then(|i| lower[i..].find('>').map(|j| i + j + 1)) {
                Some(at) => format!("{}{}{}", &s[..at], tag, &s[at..]),
                None => format!("{tag}{s}"),
            };
            let _ = fs::write(&p, out);
        }
    }
}

fn localized(m: &Value, dir: &Path, key: &str) -> String {
    let v = m[key].as_str().unwrap_or("").to_string();
    let Some(msg) = v.strip_prefix("__MSG_").and_then(|s| s.strip_suffix("__")) else { return v };
    let def = m["default_locale"].as_str().unwrap_or("en");
    for loc in ["ru", def, "en", "en_US"] {
        let Ok(b) = fs::read(dir.join("_locales").join(loc).join("messages.json")) else { continue };
        let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b).to_vec();
        let Ok(Value::Object(all)) = serde_json::from_slice::<Value>(&b) else { continue };
        if let Some((_, e)) = all.iter().find(|(k, _)| k.eq_ignore_ascii_case(msg)) {
            if let Some(s) = e["message"].as_str() {
                return s.to_string();
            }
        }
    }
    v
}

fn pick_icon(m: &Value) -> String {
    let best = |v: &Value| -> Option<String> {
        if let Some(s) = v.as_str() {
            return Some(s.to_string());
        }
        let o = v.as_object()?;
        let mut sizes: Vec<(u32, &str)> =
            o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?))).collect();
        sizes.sort();
        sizes.iter().find(|(s, _)| *s >= 32).or(sizes.last()).map(|(_, p)| p.to_string())
    };
    best(&m["icons"])
        .or_else(|| best(&m["action"]["default_icon"]))
        .unwrap_or_default()
        .trim_start_matches('/')
        .to_string()
}

pub fn icon_data(meta: &Meta) -> String {
    if meta.icon.is_empty() {
        return String::new();
    }
    let p = Path::new(&meta.dir).join(&meta.icon);
    let Ok(b) = fs::read(&p) else { return String::new() };
    let mime = match p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("svg") => "image/svg+xml",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/png",
    };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
}
