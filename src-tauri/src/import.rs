use std::path::{Path, PathBuf};

use base64::Engine;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub browser: String,
    pub name: String,
    pub profile: String,
    pub icon: String,
    pub kind: String,
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub state: PathBuf,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Result {
    pub bookmarks: Vec<Value>,
    pub bookmark_count: usize,
    pub history: Vec<Value>,
    pub passwords: usize,
    pub pw_skipped: usize,
    pub notes: Vec<String>,
    #[serde(skip)]
    pub logins: Vec<(String, String, String)>,
}

const CHROMIUM: &[(&str, &str, &str, bool, bool)] = &[
    ("chrome", "Google Chrome", "Google/Chrome/User Data", true, false),
    ("edge", "Microsoft Edge", "Microsoft/Edge/User Data", true, false),
    ("brave", "Brave", "BraveSoftware/Brave-Browser/User Data", true, false),
    ("yandex", "Яндекс Браузер", "Yandex/YandexBrowser/User Data", true, false),
    ("vivaldi", "Vivaldi", "Vivaldi/User Data", true, false),
    ("chromium", "Chromium", "Chromium/User Data", true, false),
    ("opera", "Opera", "Opera Software/Opera Stable", false, true),
    ("operagx", "Opera GX", "Opera Software/Opera GX Stable", false, true),
];

fn icon_for(key: &str) -> &'static str {
    match key {
        "chrome" | "chromium" => "chrome.google.com",
        "edge" => "microsoft.com",
        "brave" => "brave.com",
        "yandex" => "browser.yandex.ru",
        "vivaldi" => "vivaldi.com",
        "opera" | "operagx" => "opera.com",
        "firefox" => "firefox.com",
        _ => "",
    }
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

pub fn scan() -> Vec<Source> {
    let mut out = vec![];
    for (key, name, rel, user_data, roaming) in CHROMIUM {
        let Some(base) = env_dir(if *roaming { "APPDATA" } else { "LOCALAPPDATA" }) else { continue };
        let root = base.join(rel);
        let state = root.join("Local State");
        if !state.exists() {
            continue;
        }
        if !user_data {
            if root.join("Bookmarks").exists() || root.join("History").exists() || root.join("Default/History").exists() {
                let dir = if root.join("History").exists() { root.clone() } else { root.join("Default") };
                out.push(Source {
                    id: format!("{key}:"),
                    browser: name.to_string(),
                    name: name.to_string(),
                    profile: String::new(),
                    icon: icon_for(key).into(),
                    kind: "chromium".into(),
                    dir,
                    state,
                });
            }
            continue;
        }
        let info: Value = std::fs::read_to_string(&state).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        let mut profiles: Vec<(String, String)> = info["profile"]["info_cache"]
            .as_object()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v["name"].as_str().unwrap_or(k).to_string())).collect())
            .unwrap_or_default();
        if profiles.is_empty() {
            profiles.push(("Default".into(), String::new()));
        }
        profiles.sort_by(|a, b| (a.0 != "Default").cmp(&(b.0 != "Default")).then(a.0.cmp(&b.0)));
        let many = profiles.len() > 1;
        for (dir, pname) in profiles {
            let pdir = root.join(&dir);
            if !pdir.join("History").exists() && !pdir.join("Bookmarks").exists() {
                continue;
            }
            out.push(Source {
                id: format!("{key}:{dir}"),
                browser: name.to_string(),
                name: if many && !pname.is_empty() { format!("{name} — {pname}") } else { name.to_string() },
                profile: pname,
                icon: icon_for(key).into(),
                kind: "chromium".into(),
                dir: pdir,
                state: state.clone(),
            });
        }
    }
    if let Some(app) = env_dir("APPDATA") {
        let ff = app.join("Mozilla/Firefox");
        if let Ok(ini) = std::fs::read_to_string(ff.join("profiles.ini")) {
            let mut list: Vec<(String, PathBuf, bool)> = vec![];
            let (mut name, mut path, mut rel, mut def) = (String::new(), String::new(), true, false);
            let flush = |name: &mut String, path: &mut String, rel: &mut bool, def: &mut bool, list: &mut Vec<(String, PathBuf, bool)>| {
                if !path.is_empty() {
                    let p = if *rel { ff.join(path.as_str()) } else { PathBuf::from(path.as_str()) };
                    list.push((std::mem::take(name), p, *def));
                }
                path.clear();
                name.clear();
                *rel = true;
                *def = false;
            };
            for line in ini.lines() {
                let l = line.trim();
                if l.starts_with('[') {
                    flush(&mut name, &mut path, &mut rel, &mut def, &mut list);
                } else if let Some(v) = l.strip_prefix("Name=") {
                    name = v.into();
                } else if let Some(v) = l.strip_prefix("Path=") {
                    path = v.into();
                } else if let Some(v) = l.strip_prefix("IsRelative=") {
                    rel = v == "1";
                } else if l == "Default=1" {
                    def = true;
                }
            }
            flush(&mut name, &mut path, &mut rel, &mut def, &mut list);
            list.retain(|(_, p, _)| p.join("places.sqlite").exists());
            list.sort_by_key(|(_, p, d)| (!d, std::fs::metadata(p.join("places.sqlite")).and_then(|m| m.modified()).ok().map(std::cmp::Reverse)));
            let many = list.len() > 1;
            for (i, (pname, p, _)) in list.into_iter().enumerate() {
                out.push(Source {
                    id: format!("firefox:{i}"),
                    browser: "Firefox".into(),
                    name: if many { format!("Firefox — {pname}") } else { "Firefox".into() },
                    profile: pname,
                    icon: icon_for("firefox").into(),
                    kind: "firefox".into(),
                    dir: p,
                    state: PathBuf::new(),
                });
            }
        }
    }
    out
}

fn open_copy(path: &Path) -> std::result::Result<(Connection, tempdir::Dir), String> {
    let tmp = tempdir::Dir::new().ok_or("Не удалось создать временную папку")?;
    let name = path.file_name().unwrap_or_default();
    let dst = tmp.0.join(name);
    std::fs::copy(path, &dst).map_err(|_| "Закройте браузер, из которого переносите данные, и попробуйте снова".to_string())?;
    for ext in ["-wal", "-shm"] {
        let mut s = path.as_os_str().to_owned();
        s.push(ext);
        let mut d = dst.as_os_str().to_owned();
        d.push(ext);
        let _ = std::fs::copy(PathBuf::from(s), PathBuf::from(d));
    }
    let conn = Connection::open_with_flags(&dst, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|e| e.to_string())?;
    Ok((conn, tmp))
}

mod tempdir {
    pub struct Dir(pub std::path::PathBuf);
    impl Dir {
        pub fn new() -> Option<Self> {
            let p = std::env::temp_dir().join(format!(
                "vela-import-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos()
            ));
            std::fs::create_dir_all(&p).ok()?;
            Some(Dir(p))
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn web(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}

struct Folder {
    title: String,
    items: Vec<(String, String)>,
}

fn to_vela(top: Vec<(String, String)>, folders: Vec<Folder>) -> (Vec<Value>, usize) {
    let mut out = vec![];
    let mut n = 0;
    for (u, t) in top {
        n += 1;
        out.push(json!({ "u": u, "t": t }));
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    for (i, f) in folders.into_iter().enumerate() {
        if f.items.is_empty() {
            continue;
        }
        n += f.items.len();
        let items: Vec<Value> = f.items.into_iter().map(|(u, t)| json!({ "u": u, "t": t })).collect();
        out.push(json!({ "folder": true, "id": format!("f{}", stamp + i as u128), "t": f.title, "items": items }));
    }
    (out, n)
}

fn chromium_bookmarks(dir: &Path) -> (Vec<Value>, usize) {
    let Ok(text) = std::fs::read_to_string(dir.join("Bookmarks")) else { return (vec![], 0) };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return (vec![], 0) };
    fn collect(node: &Value, out: &mut Vec<(String, String)>) {
        for c in node["children"].as_array().into_iter().flatten() {
            if c["type"] == "url" {
                let u = c["url"].as_str().unwrap_or("");
                if web(u) {
                    out.push((u.to_string(), c["name"].as_str().unwrap_or("").to_string()));
                }
            } else {
                collect(c, out);
            }
        }
    }
    let mut top = vec![];
    let mut folders = vec![];
    for c in v["roots"]["bookmark_bar"]["children"].as_array().into_iter().flatten() {
        if c["type"] == "url" {
            let u = c["url"].as_str().unwrap_or("");
            if web(u) {
                top.push((u.to_string(), c["name"].as_str().unwrap_or("").to_string()));
            }
        } else {
            let mut items = vec![];
            collect(c, &mut items);
            folders.push(Folder { title: c["name"].as_str().unwrap_or("Папка").to_string(), items });
        }
    }
    for (root, title) in [("other", "Другие закладки"), ("synced", "Закладки с телефона")] {
        let mut items = vec![];
        collect(&v["roots"][root], &mut items);
        folders.push(Folder { title: title.into(), items });
    }
    to_vela(top, folders)
}

fn chromium_history(dir: &Path) -> std::result::Result<Vec<Value>, String> {
    let (conn, _tmp) = open_copy(&dir.join("History"))?;
    let mut st = conn
        .prepare("SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 AND title != '' ORDER BY last_visit_time DESC LIMIT 3000")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([], |r| {
            let t: i64 = r.get(3)?;
            Ok(json!({
                "u": r.get::<_, String>(0)?, "t": r.get::<_, String>(1)?, "n": r.get::<_, i64>(2)?,
                "ts": (t / 1000 - 11_644_473_600_000).max(0),
            }))
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().filter(|v| web(v["u"].as_str().unwrap_or(""))).collect())
}

fn chromium_key(state: &Path) -> Option<Vec<u8>> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(state).ok()?).ok()?;
    let enc = base64::engine::general_purpose::STANDARD.decode(v["os_crypt"]["encrypted_key"].as_str()?).ok()?;
    let raw = enc.strip_prefix(b"DPAPI")?;
    crate::passwords::dpapi_unprotect(raw)
}

fn chromium_passwords(src: &Source, res: &mut Result) -> std::result::Result<(), String> {
    use aes_gcm::aead::{Aead, KeyInit};
    let path = src.dir.join("Login Data");
    if !path.exists() {
        return Ok(());
    }
    let key = chromium_key(&src.state);
    let (conn, _tmp) = open_copy(&path)?;
    let mut st = conn
        .prepare("SELECT origin_url, username_value, password_value FROM logins WHERE blacklisted_by_user = 0")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))
        .map_err(|e| e.to_string())?;
    let mut app_bound = 0;
    for (url, user, blob) in rows.flatten() {
        if blob.is_empty() || !web(&url) {
            continue;
        }
        let plain = if blob.starts_with(b"v10") || blob.starts_with(b"v11") {
            key.as_ref().and_then(|k| {
                let c = aes_gcm::Aes256Gcm::new_from_slice(k).ok()?;
                c.decrypt(aes_gcm::Nonce::from_slice(&blob[3..15]), &blob[15..]).ok()
            })
        } else if blob.starts_with(b"v20") {
            app_bound += 1;
            None
        } else {
            crate::passwords::dpapi_unprotect(&blob)
        };
        match plain.and_then(|p| String::from_utf8(p).ok()) {
            Some(p) => res.logins.push((url, user, p)),
            None => res.pw_skipped += 1,
        }
    }
    if app_bound > 0 {
        res.notes.push(format!(
            "{} защищает пароли от других программ. Экспортируйте их в файл: {} → Пароли → Настройки → Экспорт, затем загрузите файл в Vela.",
            src.browser,
            src.browser
        ));
    } else if res.pw_skipped > 0 && src.id.starts_with("yandex") {
        res.notes.push("Яндекс Браузер шифрует пароли по-своему. Экспортируйте их в файл в его настройках паролей и загрузите в Vela.".into());
    }
    Ok(())
}

fn firefox_bookmarks(dir: &Path) -> std::result::Result<(Vec<Value>, usize), String> {
    let (conn, _tmp) = open_copy(&dir.join("places.sqlite"))?;
    let mut st = conn
        .prepare("SELECT b.id, b.type, b.parent, IFNULL(b.title, ''), IFNULL(p.url, ''), b.guid FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id = b.fk ORDER BY b.parent, b.position")
        .map_err(|e| e.to_string())?;
    let rows: Vec<(i64, i64, i64, String, String, String)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    let id_of = |guid: &str| rows.iter().find(|r| r.5 == guid).map(|r| r.0);
    fn collect(rows: &[(i64, i64, i64, String, String, String)], parent: i64, out: &mut Vec<(String, String)>) {
        for r in rows.iter().filter(|r| r.2 == parent) {
            if r.1 == 1 {
                if r.4.starts_with("http://") || r.4.starts_with("https://") {
                    out.push((r.4.clone(), r.3.clone()));
                }
            } else if r.1 == 2 {
                collect(rows, r.0, out);
            }
        }
    }
    let mut top = vec![];
    let mut folders = vec![];
    if let Some(tb) = id_of("toolbar_____") {
        for r in rows.iter().filter(|r| r.2 == tb) {
            if r.1 == 1 && web(&r.4) {
                top.push((r.4.clone(), r.3.clone()));
            } else if r.1 == 2 {
                let mut items = vec![];
                collect(&rows, r.0, &mut items);
                folders.push(Folder { title: if r.3.is_empty() { "Папка".into() } else { r.3.clone() }, items });
            }
        }
    }
    for (guid, title) in [("menu________", "Меню закладок"), ("unfiled_____", "Другие закладки"), ("mobile______", "Закладки с телефона")] {
        if let Some(id) = id_of(guid) {
            let mut items = vec![];
            collect(&rows, id, &mut items);
            folders.push(Folder { title: title.into(), items });
        }
    }
    Ok(to_vela(top, folders))
}

fn firefox_history(dir: &Path) -> std::result::Result<Vec<Value>, String> {
    let (conn, _tmp) = open_copy(&dir.join("places.sqlite"))?;
    let mut st = conn
        .prepare("SELECT url, IFNULL(title, ''), visit_count, IFNULL(last_visit_date, 0) FROM moz_places WHERE visit_count > 0 AND hidden = 0 AND title IS NOT NULL AND title != '' ORDER BY last_visit_date DESC LIMIT 3000")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([], |r| {
            Ok(json!({
                "u": r.get::<_, String>(0)?, "t": r.get::<_, String>(1)?, "n": r.get::<_, i64>(2)?,
                "ts": r.get::<_, i64>(3)? / 1000,
            }))
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().filter(|v| web(v["u"].as_str().unwrap_or(""))).collect())
}

mod der {
    pub enum Node<'a> {
        Seq(Vec<Node<'a>>),
        Oct(&'a [u8]),
        Oid(&'a [u8]),
        Int(&'a [u8]),
        Other,
    }
    pub fn parse(b: &[u8]) -> Option<(Node<'_>, &[u8])> {
        let tag = *b.first()?;
        let mut len = *b.get(1)? as usize;
        let mut off = 2;
        if len & 0x80 != 0 {
            let n = len & 0x7f;
            if n > 4 {
                return None;
            }
            len = 0;
            for i in 0..n {
                len = (len << 8) | *b.get(2 + i)? as usize;
            }
            off += n;
        }
        let body = b.get(off..off + len)?;
        let rest = &b[off + len..];
        let node = match tag {
            0x30 => {
                let mut items = vec![];
                let mut cur = body;
                while !cur.is_empty() {
                    let (n, r) = parse(cur)?;
                    items.push(n);
                    cur = r;
                }
                Node::Seq(items)
            }
            0x04 => Node::Oct(body),
            0x06 => Node::Oid(body),
            0x02 => Node::Int(body),
            _ => Node::Other,
        };
        Some((node, rest))
    }
    impl<'a> Node<'a> {
        pub fn at(&self, i: usize) -> Option<&Node<'a>> {
            match self {
                Node::Seq(v) => v.get(i),
                _ => None,
            }
        }
        pub fn oct(&self) -> Option<&'a [u8]> {
            match self {
                Node::Oct(b) => Some(b),
                _ => None,
            }
        }
        pub fn oid(&self) -> Option<&'a [u8]> {
            match self {
                Node::Oid(b) => Some(b),
                _ => None,
            }
        }
        pub fn int(&self) -> Option<u64> {
            match self {
                Node::Int(b) => Some(b.iter().fold(0u64, |a, x| (a << 8) | *x as u64)),
                _ => None,
            }
        }
    }
}

const OID_PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d];
const OID_AES256_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a];
const OID_DES3_CBC: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x03, 0x07];

fn unpad(mut v: Vec<u8>) -> Vec<u8> {
    if let Some(&p) = v.last() {
        let p = p as usize;
        if p > 0 && p <= 16 && p <= v.len() && v[v.len() - p..].iter().all(|&x| x as usize == p) {
            v.truncate(v.len() - p);
        }
    }
    v
}

fn aes256_cbc(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    use cbc::cipher::{BlockDecryptMut, KeyIvInit};
    let mut buf = data.to_vec();
    let d = cbc::Decryptor::<aes::Aes256>::new_from_slices(key, iv).ok()?;
    let n = d.decrypt_padded_mut::<cbc::cipher::block_padding::NoPadding>(&mut buf).ok()?.len();
    buf.truncate(n);
    Some(unpad(buf))
}

fn des3_cbc(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    use cbc::cipher::{BlockDecryptMut, KeyIvInit};
    let mut buf = data.to_vec();
    let d = cbc::Decryptor::<des::TdesEde3>::new_from_slices(key.get(..24)?, iv).ok()?;
    let n = d.decrypt_padded_mut::<cbc::cipher::block_padding::NoPadding>(&mut buf).ok()?.len();
    buf.truncate(n);
    Some(unpad(buf))
}

fn nss_pbe(global_salt: &[u8], blob: &[u8]) -> Option<Vec<u8>> {
    use sha1::Digest;
    let (root, _) = der::parse(blob)?;
    let algo = root.at(0)?;
    if algo.at(0)?.oid()? != OID_PBES2 {
        return None;
    }
    let params = algo.at(1)?;
    let kdf = params.at(0)?.at(1)?;
    let salt = kdf.at(0)?.oct()?;
    let iters = kdf.at(1)?.int()? as u32;
    let key_len = kdf.at(2)?.int()? as usize;
    let cipher = params.at(1)?;
    if cipher.at(0)?.oid()? != OID_AES256_CBC {
        return None;
    }
    let iv_body = cipher.at(1)?.oct()?;
    let mut iv = vec![0x04, 0x0e];
    iv.extend_from_slice(iv_body);
    let data = root.at(1)?.oct()?;
    let pass = sha1::Sha1::digest(global_salt);
    let mut key = vec![0u8; key_len];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(&pass, salt, iters, &mut key);
    aes256_cbc(&key, &iv, data)
}

fn firefox_key(dir: &Path) -> std::result::Result<Vec<u8>, &'static str> {
    let (conn, _tmp) = open_copy(&dir.join("key4.db")).map_err(|_| "no-db")?;
    let (salt, check): (Vec<u8>, Vec<u8>) = conn
        .query_row("SELECT item1, item2 FROM metaData WHERE id = 'password'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| "no-db")?;
    match nss_pbe(&salt, &check) {
        Some(v) if v.starts_with(b"password-check") => {}
        _ => return Err("master"),
    }
    let mut st = conn.prepare("SELECT a11 FROM nssPrivate").map_err(|_| "no-db")?;
    let keys: Vec<Vec<u8>> = st.query_map([], |r| r.get(0)).map_err(|_| "no-db")?.flatten().collect();
    for k in keys {
        if let Some(v) = nss_pbe(&salt, &k) {
            if v.len() >= 24 {
                return Ok(v);
            }
        }
    }
    Err("no-key")
}

fn firefox_decrypt(key: &[u8], b64: &str) -> Option<String> {
    let blob = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let (root, _) = der::parse(&blob)?;
    let algo = root.at(1)?;
    let iv = algo.at(1)?.oct()?;
    let data = root.at(2)?.oct()?;
    let oid = algo.at(0)?.oid()?;
    let out = if oid == OID_DES3_CBC {
        des3_cbc(key, iv, data)?
    } else if oid == OID_AES256_CBC {
        aes256_cbc(key.get(..32)?, iv, data)?
    } else {
        return None;
    };
    String::from_utf8(out).ok()
}

fn firefox_passwords(dir: &Path, res: &mut Result) {
    let Ok(text) = std::fs::read_to_string(dir.join("logins.json")) else { return };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return };
    let logins = v["logins"].as_array().cloned().unwrap_or_default();
    if logins.is_empty() {
        return;
    }
    let key = match firefox_key(dir) {
        Ok(k) => k,
        Err(e) => {
            res.pw_skipped += logins.len();
            res.notes.push(if e == "master" {
                "В Firefox установлен основной пароль. Экспортируйте пароли в файл: Firefox → Пароли → ⋯ → Экспорт, затем загрузите файл в Vela.".into()
            } else {
                "Не удалось прочитать пароли Firefox. Экспортируйте их в файл и загрузите в Vela.".into()
            });
            return;
        }
    };
    for l in logins {
        let url = l["hostname"].as_str().unwrap_or("").to_string();
        let user = l["encryptedUsername"].as_str().and_then(|s| firefox_decrypt(&key, s));
        let pass = l["encryptedPassword"].as_str().and_then(|s| firefox_decrypt(&key, s));
        match (user, pass) {
            (Some(u), Some(p)) if web(&url) => res.logins.push((url, u, p)),
            _ => res.pw_skipped += 1,
        }
    }
}

pub fn run(id: &str, bookmarks: bool, history: bool, passwords: bool) -> std::result::Result<Result, String> {
    let src = scan().into_iter().find(|s| s.id == id).ok_or("Браузер не найден")?;
    let mut res = Result::default();
    if src.kind == "firefox" {
        if bookmarks {
            match firefox_bookmarks(&src.dir) {
                Ok((b, n)) => {
                    res.bookmarks = b;
                    res.bookmark_count = n;
                }
                Err(e) => res.notes.push(e),
            }
        }
        if history {
            match firefox_history(&src.dir) {
                Ok(h) => res.history = h,
                Err(e) => res.notes.push(e),
            }
        }
        if passwords {
            firefox_passwords(&src.dir, &mut res);
        }
    } else {
        if bookmarks {
            let (b, n) = chromium_bookmarks(&src.dir);
            res.bookmarks = b;
            res.bookmark_count = n;
        }
        if history {
            match chromium_history(&src.dir) {
                Ok(h) => res.history = h,
                Err(e) => res.notes.push(e),
            }
        }
        if passwords {
            if let Err(e) = chromium_passwords(&src, &mut res) {
                res.notes.push(e);
            }
        }
    }
    res.notes.dedup();
    Ok(res)
}

pub fn parse_csv(text: &str) -> std::result::Result<Vec<(String, String, String)>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut rows: Vec<Vec<String>> = vec![];
    let mut row = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    let header: Vec<String> = rows.first().ok_or("Файл пустой")?.iter().map(|h| h.trim().to_ascii_lowercase()).collect();
    let col = |names: &[&str]| header.iter().position(|h| names.contains(&h.as_str()));
    let url = col(&["url", "origin", "hostname", "website", "login_uri", "адрес"]).ok_or("В файле нет столбца с адресом сайта (url)")?;
    let user = col(&["username", "login", "user", "login_username", "email", "логин"]).ok_or("В файле нет столбца с логином (username)")?;
    let pass = col(&["password", "login_password", "пароль"]).ok_or("В файле нет столбца с паролем (password)")?;
    let out: Vec<_> = rows
        .iter()
        .skip(1)
        .filter_map(|r| {
            let u = r.get(url)?.trim().to_string();
            let u = if web(&u) { u } else if !u.is_empty() && !u.contains("://") { format!("https://{u}") } else { return None };
            Some((u, r.get(user).cloned().unwrap_or_default(), r.get(pass)?.clone()))
        })
        .filter(|r| !r.2.is_empty())
        .collect();
    if out.is_empty() {
        return Err("В файле не найдено паролей".into());
    }
    Ok(out)
}

