use std::collections::HashSet;
use std::path::PathBuf;

use tauri::AppHandle;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{AssocQueryStringW, ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{HSTRING, PCWSTR, PWSTR};

const DENIED: &[&str] = &[
    "about", "afp", "blob", "chrome", "chrome-extension", "data", "disk", "disks", "edge", "file", "hcp", "http",
    "https", "ie.http", "javascript", "mk", "ms-help", "ms-msdt", "nntp", "res", "search", "search-ms", "shell",
    "vbscript", "view-source", "vnd.ms.radio",
];

pub fn scheme(uri: &str) -> Option<String> {
    let s = uri.split_once(':')?.0.to_ascii_lowercase();
    let valid = s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"+-.".contains(&c));
    (valid && s.len() > 1 && !DENIED.contains(&s.as_str())).then_some(s)
}

fn assoc(scheme: &str, what: ASSOCSTR) -> Option<String> {
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let res = unsafe {
        AssocQueryStringW(ASSOCF_IS_PROTOCOL, what, &HSTRING::from(scheme), None, Some(PWSTR(buf.as_mut_ptr())), &mut len)
    };
    let name = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1).min(buf.len())]);
    (res.is_ok() && !name.trim().is_empty()).then(|| name.trim().to_string())
}

pub fn app_name(scheme: &str) -> Option<String> {
    let chooser = assoc(scheme, ASSOCSTR_EXECUTABLE).is_some_and(|p| p.to_ascii_lowercase().ends_with("openwith.exe"));
    if let Some(name) = assoc(scheme, ASSOCSTR_FRIENDLYAPPNAME).filter(|_| !chooser) {
        return Some(name);
    }
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT).open_subkey(scheme).ok()?;
    key.get_raw_value("URL Protocol").ok().map(|_| if scheme == "mailto" { "Почта".into() } else { scheme.to_string() })
}

fn escape(uri: &str) -> String {
    uri.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '"' => "%22".into(),
            ' ' => "%20".into(),
            '`' => "%60".into(),
            c => c.to_string(),
        })
        .collect()
}

pub fn open(uri: &str) {
    if scheme(uri).is_none() {
        return;
    }
    let uri = HSTRING::from(escape(uri));
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC,
            lpVerb: windows_core::w!("open"),
            lpFile: PCWSTR(uri.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let _ = ShellExecuteExW(&mut info);
    });
}

fn path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("apps.json")
}

fn load(app: &AppHandle) -> HashSet<String> {
    std::fs::read(path(app)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn allowed(app: &AppHandle, key: &str) -> bool {
    load(app).contains(key)
}

pub fn allow(app: &AppHandle, key: String) {
    let mut set = load(app);
    set.insert(key);
    let _ = std::fs::create_dir_all(crate::data_dir(app));
    let _ = std::fs::write(path(app), serde_json::to_vec(&set).unwrap_or_default());
}

pub fn forget(app: &AppHandle) {
    let _ = std::fs::remove_file(path(app));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemes() {
        assert_eq!(scheme("tg://resolve?domain=x").as_deref(), Some("tg"));
        assert_eq!(scheme("MAILTO:a@b.c").as_deref(), Some("mailto"));
        for bad in ["file:///c:/x.exe", "javascript:1", "search-ms:q", "C:\\x", "1a:b", "nothing", "a b:c"] {
            assert_eq!(scheme(bad), None, "{bad}");
        }
        assert_eq!(escape("tg://a\" b`"), "tg://a%22%20b%60");
    }
}
