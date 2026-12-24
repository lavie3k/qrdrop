//! Host the embedded QRDrop receiver page on localhost and expose it with a free
//! Cloudflare Quick Tunnel (`https://<random>.trycloudflare.com`).
//!
//! The file itself never travels over HTTP: the phone opens the hosted receiver page
//! (HTTPS is required for camera access on phones) and then scans the QR frame stream.
//! Only the static receiver HTML is served; no upload endpoint and no file data.

use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TUNNEL_TIMEOUT: Duration = Duration::from_secs(90);
const CLOUDFLARED_MIN_BYTES: u64 = 1_000_000;
const MAX_CONNS: usize = 32;
const MAX_REQUEST_BYTES: usize = 8 * 1024;

/// UI-facing status of the web receiver host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostStatus {
    Stopped,
    /// Binding the loopback server (very brief).
    StartingLocal { local_url: String },
    /// Downloading the official cloudflared binary because it was not found locally.
    Downloading { local_url: String },
    /// cloudflared is running and its public URL has not been printed yet.
    StartingTunnel { local_url: String },
    /// Public HTTPS page is live.
    Running { local_url: String, public_url: String },
    /// Failed to download or start cloudflared; the local server may still be alive.
    Error {
        local_url: Option<String>,
        message: String,
    },
}

impl HostStatus {
    pub fn local_url(&self) -> Option<&str> {
        match self {
            HostStatus::StartingLocal { local_url }
            | HostStatus::Downloading { local_url }
            | HostStatus::StartingTunnel { local_url } => Some(local_url),
            HostStatus::Running { local_url, .. } => Some(local_url),
            HostStatus::Error { local_url, .. } => local_url.as_deref(),
            HostStatus::Stopped => None,
        }
    }

    pub fn public_url(&self) -> Option<&str> {
        match self {
            HostStatus::Running { public_url, .. } => Some(public_url),
            _ => None,
        }
    }

    /// Transitional or running states (a stop/retry button makes sense).
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            HostStatus::StartingLocal { .. }
                | HostStatus::Downloading { .. }
                | HostStatus::StartingTunnel { .. }
                | HostStatus::Running { .. }
        )
    }

    /// States while cloudflared is being fetched or connected.
    pub fn is_working(&self) -> bool {
        matches!(
            self,
            HostStatus::StartingLocal { .. }
                | HostStatus::Downloading { .. }
                | HostStatus::StartingTunnel { .. }
        )
    }
}

struct Inner {
    status: Mutex<HostStatus>,
    stop: AtomicBool,
    child: Mutex<Option<Child>>,
}

/// Owns the local HTTP server and the cloudflared child process.
pub struct HostController {
    inner: Arc<Inner>,
}

impl Default for HostController {
    fn default() -> Self {
        Self::new()
    }
}

impl HostController {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                status: Mutex::new(HostStatus::Stopped),
                stop: AtomicBool::new(false),
                child: Mutex::new(None),
            }),
        }
    }

    pub fn status(&self) -> HostStatus {
        self.inner
            .status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(HostStatus::Stopped)
    }

    /// Start the local receiver server and a free Cloudflare Quick Tunnel.
    /// Safe to call after Stop: a fresh local port is chosen.
    pub fn start(&mut self, html: &'static [u8]) {
        self.stop();
        let inner = Arc::new(Inner {
            status: Mutex::new(HostStatus::StartingLocal {
                local_url: String::new(),
            }),
            stop: AtomicBool::new(false),
            child: Mutex::new(None),
        });
        self.inner = Arc::clone(&inner);
        thread::spawn(move || run_host(html, inner));
    }

    /// Stop both cloudflared and the local server. Non-blocking.
    pub fn stop(&mut self) {
        self.inner.stop.store(true, Ordering::SeqCst);
        if let Ok(mut slot) = self.inner.child.lock() {
            if let Some(mut child) = slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if let Ok(mut s) = self.inner.status.lock() {
            *s = HostStatus::Stopped;
        }
    }
}

impl Drop for HostController {
    fn drop(&mut self) {
        self.stop();
    }
}

fn set_if_running(inner: &Inner, value: HostStatus) {
    if !inner.stop.load(Ordering::SeqCst) {
        if let Ok(mut s) = inner.status.lock() {
            *s = value;
        }
    }
}

fn run_host(html: &'static [u8], inner: Arc<Inner>) {
    let listener = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(l) => l,
        Err(e) => {
            set_if_running(
                &inner,
                HostStatus::Error {
                    local_url: None,
                    message: format!("Không mở được cổng cục bộ: {e}"),
                },
            );
            return;
        }
    };
    let port = match listener.local_addr() {
        Ok(a) => a.port(),
        Err(e) => {
            set_if_running(
                &inner,
                HostStatus::Error {
                    local_url: None,
                    message: e.to_string(),
                },
            );
            return;
        }
    };
    let local_url = format!("http://127.0.0.1:{port}");
    set_if_running(
        &inner,
        HostStatus::StartingLocal {
            local_url: local_url.clone(),
        },
    );
    let server_stop = Arc::new(AtomicBool::new(false));
    spawn_local_server(listener, html, Arc::clone(&server_stop));
    // Tie the server stop flag to the controller's stop flag.
    {
        let controller_stop = Arc::clone(&inner);
        thread::spawn(move || {
            while !controller_stop.stop.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(50));
            }
            server_stop.store(true, Ordering::SeqCst);
        });
    }

    let bin = match find_cloudflared() {
        Some(path) => path,
        None => {
            set_if_running(
                &inner,
                HostStatus::Downloading {
                    local_url: local_url.clone(),
                },
            );
            match download_cloudflared(&inner.stop) {
                Ok(path) => path,
                Err(e) => {
                    if !inner.stop.load(Ordering::SeqCst) {
                        set_if_running(
                            &inner,
                            HostStatus::Error {
                                local_url: Some(local_url),
                                message: e,
                            },
                        );
                    }
                    return;
                }
            }
        }
    };
    if inner.stop.load(Ordering::SeqCst) {
        return;
    }
    set_if_running(
        &inner,
        HostStatus::StartingTunnel {
            local_url: local_url.clone(),
        },
    );

    let mut cmd = Command::new(&bin);
    cmd.arg("tunnel")
        .arg("--url")
        .arg(&local_url)
        .arg("--no-autoupdate")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            set_if_running(
                &inner,
                HostStatus::Error {
                    local_url: Some(local_url),
                    message: format!(
                        "Không chạy được cloudflared ({}): {e}. Hãy cài cloudflared hoặc đặt biến QRDROP_CLOUDFLARED.",
                        bin.display()
                    ),
                },
            );
            return;
        }
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    if let Ok(mut slot) = inner.child.lock() {
        *slot = Some(child);
    }
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(out) = stdout {
        spawn_pipe_reader(out, tx.clone());
    }
    if let Some(err) = stderr {
        spawn_pipe_reader(err, tx);
    }

    let started = Instant::now();
    let mut public_url = false;
    let mut tail: VecDeque<String> = VecDeque::new();
    loop {
        if inner.stop.load(Ordering::SeqCst) {
            break;
        }
        while let Ok(line) = rx.try_recv() {
            if !public_url {
                if let Some(url) = extract_tunnel_url(&line) {
                    public_url = true;
                    set_if_running(
                        &inner,
                        HostStatus::Running {
                            local_url: local_url.clone(),
                            public_url: url,
                        },
                    );
                }
            }
            tail.push_back(line);
            while tail.len() > 8 {
                tail.pop_front();
            }
        }
        let exited = match inner.child.lock() {
            Ok(mut slot) => match slot.as_mut() {
                Some(c) => match c.try_wait() {
                    Ok(Some(status)) => Some(format!("cloudflared thoát ({status})")),
                    Ok(None) => None,
                    Err(e) => Some(format!("cloudflared lỗi: {e}")),
                },
                None => None,
            },
            Err(_) => None,
        };
        if let Some(detail) = exited {
            if !inner.stop.load(Ordering::SeqCst) {
                let last = tail
                    .iter()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .cloned()
                    .unwrap_or_default();
                let message = if last.is_empty() {
                    detail
                } else {
                    format!("{detail}: {}", truncate_chars(&last, 260))
                };
                set_if_running(
                    &inner,
                    HostStatus::Error {
                        local_url: Some(local_url.clone()),
                        message,
                    },
                );
            }
            break;
        }
        if !public_url && started.elapsed() > TUNNEL_TIMEOUT {
            let last = tail
                .iter()
                .rev()
                .find(|l| !l.trim().is_empty())
                .cloned()
                .unwrap_or_default();
            let message = if last.is_empty() {
                "Hết thời gian chờ Cloudflare Tunnel (90 giây). Kiểm tra Internet rồi thử lại.".to_string()
            } else {
                format!(
                    "Hết thời gian chờ Cloudflare Tunnel (90 giây): {}",
                    truncate_chars(&last, 240)
                )
            };
            set_if_running(
                &inner,
                HostStatus::Error {
                    local_url: Some(local_url.clone()),
                    message,
                },
            );
            break;
        }
        thread::sleep(Duration::from_millis(70));
    }
    if let Ok(mut slot) = inner.child.lock() {
        if let Some(mut c) = slot.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{head}…")
}

fn spawn_pipe_reader<R: Read + Send + 'static>(pipe: R, tx: mpsc::Sender<String>) {
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
}

fn spawn_local_server(listener: TcpListener, html: &'static [u8], stop: Arc<AtomicBool>) {
    let _ = listener.set_nonblocking(true);
    let active = Arc::new(AtomicUsize::new(0));
    thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let prev = active.fetch_add(1, Ordering::SeqCst);
                    if prev >= MAX_CONNS {
                        active.fetch_sub(1, Ordering::SeqCst);
                        let mut s = stream;
                        let _ = s.set_write_timeout(Some(Duration::from_millis(500)));
                        let _ = s.write_all(
                            b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                        continue;
                    }
                    let active2 = Arc::clone(&active);
                    thread::spawn(move || {
                        handle_connection(stream, html);
                        active2.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(8));
                }
                Err(_) => thread::sleep(Duration::from_millis(20)),
            }
        }
    });
}

fn handle_connection(mut stream: TcpStream, html: &'static [u8]) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; MAX_REQUEST_BYTES];
    let mut n = 0usize;
    loop {
        match stream.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => {
                n += k;
                if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") || n == buf.len() {
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(_) => break,
        }
    }
    if n == 0 {
        return;
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let first = req.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let path = target.split(['?', '#']).next().unwrap_or("/");

    let (status, content_type, body): (&str, &str, &[u8]) = if method != "GET" && method != "HEAD" {
        (
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Method not allowed\n",
        )
    } else {
        match path {
            "/" | "/index.html" | "/qrdrop-receiver.html" => {
                ("200 OK", "text/html; charset=utf-8", html)
            }
            "/healthz" => (
                "200 OK",
                "application/json",
                b"{\"ok\":true,\"service\":\"qrdrop-receiver\"}",
            ),
            "/favicon.ico" => ("204 No Content", "image/x-icon", b""),
            _ => ("404 Not Found", "text/plain; charset=utf-8", b"Not found\n"),
        }
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nPermissions-Policy: camera=(self)\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    if method != "HEAD" && !body.is_empty() {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

/// Extract the first `https://<name>.trycloudflare.com` URL from a cloudflared log line.
/// cloudflared prints the URL inside an ANSI-colored box on stderr.
pub fn extract_tunnel_url(line: &str) -> Option<String> {
    for (idx, _) in line.match_indices("https://") {
        let rest = &line[idx..];
        let end = rest
            .char_indices()
            .find(|(_, c)| {
                c.is_whitespace() || matches!(c, '|' | '"' | '\'' | '<' | '>' | '\x1b')
            })
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let candidate = rest[..end].trim_end_matches([',', '.', ';', ')', ']', '}']);
        if candidate
            .strip_prefix("https://")
            .map(|h| h.starts_with(|c: char| c.is_ascii_alphanumeric()) && h.contains(".trycloudflare.com"))
            .unwrap_or(false)
        {
            return Some(candidate.to_string());
        }
    }
    None
}

fn cloudflared_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["cloudflared.exe", "cloudflared"]
    } else {
        &["cloudflared"]
    }
}

fn local_bin_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("QRDrop").join("bin")
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("qrdrop")
            .join("bin")
    } else {
        std::env::temp_dir().join("qrdrop-bin")
    }
}

fn cached_cloudflared() -> PathBuf {
    local_bin_dir().join(cloudflared_names()[0])
}

/// Find cloudflared in this order: env override, beside QRDrop.exe, our download cache, PATH.
pub fn find_cloudflared() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("QRDROP_CLOUDFLARED") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in cloudflared_names() {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let cache = cached_cloudflared();
    if cache.is_file() {
        return Some(cache);
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in cloudflared_names() {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn download_url() -> Result<&'static str, String> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        return Ok("https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe");
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        return Ok("https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe");
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        return Ok("https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64");
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        return Ok("https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-arm64");
    }
    #[cfg(not(any(
        all(target_os = "windows", any(target_arch = "x86_64", target_arch = "aarch64")),
        all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))
    )))]
    {
        Err("Tự tải cloudflared chưa hỗ trợ nền tảng này. Hãy cài cloudflared hoặc đặt biến QRDROP_CLOUDFLARED.".to_string())
    }
}

fn run_download_command(cmd: &mut Command, stop: &AtomicBool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    loop {
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Đã hủy tải cloudflared.".to_string());
        }
        match child.try_wait() {
            Ok(Some(st)) if st.success() => return Ok(()),
            Ok(Some(st)) => return Err(format!("trình tải thoát với mã {st}")),
            Ok(None) => thread::sleep(Duration::from_millis(60)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn download_cloudflared(stop: &AtomicBool) -> Result<PathBuf, String> {
    let url = download_url()?;
    let dir = local_bin_dir();
    fs::create_dir_all(&dir).map_err(|e| {
        format!(
            "Không tạo được thư mục {}: {e}",
            dir.display()
        )
    })?;
    let dest = cached_cloudflared();
    let tmp = dest.with_extension("part");
    let _ = fs::remove_file(&tmp);

    let mut curl = Command::new("curl");
    curl.arg("-L")
        .arg("--fail")
        .arg("--silent")
        .arg("--show-error")
        .arg("--retry")
        .arg("2")
        .arg("--connect-timeout")
        .arg("20")
        .arg("-o")
        .arg(&tmp)
        .arg(url);
    let first = run_download_command(&mut curl, stop);
    let mut ok = first.is_ok();
    if !ok && cfg!(windows) {
        let _ = fs::remove_file(&tmp);
        let tmp_s = tmp.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "$ProgressPreference='SilentlyContinue'; $ErrorActionPreference='Stop'; Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{tmp_s}'"
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command"]).arg(ps);
        ok = run_download_command(&mut cmd, stop).is_ok();
    }
    if !ok {
        let _ = fs::remove_file(&tmp);
        let detail = first.err().unwrap_or_else(|| "không tải được".to_string());
        return Err(format!(
            "Không tải được cloudflared chính thức ({detail}). Cài cloudflared thủ công hoặc đặt biến QRDROP_CLOUDFLARED."
        ));
    }
    let len = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if len < CLOUDFLARED_MIN_BYTES {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "Tệp cloudflared tải về quá nhỏ ({len} B) — có thể mạng bị chặn. Kiểm tra Internet rồi thử lại."
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    }
    let _ = fs::remove_file(&dest);
    fs::rename(&tmp, &dest).map_err(|e| {
        format!(
            "Không lưu được cloudflared vào {}: {e}",
            dest.display()
        )
    })?;
    Ok(dest)
}

#[allow(dead_code)]
fn _is_executable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tunnel_url_from_cloudflared_log_lines() {
        let lines = [
            "INF |  Your quick Tunnel has been created! Visit it at (it may take some time to be reachable):  |",
            "INF |  https://brave-lion-seven.trycloudflare.com                                         |",
            "\x1b[32mINF\x1b[0m https://random-words-123.trycloudflare.com |",
            "https://api.trycloudflare.com/not-a-quick-tunnel/path",
            "https://example.com",
            "  https://fast-river-demo.trycloudflare.com,",
        ];
        assert_eq!(extract_tunnel_url(lines[0]), None);
        assert_eq!(
            extract_tunnel_url(lines[1]).as_deref(),
            Some("https://brave-lion-seven.trycloudflare.com")
        );
        assert_eq!(
            extract_tunnel_url(lines[2]).as_deref(),
            Some("https://random-words-123.trycloudflare.com")
        );
        assert_eq!(
            extract_tunnel_url(lines[3]).as_deref(),
            Some("https://api.trycloudflare.com/not-a-quick-tunnel/path")
        );
        assert_eq!(extract_tunnel_url(lines[4]), None);
        assert_eq!(
            extract_tunnel_url(lines[5]).as_deref(),
            Some("https://fast-river-demo.trycloudflare.com")
        );
    }

    #[test]
    fn local_server_serves_receiver_html_and_health() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let stop = Arc::new(AtomicBool::new(false));
        let html: &'static [u8] = b"<html><body>QRDrop Receiver test secviva.com</body></html>";
        spawn_local_server(listener, html, Arc::clone(&stop));

        let get = |path: &str| -> String {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                .unwrap();
            let mut out = Vec::new();
            s.read_to_end(&mut out).unwrap();
            String::from_utf8_lossy(&out).into_owned()
        };

        let root = get("/");
        assert!(root.starts_with("HTTP/1.1 200 OK"), "{root}");
        assert!(root.contains("Content-Type: text/html; charset=utf-8"));
        assert!(root.contains("QRDrop Receiver test secviva.com"));

        let query = get("/?foo=bar");
        assert!(query.starts_with("HTTP/1.1 200 OK"));

        let health = get("/healthz");
        assert!(health.starts_with("HTTP/1.1 200 OK"));
        assert!(health.contains("\"ok\":true"));

        let missing = get("/nope");
        assert!(missing.starts_with("HTTP/1.1 404 Not Found"));

        let favicon = get("/favicon.ico");
        assert!(favicon.starts_with("HTTP/1.1 204 No Content"));

        // POST is rejected.
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(s, "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        let post = String::from_utf8_lossy(&out);
        assert!(post.starts_with("HTTP/1.1 405 Method Not Allowed"), "{post}");

        stop.store(true, Ordering::SeqCst);
    }

    #[test]
    fn cached_binary_path_is_inside_our_bin_dir() {
        let p = cached_cloudflared();
        assert!(p.starts_with(local_bin_dir()));
        assert!(p.to_string_lossy().contains("cloudflared"));
    }
}
