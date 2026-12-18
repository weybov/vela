use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Url};

#[derive(Serialize, Deserialize, Clone)]
pub struct Login {
    pub id: u64,
    pub origin: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub used: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginView {
    pub id: u64,
    pub origin: String,
    pub host: String,
    pub username: String,
    pub created: u64,
    pub used: u64,
}

pub struct Offer {
    pub token: u64,
    pub origin: String,
    pub username: String,
    pub password: String,
}

static CACHE: Mutex<Option<Vec<Login>>> = Mutex::new(None);
static OFFER: Mutex<Option<Offer>> = Mutex::new(None);
static NEVER: Mutex<Vec<String>> = Mutex::new(Vec::new());
static FILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_fill(on: bool) {
    FILL.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn fill_on() -> bool {
    FILL.load(std::sync::atomic::Ordering::Relaxed)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn file(app: &AppHandle) -> PathBuf {
    app.path().app_local_data_dir().unwrap_or_default().join("passwords.bin")
}

pub fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::*;
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, windows_core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        Some(v)
    }
}

pub fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::*;
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        Some(v)
    }
}

fn with<R>(app: &AppHandle, f: impl FnOnce(&mut Vec<Login>) -> R) -> R {
    let mut g = CACHE.lock().unwrap();
    if g.is_none() {
        let list = std::fs::read(file(app))
            .ok()
            .and_then(|b| dpapi_unprotect(&b))
            .and_then(|b| serde_json::from_slice::<Vec<Login>>(&b).ok())
            .unwrap_or_default();
        *g = Some(list);
    }
    f(g.as_mut().unwrap())
}

fn save(app: &AppHandle, list: &[Login]) {
    let Ok(json) = serde_json::to_vec(list) else { return };
    let Some(enc) = dpapi_protect(&json) else { return };
    let p = file(app);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, enc).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

pub fn origin_of(url: &str) -> Option<String> {
    let u = Url::parse(url.trim()).ok()?;
    if u.scheme() != "https" && u.scheme() != "http" {
        return None;
    }
    let o = u.origin();
    o.is_tuple().then(|| o.ascii_serialization())
}

fn host_of(origin: &str) -> String {
    Url::parse(origin).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()
}

fn next_id(list: &[Login]) -> u64 {
    list.iter().map(|l| l.id).max().unwrap_or(0) + 1
}

pub fn list(app: &AppHandle) -> Vec<LoginView> {
    with(app, |l| {
        let mut v: Vec<LoginView> = l
            .iter()
            .map(|x| LoginView {
                id: x.id,
                host: host_of(&x.origin),
                origin: x.origin.clone(),
                username: x.username.clone(),
                created: x.created,
                used: x.used,
            })
            .collect();
        v.sort_by(|a, b| a.host.cmp(&b.host).then(a.username.cmp(&b.username)));
        v
    })
}

pub fn reveal(app: &AppHandle, id: u64) -> Option<String> {
    with(app, |l| l.iter().find(|x| x.id == id).map(|x| x.password.clone()))
}

pub fn delete(app: &AppHandle, id: u64) {
    with(app, |l| {
        l.retain(|x| x.id != id);
        save(app, l);
    });
}

pub fn clear(app: &AppHandle) {
    with(app, |l| {
        l.clear();
        save(app, l);
    });
}

pub fn edit(app: &AppHandle, id: u64, username: String, password: String) -> bool {
    with(app, |l| {
        let Some(x) = l.iter_mut().find(|x| x.id == id) else { return false };
        x.username = username;
        if !password.is_empty() {
            x.password = password;
        }
        save(app, l);
        true
    })
}

pub fn add(app: &AppHandle, url: &str, username: String, password: String) -> Result<(), String> {
    let origin = origin_of(url).or_else(|| origin_of(&format!("https://{}", url.trim()))).ok_or("Неверный адрес сайта")?;
    if password.is_empty() {
        return Err("Пароль не может быть пустым".into());
    }
    import(app, vec![(origin, username, password)]);
    Ok(())
}

pub fn import(app: &AppHandle, items: Vec<(String, String, String)>) -> (usize, usize) {
    with(app, |l| {
        let (mut added, mut updated) = (0, 0);
        for (url, user, pass) in items {
            if pass.is_empty() {
                continue;
            }
            let Some(origin) = origin_of(&url) else { continue };
            if let Some(x) = l.iter_mut().find(|x| x.origin == origin && x.username == user) {
                if x.password != pass {
                    x.password = pass;
                    updated += 1;
                }
                continue;
            }
            let id = next_id(l);
            l.push(Login { id, origin, username: user, password: pass, created: now(), used: 0 });
            added += 1;
        }
        if added + updated > 0 {
            save(app, l);
        }
        (added, updated)
    })
}

pub fn for_origin(app: &AppHandle, origin: &str) -> Vec<(String, String)> {
    with(app, |l| {
        let mut v: Vec<&Login> = l.iter().filter(|x| x.origin == origin).collect();
        v.sort_by(|a, b| b.used.cmp(&a.used));
        v.into_iter().map(|x| (x.username.clone(), x.password.clone())).collect()
    })
}

pub fn mark_used(app: &AppHandle, origin: &str, username: &str) {
    with(app, |l| {
        if let Some(x) = l.iter_mut().find(|x| x.origin == origin && x.username == username) {
            x.used = now();
            save(app, l);
        }
    });
}

pub fn offer(app: &AppHandle, origin: String, username: String, password: String) -> Option<(u64, bool)> {
    if password.is_empty() || password.len() > 512 || username.len() > 512 {
        return None;
    }
    if NEVER.lock().unwrap().contains(&origin) {
        return None;
    }
    let update = with(app, |l| {
        if l.iter().any(|x| x.origin == origin && x.username == username && x.password == password) {
            return Err(());
        }
        Ok(l.iter().find(|x| x.origin == origin && x.username == username).map(|x| x.id))
    })
    .ok()?;
    let token = now();
    *OFFER.lock().unwrap() = Some(Offer { token, origin, username, password });
    Some((token, update.is_some()))
}

pub fn offer_reply(app: &AppHandle, token: u64, choice: &str) {
    let Some(o) = OFFER.lock().unwrap().take_if(|o| o.token == token) else { return };
    match choice {
        "save" => {
            import(app, vec![(o.origin.clone(), o.username.clone(), o.password)]);
            mark_used(app, &o.origin, &o.username);
        }
        "never" => NEVER.lock().unwrap().push(o.origin),
        _ => {}
    }
}
