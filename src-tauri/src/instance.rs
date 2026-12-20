use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

static RELEASED: AtomicBool = AtomicBool::new(false);
static PIPE: OnceLock<isize> = OnceLock::new();
const LIMIT: usize = 64 * 1024;

fn name() -> String {
    use sha2::{Digest, Sha256};
    let key = format!(
        "{}|{}|{}",
        std::env::var("USERPROFILE").unwrap_or_default(),
        std::env::var("WEBVIEW2_USER_DATA_FOLDER").unwrap_or_default(),
        cfg!(debug_assertions)
    );
    let hash: String = Sha256::digest(key.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!(r"\\.\pipe\vela-browser-{hash}")
}

fn hand_over(urls: &[String]) -> bool {
    let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open(name()) else { return false };
    unsafe {
        let _ = AllowSetForegroundWindow(u32::MAX);
    }
    let Ok(mut data) = serde_json::to_vec(urls) else { return false };
    data.push(b'\n');
    if f.write_all(&data).is_err() {
        return false;
    }
    let mut ack = [0u8; 1];
    matches!(f.read(&mut ack), Ok(1)) && ack[0] == b'1'
}

pub fn claim(urls: &[String]) -> bool {
    for _ in 0..30 {
        if hand_over(urls) {
            return false;
        }
        let h = unsafe {
            CreateNamedPipeW(
                &windows_core::HSTRING::from(name()),
                FILE_FLAGS_AND_ATTRIBUTES(PIPE_ACCESS_DUPLEX.0 | FILE_FLAG_FIRST_PIPE_INSTANCE.0),
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                4096,
                LIMIT as u32,
                0,
                None,
            )
        };
        if h != INVALID_HANDLE_VALUE {
            let _ = PIPE.set(h.0 as isize);
            return true;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    true
}

pub fn serve(on_open: impl Fn(Vec<String>) + Send + 'static) {
    let Some(raw) = PIPE.get().copied() else { return };
    std::thread::spawn(move || {
        let mut pipe = unsafe { std::fs::File::from_raw_handle(raw as _) };
        let h = HANDLE(pipe.as_raw_handle());
        loop {
            if let Err(e) = unsafe { ConnectNamedPipe(h, None) } {
                if e.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                    std::thread::sleep(Duration::from_millis(200));
                    unsafe { let _ = DisconnectNamedPipe(h); }
                    continue;
                }
            }
            if RELEASED.load(Ordering::Relaxed) {
                return;
            }
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if buf.ends_with(b"\n") || buf.len() > LIMIT {
                    break;
                }
            }
            if let Ok(urls) = serde_json::from_slice::<Vec<String>>(&buf) {
                let _ = pipe.write_all(b"1");
                let _ = pipe.sync_all();
                on_open(urls);
            }
            unsafe { let _ = DisconnectNamedPipe(h); }
        }
    });
}

pub fn release() {
    RELEASED.store(true, Ordering::Relaxed);
}
