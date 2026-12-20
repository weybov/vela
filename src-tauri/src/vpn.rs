use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::Url;

static PROXY_PORT: OnceLock<u16> = OnceLock::new();
static UPSTREAM: AtomicU16 = AtomicU16::new(0);
static CONN_ID: AtomicU64 = AtomicU64::new(0);
static UP: AtomicU64 = AtomicU64::new(0);
static DOWN: AtomicU64 = AtomicU64::new(0);
static CONNS: OnceLock<Mutex<HashMap<u64, TcpStream>>> = OnceLock::new();
static CORE: Mutex<Option<Child>> = Mutex::new(None);

fn conns() -> &'static Mutex<HashMap<u64, TcpStream>> {
    CONNS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn start_proxy() -> u16 {
    *PROXY_PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("proxy bind");
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = handle(stream);
                });
            }
        });
        port
    })
}

fn close_all() {
    let mut map = conns().lock().unwrap();
    for (_, s) in map.drain() {
        let _ = s.shutdown(Shutdown::Both);
    }
}

fn read_head(s: &mut TcpStream) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    loop {
        let n = s.read(&mut chunk)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = buf.split_off(p + 4);
            return Ok((buf, rest));
        }
        if buf.len() > 64 * 1024 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
    }
}

fn handle(mut client: TcpStream) -> std::io::Result<()> {
    let _ = client.set_nodelay(true);
    let (head, rest) = read_head(&mut client)?;
    let text = String::from_utf8_lossy(&head).to_string();
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();

    let (host, port, request) = if method.eq_ignore_ascii_case("CONNECT") {
        let (h, p) = split_host_port(&target, 443);
        (h, p, None)
    } else {
        let Ok(u) = Url::parse(&target) else {
            client.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n")?;
            return Ok(());
        };
        let host = u.host_str().unwrap_or("").trim_matches(|c| c == '[' || c == ']').to_string();
        let port = u.port_or_known_default().unwrap_or(80);
        let path = match u.query() {
            Some(q) => format!("{}?{}", u.path(), q),
            None => u.path().to_string(),
        };
        let mut out = format!("{method} {path} {version}\r\n");
        for l in lines {
            if l.is_empty() {
                continue;
            }
            let lower = l.to_ascii_lowercase();
            if lower.starts_with("proxy-connection:") || lower.starts_with("connection:") || lower.starts_with("keep-alive:") {
                continue;
            }
            out.push_str(l);
            out.push_str("\r\n");
        }
        out.push_str("Connection: close\r\n\r\n");
        (host, port, Some(out))
    };

    let mut upstream = match dial(&host, port) {
        Ok(s) => s,
        Err(_) => {
            client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")?;
            return Ok(());
        }
    };
    match request {
        None => client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?,
        Some(r) => upstream.write_all(r.as_bytes())?,
    }
    if !rest.is_empty() {
        upstream.write_all(&rest)?;
    }

    let id = CONN_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(c) = client.try_clone() {
        conns().lock().unwrap().insert(id, c);
    }
    let tunnel = UPSTREAM.load(Ordering::Relaxed) != 0;
    let (mut c2, mut u2) = (client.try_clone()?, upstream.try_clone()?);
    let t = std::thread::spawn(move || {
        let _ = pump(&mut c2, &mut u2, tunnel.then_some(&UP));
        let _ = u2.shutdown(Shutdown::Write);
    });
    let _ = pump(&mut upstream, &mut client, tunnel.then_some(&DOWN));
    let _ = client.shutdown(Shutdown::Both);
    let _ = t.join();
    conns().lock().unwrap().remove(&id);
    Ok(())
}

fn pump(from: &mut TcpStream, to: &mut TcpStream, count: Option<&AtomicU64>) -> std::io::Result<()> {
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        to.write_all(&buf[..n])?;
        if let Some(c) = count {
            c.fetch_add(n as u64, Ordering::Relaxed);
        }
    }
}

fn split_host_port(s: &str, default: u16) -> (String, u16) {
    if let Some(rest) = s.strip_prefix('[') {
        if let Some((h, p)) = rest.split_once(']') {
            return (h.to_string(), p.trim_start_matches(':').parse().unwrap_or(default));
        }
    }
    match s.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse().unwrap_or(default)),
        _ => (s.to_string(), default),
    }
}

fn connect_direct(host: &str, port: u16, timeout: Duration) -> std::io::Result<TcpStream> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs()?.collect();
    let mut last = std::io::Error::from(std::io::ErrorKind::NotFound);
    for a in addrs {
        match TcpStream::connect_timeout(&a, timeout) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn dial(host: &str, port: u16) -> std::io::Result<TcpStream> {
    match UPSTREAM.load(Ordering::Relaxed) {
        0 => connect_direct(host, port, Duration::from_secs(10)),
        socks => socks_connect(socks, host, port, Duration::from_secs(15)),
    }
}

fn socks_connect(socks: u16, host: &str, port: u16, timeout: Duration) -> std::io::Result<TcpStream> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], socks)), timeout)?;
    let _ = s.set_nodelay(true);
    s.set_read_timeout(Some(timeout))?;
    s.write_all(&[5, 1, 0])?;
    let mut r = [0u8; 2];
    s.read_exact(&mut r)?;
    if r != [5, 0] {
        return Err(std::io::ErrorKind::ConnectionRefused.into());
    }
    let h = host.as_bytes();
    if h.len() > 255 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut req = vec![5, 1, 0, 3, h.len() as u8];
    req.extend_from_slice(h);
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req)?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head)?;
    if head[1] != 0 {
        return Err(std::io::ErrorKind::ConnectionRefused.into());
    }
    let skip = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut l = [0u8; 1];
            s.read_exact(&mut l)?;
            l[0] as usize + 2
        }
        _ => return Err(std::io::ErrorKind::InvalidData.into()),
    };
    let mut tail = vec![0u8; skip];
    s.read_exact(&mut tail)?;
    s.set_read_timeout(None)?;
    Ok(s)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub name: String,
    pub uri: String,
    pub host: String,
    pub port: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub title: String,
    pub servers: Vec<Server>,
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: u64,
}

fn b64(s: &str) -> Option<Vec<u8>> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let e = &base64::engine::general_purpose::STANDARD;
    let u = &base64::engine::general_purpose::URL_SAFE;
    let en = &base64::engine::general_purpose::STANDARD_NO_PAD;
    let un = &base64::engine::general_purpose::URL_SAFE_NO_PAD;
    e.decode(&clean).or_else(|_| u.decode(&clean)).or_else(|_| en.decode(&clean)).or_else(|_| un.decode(&clean)).ok()
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("x"), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_vless(uri: &str) -> Option<(Server, Value)> {
    let u = Url::parse(uri.trim()).ok()?;
    if u.scheme() != "vless" {
        return None;
    }
    let uuid = pct_decode(u.username());
    let host = u.host_str()?.trim_matches(|c| c == '[' || c == ']').to_string();
    let port = u.port()?;
    let q: HashMap<String, String> = u.query_pairs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let get = |k: &str| q.get(k).cloned().unwrap_or_default();
    let name = u.fragment().map(pct_decode).filter(|s| !s.is_empty()).unwrap_or_else(|| host.clone());

    let mut out = json!({
        "type": "vless", "tag": "proxy", "server": host, "server_port": port, "uuid": uuid,
        "packet_encoding": "xudp",
    });
    let flow = get("flow");
    if !flow.is_empty() {
        out["flow"] = json!(flow);
    }
    let security = get("security");
    if security == "tls" || security == "reality" {
        let sni = if get("sni").is_empty() { get("host") } else { get("sni") };
        let mut tls = json!({
            "enabled": true,
            "server_name": if sni.is_empty() { host.clone() } else { sni },
            "utls": { "enabled": true, "fingerprint": if get("fp").is_empty() { "chrome".to_string() } else { get("fp") } },
        });
        let alpn = get("alpn");
        if !alpn.is_empty() {
            tls["alpn"] = json!(alpn.split(',').collect::<Vec<_>>());
        }
        if get("allowInsecure") == "1" || get("insecure") == "1" {
            tls["insecure"] = json!(true);
        }
        if security == "reality" {
            tls["reality"] = json!({ "enabled": true, "public_key": get("pbk"), "short_id": get("sid") });
        }
        out["tls"] = tls;
    }
    match get("type").as_str() {
        "ws" => {
            let mut t = json!({ "type": "ws", "path": if get("path").is_empty() { "/".into() } else { get("path") } });
            if !get("host").is_empty() {
                t["headers"] = json!({ "Host": get("host") });
            }
            out["transport"] = t;
        }
        "grpc" => out["transport"] = json!({ "type": "grpc", "service_name": get("serviceName") }),
        "httpupgrade" => {
            out["transport"] = json!({ "type": "httpupgrade", "path": get("path"), "host": get("host") })
        }
        "http" | "h2" => out["transport"] = json!({ "type": "http", "path": get("path"), "host": [get("host")] }),
        "" | "tcp" | "raw" => {}
        _ => return None,
    }
    Some((Server { name, uri: uri.trim().to_string(), host, port }, out))
}

const SUB_HOST: &str = "sub.wawe.plus";

fn agent(tunnel: bool) -> ureq::Agent {
    let mut b = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15)));
    if tunnel {
        b = b.proxy(ureq::Proxy::new(&format!("http://127.0.0.1:{}", start_proxy())).ok());
    }
    b.build().into()
}

fn sub_url(raw: &str) -> Result<Url, String> {
    let raw = raw.trim();
    let full = if raw.contains("://") { raw.to_string() } else { format!("https://{raw}") };
    let u = Url::parse(&full).map_err(|_| "Неверная ссылка подписки".to_string())?;
    if u.scheme() != "https" || u.host_str() != Some(SUB_HOST) || u.port().is_some() {
        return Err(format!("Подходит только подписка WAWE VPN — ссылка вида https://{SUB_HOST}/…"));
    }
    if u.path().trim_matches('/').is_empty() {
        return Err("В ссылке нет кода подписки — скопируйте её целиком".into());
    }
    Ok(u)
}

pub fn fetch(url: &str) -> Result<Subscription, String> {
    let u = sub_url(url)?;
    let get = |tunnel: bool| agent(tunnel).get(u.as_str()).header("User-Agent", "v2rayN/7.10").call();
    let first = get(false);
    let res = match first {
        Err(ureq::Error::StatusCode(_)) | Ok(_) => first,
        Err(_) if is_on() => get(true),
        Err(_) => first,
    };
    let mut resp = res.map_err(|e| match e {
            ureq::Error::StatusCode(404) => "Подписка не найдена — проверьте ссылку".to_string(),
            ureq::Error::StatusCode(c) => format!("Сервер подписки ответил ошибкой {c}"),
            _ => "Не удалось загрузить подписку — проверьте интернет".to_string(),
        })?;
    let header = |k: &str| resp.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let info = header("subscription-userinfo");
    let mut title = header("profile-title");
    if let Some(t) = title.strip_prefix("base64:") {
        title = b64(t).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    }
    let mut vals: HashMap<String, u64> = HashMap::new();
    for part in info.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            vals.insert(k.trim().to_string(), v.trim().parse::<f64>().unwrap_or(0.0) as u64);
        }
    }
    let body = resp
        .body_mut()
        .with_config()
        .limit(5 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| "Не удалось прочитать подписку".to_string())?;
    let text = if body.contains("://") {
        body
    } else {
        b64(&body).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default()
    };
    let servers: Vec<Server> = text.lines().filter_map(|l| parse_vless(l).map(|(s, _)| s)).collect();
    if servers.is_empty() {
        return Err("В подписке нет серверов VLESS".into());
    }
    Ok(Subscription {
        title,
        servers,
        upload: *vals.get("upload").unwrap_or(&0),
        download: *vals.get("download").unwrap_or(&0),
        total: *vals.get("total").unwrap_or(&0),
        expire: *vals.get("expire").unwrap_or(&0),
    })
}

pub fn ping(targets: Vec<(String, u16)>) -> Vec<Option<u32>> {
    let handles: Vec<_> = targets
        .into_iter()
        .map(|(h, p)| {
            std::thread::spawn(move || {
                let t = Instant::now();
                connect_direct(&h, p, Duration::from_secs(3)).ok().map(|_| t.elapsed().as_millis() as u32)
            })
        })
        .collect();
    handles.into_iter().map(|h| h.join().ok().flatten()).collect()
}

fn core_path() -> Option<std::path::PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    ["sing-box.exe", "sing-box-x86_64-pc-windows-msvc.exe"].iter().map(|n| dir.join(n)).find(|p| p.exists())
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).unwrap_or(10808)
}

pub fn connect(uri: &str, dir: &std::path::Path) -> Result<u32, String> {
    let (_, outbound) = parse_vless(uri).ok_or("Этот сервер не поддерживается")?;
    stop();
    let exe = core_path().ok_or("Не найден модуль VPN (sing-box.exe)")?;
    let socks = free_port();
    let cfg = json!({
        "log": { "level": "warn", "timestamp": false },
        "inbounds": [{ "type": "socks", "tag": "in", "listen": "127.0.0.1", "listen_port": socks }],
        "outbounds": [outbound],
        "route": { "final": "proxy" }
    });
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let cfg_path = dir.join("vpn.json");
    let log_path = dir.join("vpn.log");
    std::fs::write(&cfg_path, serde_json::to_vec_pretty(&cfg).unwrap()).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;

    let mut cmd = Command::new(exe);
    cmd.arg("run").arg("-c").arg(&cfg_path).arg("--disable-color")
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Не удалось запустить VPN: {e}"))?;
    #[cfg(windows)]
    crate::native::kill_with_app(&child);

    let started = Instant::now();
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            let tail = std::fs::read_to_string(&log_path).unwrap_or_default();
            let line = tail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
            return Err(format!("VPN не запустился: {line}"));
        }
        if TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], socks)), Duration::from_millis(200)).is_ok() {
            break;
        }
        if started.elapsed() > Duration::from_secs(6) {
            let _ = child.kill();
            return Err("VPN не запустился вовремя".into());
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    *CORE.lock().unwrap() = Some(child);

    let t = Instant::now();
    let ok = (|| -> std::io::Result<bool> {
        let mut s = socks_connect(socks, "www.gstatic.com", 80, Duration::from_secs(10))?;
        s.set_read_timeout(Some(Duration::from_secs(10)))?;
        s.write_all(b"GET /generate_204 HTTP/1.1\r\nHost: www.gstatic.com\r\nConnection: close\r\n\r\n")?;
        let mut buf = [0u8; 64];
        let n = s.read(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf[..n]).contains(" 204"))
    })()
    .unwrap_or(false);
    if !ok {
        stop();
        return Err("Сервер не отвечает — попробуйте другой".into());
    }
    let latency = t.elapsed().as_millis() as u32;
    UP.store(0, Ordering::Relaxed);
    DOWN.store(0, Ordering::Relaxed);
    UPSTREAM.store(socks, Ordering::Relaxed);
    close_all();
    Ok(latency)
}

pub fn stop() {
    let was = UPSTREAM.swap(0, Ordering::Relaxed) != 0;
    if let Some(mut c) = CORE.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    if was {
        close_all();
    }
}

pub fn traffic() -> (u64, u64) {
    (UP.load(Ordering::Relaxed), DOWN.load(Ordering::Relaxed))
}

pub fn is_on() -> bool {
    UPSTREAM.load(Ordering::Relaxed) != 0
}

pub fn core_alive() -> bool {
    match CORE.lock().unwrap().as_mut() {
        Some(c) => matches!(c.try_wait(), Ok(None)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::sub_url;

    #[test]
    fn only_wawe_subscriptions() {
        assert!(sub_url("https://sub.wawe.plus/AbC").is_ok());
        assert!(sub_url(" sub.wawe.plus/AbC ").is_ok());
        for bad in [
            "http://sub.wawe.plus/AbC", "https://sub.wawe.plus/", "https://sub.wawe.plus.evil.ru/AbC",
            "https://evil.ru/sub.wawe.plus/AbC", "https://sub.wawe.plus@evil.ru/AbC", "https://wawe.plus/AbC",
            "https://sub.wawe.plus:8443/AbC", "vless://x@sub.wawe.plus:443",
        ] {
            assert!(sub_url(bad).is_err(), "{bad}");
        }
    }
}
