//! Small formatting, randomness and OS helpers for the sender.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn fmt_bytes(n: u64) -> String {
    const KIB: f64 = 1024.0;
    let v = n as f64;
    if v >= KIB * KIB * KIB {
        format!("{:.2} GB", v / (KIB * KIB * KIB))
    } else if v >= KIB * KIB {
        format!("{:.1} MB", v / (KIB * KIB))
    } else if v >= KIB {
        format!("{:.0} KB", v / KIB)
    } else {
        format!("{n} B")
    }
}

pub fn fmt_kb_s(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.2} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB/s", bytes_per_sec / 1024.0)
    }
}

pub fn fmt_duration(secs: f64, english: bool) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "—".to_string();
    }
    if secs < 1.0 {
        return if english {
            "<1 s".to_string()
        } else {
            "dưới 1 giây".to_string()
        };
    }
    let total = secs.ceil() as u64;
    if total < 60 {
        if english {
            format!("~{total} s")
        } else {
            format!("~{total} giây")
        }
    } else if english {
        format!("~{} min {:02} s", total / 60, total % 60)
    } else {
        format!("~{} phút {:02} giây", total / 60, total % 60)
    }
}

/// Window/taskbar icon for the desktop app: the QRDrop mark on a dark rounded tile.
pub fn app_icon() -> eframe::egui::IconData {
    const N: usize = 64;
    const GRID: usize = 21;
    const SCALE: usize = 2;
    const OFF: usize = (N - GRID * SCALE) / 2;
    let bg = [11u8, 21, 27, 255];
    let white = [255u8, 255, 255, 255];
    let accent = [45u8, 212, 190, 255];
    let mut rgba = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            // Transparent rounded corners for a modern taskbar icon.
            let (dx, dy) = (
                (x as f32 + 0.5 - N as f32 / 2.0).abs(),
                (y as f32 + 0.5 - N as f32 / 2.0).abs(),
            );
            let half = N as f32 / 2.0;
            let corner = (dx - (half - 8.0)).max(0.0).powi(2) + (dy - (half - 8.0)).max(0.0).powi(2);
            let inside = corner <= 64.0;
            if inside {
                let p = 4 * (y * N + x);
                rgba[p..p + 4].copy_from_slice(&bg);
            }
        }
    }
    let mut put = |gx: usize, gy: usize, c: [u8; 4]| {
        if gx >= GRID || gy >= GRID {
            return;
        }
        for sy in 0..SCALE {
            for sx in 0..SCALE {
                let x = OFF + gx * SCALE + sx;
                let y = OFF + gy * SCALE + sy;
                if x < N && y < N {
                    let p = 4 * (y * N + x);
                    rgba[p..p + 4].copy_from_slice(&c);
                }
            }
        }
    };
    let finder = |put: &mut dyn FnMut(usize, usize, [u8; 4]), ox: usize, oy: usize| {
        for y in 0..7 {
            for x in 0..7 {
                let ring = x == 0 || x == 6 || y == 0 || y == 6;
                let core = (2..=4).contains(&x) && (2..=4).contains(&y);
                let c = if ring {
                    white
                } else if core {
                    accent
                } else {
                    bg
                };
                put(ox + x, oy + y, c);
            }
        }
    };
    finder(&mut put, 0, 0);
    finder(&mut put, 14, 0);
    finder(&mut put, 0, 14);
    // Deterministic data modules in the free area (bottom-right + timing strips).
    for &(x, y) in &[
        (14, 14),
        (16, 14),
        (18, 14),
        (14, 16),
        (17, 17),
        (19, 16),
        (14, 18),
        (16, 19),
        (18, 20),
        (20, 17),
        (20, 20),
        (8, 6),
        (10, 6),
        (12, 6),
        (8, 8),
        (10, 10),
        (12, 8),
        (6, 8),
        (6, 12),
        (8, 12),
        (9, 20),
        (20, 9),
    ] {
        let c = if (x + y) % 3 == 0 { white } else { accent };
        put(x, y, c);
    }
    eframe::egui::IconData {
        rgba,
        width: N as u32,
        height: N as u32,
    }
}

pub const WINDOW_TITLE: &str = "QRDrop — Chia sẻ tệp qua mã QR";

/// Actual client area of our top-level window in physical pixels (Windows only).
///
/// On 125% DPI displays winit/egui can briefly (or persistently) report a logical viewport
/// larger than the real client area after a maximize transition. Sizing the QR grid from the
/// real Win32 client rect keeps the codes fully on screen regardless.
#[cfg(target_os = "windows")]
pub fn window_client_size_px(title: &str) -> Option<(f32, f32)> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    }
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd.is_null() {
        return None;
    }
    let mut r = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(hwnd, &mut r) } == 0 || r.right <= r.left || r.bottom <= r.top {
        return None;
    }
    Some(((r.right - r.left) as f32, (r.bottom - r.top) as f32))
}

#[cfg(not(target_os = "windows"))]
pub fn window_client_size_px(_title: &str) -> Option<(f32, f32)> {
    None
}

/// Primary monitor size in physical pixels (Windows only). Used to pick a QR preset that fits
/// the screen even when egui's `monitor_size` viewport info is unavailable.
pub fn monitor_size_px() -> Option<(f32, f32)> {
    #[cfg(target_os = "windows")]
    {
        unsafe extern "system" {
            fn GetSystemMetrics(index: i32) -> i32;
        }
        let (w, h) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) };
        if w > 0 && h > 0 {
            return Some((w as f32, h as f32));
        }
    }
    None
}

/// Random 32-bit session id, with a time-based fallback if the OS RNG is unavailable.
pub fn random_session() -> u32 {
    let mut b = [0u8; 4];
    if getrandom::fill(&mut b).is_ok() {
        return u32::from_le_bytes(b);
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9);
    (nanos ^ (nanos >> 32)) as u32
}

/// Write the embedded receiver page next to the exe on first use (or reuse an existing copy).
/// Falls back to LOCALAPPDATA / temp if the exe directory is read-only.
pub fn ensure_receiver(html: &[u8]) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.to_path_buf());
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("QRDrop"));
    }
    dirs.push(std::env::temp_dir().join("QRDrop"));

    for dir in dirs {
        let path = dir.join("qrdrop-receiver.html");
        if path.is_file() {
            return Some(path);
        }
        if fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let tmp = dir.join("qrdrop-receiver.html.tmp");
        if fs::write(&tmp, html).is_ok() && fs::rename(&tmp, &path).is_ok() {
            return Some(path);
        }
        let _ = fs::remove_file(&tmp);
    }
    None
}

/// Open an HTTP(S) URL in the system default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let result = Command::new("cmd")
        .arg("/C")
        .arg("start")
        .arg("")
        .arg(url)
        .spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(url).spawn();
    result.map(|_| ()).map_err(|e| e.to_string())
}

/// Open the offline receiver page in the system default browser (for a laptop webcam test).
pub fn open_in_browser(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let result = Command::new("cmd")
        .arg("/C")
        .arg("start")
        .arg("")
        .arg(path)
        .spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = Command::new("xdg-open").arg(path).spawn();
    result.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_and_times() {
        assert_eq!(fmt_bytes(0), "0 B");
        assert_eq!(fmt_bytes(1024), "1 KB");
        assert_eq!(fmt_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(fmt_duration(0.2, false), "dưới 1 giây");
        assert_eq!(fmt_duration(34.2, false), "~35 giây");
        assert_eq!(fmt_duration(125.0, false), "~2 phút 05 giây");
        assert_eq!(fmt_duration(0.2, true), "<1 s");
        assert_eq!(fmt_duration(34.2, true), "~35 s");
        assert_eq!(fmt_duration(125.0, true), "~2 min 05 s");
    }
}
