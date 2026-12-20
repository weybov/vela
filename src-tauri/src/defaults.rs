use tauri::Url;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const APP: &str = if cfg!(debug_assertions) { "VelaDev" } else { "Vela" };
const SCHEMES: &[&str] = &["http", "https", "mailto"];
const FILES: &[&str] = &[".htm", ".html", ".shtml", ".xhtml", ".svg", ".webp", ".pdf"];

fn url_id() -> String {
    format!("{APP}URL")
}

fn file_id() -> String {
    format!("{APP}HTML")
}

fn prog_id(root: &RegKey, id: &str, title: &str, exe: &str, url: bool) -> std::io::Result<()> {
    let (key, _) = root.create_subkey(format!(r"Software\Classes\{id}"))?;
    key.set_value("", &title)?;
    key.set_value("FriendlyTypeName", &title)?;
    if url {
        key.set_value("URL Protocol", &"")?;
    }
    key.create_subkey("DefaultIcon")?.0.set_value("", &format!("{exe},0"))?;
    key.create_subkey(r"shell\open\command")?.0.set_value("", &format!("\"{exe}\" \"%1\""))?;
    let (app, _) = key.create_subkey("Application")?;
    app.set_value("ApplicationName", &"Vela")?;
    app.set_value("ApplicationIcon", &format!("{exe},0"))?;
    Ok(())
}

pub fn register() -> std::io::Result<()> {
    let exe = std::env::current_exe()?.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let root = RegKey::predef(HKEY_CURRENT_USER);
    prog_id(&root, &url_id(), "Ссылка Vela", &exe, true)?;
    prog_id(&root, &file_id(), "Документ Vela", &exe, false)?;

    let client = format!(r"Software\Clients\StartMenuInternet\{APP}");
    let (key, _) = root.create_subkey(&client)?;
    key.set_value("", &"Vela")?;
    key.create_subkey("DefaultIcon")?.0.set_value("", &format!("{exe},0"))?;
    key.create_subkey(r"shell\open\command")?.0.set_value("", &format!("\"{exe}\""))?;
    let (cap, _) = key.create_subkey("Capabilities")?;
    cap.set_value("ApplicationName", &"Vela")?;
    cap.set_value("ApplicationIcon", &format!("{exe},0"))?;
    cap.set_value("ApplicationDescription", &"Vela — быстрый и лёгкий браузер")?;
    cap.create_subkey("StartMenu")?.0.set_value("StartMenuInternet", &APP)?;
    let (urls, _) = cap.create_subkey("URLAssociations")?;
    for s in SCHEMES {
        urls.set_value(s, &url_id())?;
    }
    let (files, _) = cap.create_subkey("FileAssociations")?;
    for f in FILES {
        files.set_value(f, &file_id())?;
        root.create_subkey(format!(r"Software\Classes\{f}\OpenWithProgids"))?.0.set_value(file_id(), &"")?;
    }
    root.create_subkey(r"Software\RegisteredApplications")?
        .0
        .set_value(APP, &format!(r"{client}\Capabilities"))?;
    notify();
    Ok(())
}

fn notify() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

pub fn refresh() {
    let root = RegKey::predef(HKEY_CURRENT_USER);
    if root.open_subkey(format!(r"Software\Clients\StartMenuInternet\{APP}")).is_ok() {
        let _ = register();
    }
}

pub fn open_settings() {
    let uri = format!("ms-settings:defaultapps?registeredAppUser={APP}");
    let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &uri]).spawn();
}

fn choice(path: &str) -> String {
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let read = |sub: &str| {
        root.open_subkey(format!(r"{path}\{sub}")).and_then(|k| k.get_value::<String, _>("ProgId")).ok()
    };
    read(r"UserChoiceLatest\ProgId").or_else(|| read("UserChoice")).unwrap_or_default()
}

#[derive(serde::Serialize)]
pub struct Status {
    pub web: bool,
    pub mail: bool,
    pub html: bool,
    pub pdf: bool,
}

pub fn status() -> Status {
    let url = |s: &str| {
        choice(&format!(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{s}")) == url_id()
    };
    let file = |e: &str| {
        choice(&format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{e}")) == file_id()
    };
    Status { web: url("http") && url("https"), mail: url("mailto"), html: file(".html"), pdf: file(".pdf") }
}

pub fn from_args(args: impl Iterator<Item = String>) -> Vec<String> {
    args.filter(|a| !a.starts_with('-'))
        .filter_map(|a| {
            let path = std::path::Path::new(&a);
            if path.is_file() {
                return std::path::absolute(path).ok().and_then(|p| Url::from_file_path(p).ok());
            }
            Url::parse(&a).ok().filter(allowed)
        })
        .map(|u| u.to_string())
        .collect()
}

pub fn allowed(u: &Url) -> bool {
    matches!(u.scheme(), "http" | "https" | "file" | "mailto")
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn target(raw: &str, mail: &str) -> Option<Url> {
    let u = Url::parse(raw).ok().filter(allowed)?;
    if u.scheme() != "mailto" {
        return Some(u);
    }
    let (mut to, mut cc, mut bcc, mut subject, mut body) =
        (decode(u.path()), String::new(), String::new(), String::new(), String::new());
    for pair in u.query().unwrap_or("").split('&') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let v = decode(v);
        match k.to_ascii_lowercase().as_str() {
            "to" if to.is_empty() => to = v,
            "to" => to = format!("{to},{v}"),
            "cc" => cc = v,
            "bcc" => bcc = v,
            "subject" => subject = v,
            "body" => body = v,
            _ => {}
        }
    }
    let service = match mail {
        "gmail" | "outlook" => None,
        "mailru" => Some("https://e.mail.ru/cgi-bin/sentmsg"),
        _ => Some("https://mail.yandex.ru/compose"),
    };
    if let Some(base) = service {
        return Url::parse_with_params(base, [("mailto", raw)]).ok();
    }
    let (base, fixed, keys): (&str, &[(&str, &str)], [&str; 5]) = match mail {
        "gmail" => ("https://mail.google.com/mail/", &[("view", "cm"), ("fs", "1")], ["to", "cc", "bcc", "su", "body"]),
        _ => ("https://outlook.live.com/mail/0/deeplink/compose", &[], ["to", "cc", "bcc", "subject", "body"]),
    };
    let mut out = Url::parse(base).ok()?;
    {
        let mut q = out.query_pairs_mut();
        for (k, v) in fixed {
            q.append_pair(k, v);
        }
        for (k, v) in keys.iter().zip([to, cc, bcc, subject, body]) {
            if !v.is_empty() {
                q.append_pair(k, &v);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailto_becomes_compose_page() {
        let u = target("mailto:a%40b.ru?subject=%D0%9F%D1%80%D0%B8%D0%B2%D0%B5%D1%82%20%26%20x&body=1%2B1", "gmail").unwrap();
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(u.host_str(), Some("mail.google.com"));
        assert_eq!(q["to"], "a@b.ru");
        assert_eq!(q["su"], "Привет & x");
        assert_eq!(q["body"], "1+1");
    }

    #[test]
    fn args_keep_only_safe_urls() {
        let args = ["--flag", "https://ya.ru/x", "javascript:alert(1)", "vela://settings", "ms-settings:x", "mailto:a@b.ru"];
        let got = from_args(args.iter().map(|s| s.to_string()));
        assert_eq!(got, ["https://ya.ru/x", "mailto:a@b.ru"]);
    }
}
