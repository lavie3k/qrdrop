//! QRDrop sender window.
//!
//! Flow:
//!   Home (choose file, light/dark theme, Tiếng Việt/English) -> Preparation screen
//!   (configurable QR count 1/2/4/6, speed 10..30 fps, countdown 0..30 s; explains that all
//!   codes are scanned together) -> QR streaming screen with a progress bar -> "Kết thúc"
//!   shows a result summary. "< Quay lại" / Esc always returns to Home.
//!
//! The optical channel is one-way: the PC cannot receive an acknowledgement from the phone.
//! Progress therefore measures how much source data has been displayed, and the result screen
//! says explicitly that it confirms the sender side while the phone shows its own saved message.

use crate::host::{HostController, HostStatus};
use crate::qr::{encode_qr, url_qr_color_image, GridConfig, QrCount, QrGrid};
use crate::util::{
    ensure_receiver, fmt_bytes, fmt_duration, monitor_size_px, open_in_browser, open_url,
    random_session,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Frame, Key, Layout, Margin, RichText, Sense,
    Stroke, Vec2,
};
use qrdrop_core::{encode_code, prepare_file, Encoder, Encoding, PreparedFile};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const RECEIVER_HTML: &[u8] = include_bytes!("../assets/qrdrop-receiver.html");
const SEMIBOLD: &str = "Semibold";
const DEFAULT_COUNTDOWN_SECS: u64 = 5;
const MAX_COUNTDOWN_SECS: u64 = 30;

// ---------- Language ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
}

impl Lang {
    fn t(self, vi: &'static str, en: &'static str) -> &'static str {
        if self == Lang::En {
            en
        } else {
            vi
        }
    }

    fn is_en(self) -> bool {
        self == Lang::En
    }
}

macro_rules! tr {
    ($lang:expr, $vi:expr, $en:expr) => {
        $lang.t($vi, $en)
    };
}

macro_rules! tf {
    ($lang:expr, $vi:literal, $en:literal $(, $($args:tt)*)?) => {
        if $lang.is_en() {
            format!($en $(, $($args)*)?)
        } else {
            format!($vi $(, $($args)*)?)
        }
    };
}

// ---------- Palette (dark / light) ----------

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    panel: Color32,
    card: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    accent_dark: Color32,
    warn: Color32,
    error: Color32,
    notice_bg: Color32,
    notice_text: Color32,
    error_bg: Color32,
    bar_blue: Color32,
    qr_panel: Color32,
    qr_border: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(11, 15, 21),
            panel: Color32::from_rgb(17, 23, 32),
            card: Color32::from_rgb(25, 34, 46),
            border: Color32::from_rgb(43, 56, 73),
            text: Color32::from_rgb(236, 242, 248),
            muted: Color32::from_rgb(142, 158, 177),
            accent: Color32::from_rgb(48, 212, 190),
            accent_dark: Color32::from_rgb(4, 32, 31),
            warn: Color32::from_rgb(255, 199, 94),
            error: Color32::from_rgb(255, 132, 132),
            notice_bg: Color32::from_rgb(13, 46, 49),
            notice_text: Color32::from_rgb(196, 244, 237),
            error_bg: Color32::from_rgb(58, 24, 28),
            bar_blue: Color32::from_rgb(56, 152, 214),
            qr_panel: Color32::from_rgb(248, 250, 252),
            qr_border: Color32::from_rgb(150, 160, 172),
        }
    }

    fn light() -> Self {
        Self {
            bg: Color32::from_rgb(242, 246, 251),
            panel: Color32::from_rgb(255, 255, 255),
            card: Color32::from_rgb(232, 238, 246),
            border: Color32::from_rgb(203, 213, 225),
            text: Color32::from_rgb(15, 23, 42),
            muted: Color32::from_rgb(71, 85, 105),
            accent: Color32::from_rgb(15, 118, 110),
            accent_dark: Color32::from_rgb(255, 255, 255),
            warn: Color32::from_rgb(180, 83, 9),
            error: Color32::from_rgb(185, 28, 28),
            notice_bg: Color32::from_rgb(221, 245, 241),
            notice_text: Color32::from_rgb(15, 94, 87),
            error_bg: Color32::from_rgb(254, 226, 226),
            bar_blue: Color32::from_rgb(37, 99, 235),
            qr_panel: Color32::from_rgb(255, 255, 255),
            qr_border: Color32::from_rgb(148, 163, 184),
        }
    }
}

fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

fn semibold(size: f32) -> FontId {
    FontId::new(size, semibold_family())
}

/// Apply light or dark egui visuals (widgets, combo boxes, scrollbars, slider).
fn apply_visuals(ctx: &egui::Context, dark: bool) {
    let pal = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    let mut style = (*ctx.style()).clone();
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = pal.bg;
    v.window_fill = pal.panel;
    v.extreme_bg_color = if dark {
        Color32::from_rgb(7, 10, 15)
    } else {
        Color32::WHITE
    };
    v.faint_bg_color = pal.card;
    v.override_text_color = Some(pal.text);
    v.hyperlink_color = pal.accent;
    v.selection.bg_fill = if dark {
        Color32::from_rgb(16, 78, 74)
    } else {
        Color32::from_rgb(204, 251, 241)
    };
    v.selection.stroke = Stroke::new(1.0_f32, pal.accent);
    v.widgets.noninteractive.bg_fill = pal.card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    let (inactive, hovered, active) = if dark {
        (
            Color32::from_rgb(28, 38, 51),
            Color32::from_rgb(38, 52, 69),
            Color32::from_rgb(45, 62, 82),
        )
    } else {
        (
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(226, 232, 240),
            Color32::from_rgb(203, 213, 225),
        )
    };
    v.widgets.inactive.bg_fill = inactive;
    v.widgets.inactive.weak_bg_fill = inactive;
    v.widgets.hovered.bg_fill = hovered;
    v.widgets.hovered.weak_bg_fill = hovered;
    v.widgets.active.bg_fill = active;
    v.widgets.active.weak_bg_fill = active;
    style.visuals = v;
    ctx.set_style(style);
}

/// Load bundled Be Vietnam Pro (full Vietnamese diacritics) once and set the initial dark theme.
pub fn install_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "BeVN".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/BeVietnamPro-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "BeVNSemiBold".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/BeVietnamPro-SemiBold.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "BeVN".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "BeVN".to_owned());
    fonts.families.insert(
        semibold_family(),
        vec!["BeVNSemiBold".to_owned(), "BeVN".to_owned()],
    );
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    ctx.set_style(style);
    apply_visuals(ctx, true);
}

fn primary_button(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(semibold(15.0))
                .color(pal.accent_dark),
        )
        .fill(pal.accent)
        .min_size(Vec2::new(0.0, 36.0)),
    )
}

fn ellipsize(s: &str, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars {
        return s.to_string();
    }
    let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{head}…")
}

fn count_label(count: QrCount, lang: Lang) -> String {
    let word = if count.count() == 1 {
        tr!(lang, "mã", "code")
    } else {
        tr!(lang, "mã", "codes")
    };
    format!("{} {word} · {}×{}", count.count(), count.cols(), count.rows())
}

fn credit_text() -> &'static str {
    "secviva.com"
}

#[derive(Clone)]
struct FileInfo {
    filename: String,
    original: usize,
    payload: usize,
    encoding: Encoding,
    saved: usize,
}

#[derive(Clone, Copy)]
struct ProgressInfo {
    k: usize,
    sent_symbols: u64,
    sent_source: u64,
    repair_symbols: u64,
    fraction: f32,
    source_done: bool,
}

/// Parent window handle passed to rfd so native file dialogs are owned by—and always appear
/// above—the QRDrop window.
#[derive(Clone)]
struct ParentWindow {
    window: RawWindowHandle,
    display: RawDisplayHandle,
}

impl HasWindowHandle for ParentWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Ok(unsafe { WindowHandle::borrow_raw(self.window.clone()) })
    }
}

impl HasDisplayHandle for ParentWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(unsafe { DisplayHandle::borrow_raw(self.display.clone()) })
    }
}

fn auto_count_for_size(size: Vec2) -> QrCount {
    if size.y >= 720.0 && size.x >= 1100.0 {
        QrCount::Four
    } else if size.y >= 520.0 && size.x >= 720.0 {
        QrCount::Two
    } else {
        QrCount::One
    }
}

#[derive(Clone)]
struct ShareResult {
    filename: String,
    original_len: usize,
    payload_len: usize,
    encoding: Encoding,
    saved: usize,
    sent_symbols: u64,
    source_blocks: usize,
    repair_symbols: u64,
    play_secs: f64,
    count: usize,
    cols: usize,
    rows: usize,
    fps: u32,
    module_px: u32,
}

pub struct QrDropApp {
    prepared: Option<PreparedFile>,
    encoder: Option<Encoder>,
    qr_count: QrCount,
    count_user_set: bool,
    fps: u32,
    countdown_secs: u64,
    lang: Lang,
    dark_mode: bool,
    running: bool,
    countdown: Option<Instant>,
    session: u32,
    next_esi: u64,
    grid: Option<QrGrid>,
    texture: Option<egui::TextureHandle>,
    next_due: Option<Instant>,
    result: Option<ShareResult>,
    play_time: Duration,
    play_resumed: Option<Instant>,
    error: Option<String>,
    notice: Option<String>,
    receiver_path: Option<PathBuf>,
    maximized: bool,
    auto_maximize: bool,
    auto_maximize_wait: u8,
    maximize_retries: u8,
    last_module_px: u32,
    show_host: bool,
    host: HostController,
    host_status: HostStatus,
    host_qr_url: Option<String>,
    host_qr_tex: Option<egui::TextureHandle>,
    host_copied: bool,
    parent_window: Option<ParentWindow>,
    last_viewport_size: Option<Vec2>,
    home_was_maximized: bool,
}

impl QrDropApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        install_style(&cc.egui_ctx);
        // Optional launch-time overrides (also used by automated UI tests):
        //   QRDROP_LANG=en|vi, QRDROP_THEME=light|dark,
        //   QRDROP_COUNT=1|2|4|6, QRDROP_FPS=10..30, QRDROP_COUNTDOWN=0..30
        let env = |key: &str| std::env::var(key).ok();
        let lang = if matches!(env("QRDROP_LANG").as_deref(), Some("en" | "EN")) {
            Lang::En
        } else {
            Lang::Vi
        };
        let dark_mode = !matches!(
            env("QRDROP_THEME").as_deref(),
            Some("light" | "LIGHT")
        );
        let qr_count = match env("QRDROP_COUNT").as_deref() {
            Some("1") => QrCount::One,
            Some("2") => QrCount::Two,
            Some("6") => QrCount::Six,
            _ => QrCount::Four,
        };
        let count_user_set = env("QRDROP_COUNT").is_some();
        let fps = env("QRDROP_FPS")
            .and_then(|v| v.parse::<u32>().ok())
            .map(|v| v.clamp(10, 30))
            .unwrap_or(30);
        let countdown_secs = env("QRDROP_COUNTDOWN")
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| v.min(MAX_COUNTDOWN_SECS))
            .unwrap_or(DEFAULT_COUNTDOWN_SECS);
        apply_visuals(&cc.egui_ctx, dark_mode);
        let open_host = matches!(
            env("QRDROP_OPEN_HOST").as_deref(),
            Some("1" | "true" | "TRUE" | "yes")
        );
        let auto_host = matches!(
            env("QRDROP_AUTOHOST").as_deref(),
            Some("1" | "true" | "TRUE" | "yes")
        );
        let parent_window = cc
            .window_handle()
            .ok()
            .zip(cc.display_handle().ok())
            .map(|(w, d)| ParentWindow {
                window: w.as_raw(),
                display: d.as_raw(),
            });
        let mut app = Self {
            prepared: None,
            encoder: None,
            qr_count,
            count_user_set,
            fps,
            countdown_secs,
            lang,
            dark_mode,
            running: false,
            countdown: None,
            session: 0,
            next_esi: 0,
            grid: None,
            texture: None,
            next_due: None,
            result: None,
            play_time: Duration::ZERO,
            play_resumed: None,
            error: None,
            notice: None,
            receiver_path: ensure_receiver(RECEIVER_HTML),
            maximized: false,
            auto_maximize: false,
            auto_maximize_wait: 0,
            maximize_retries: 0,
            last_module_px: 0,
            show_host: open_host,
            host: HostController::new(),
            host_status: HostStatus::Stopped,
            host_qr_url: None,
            host_qr_tex: None,
            host_copied: false,
            parent_window,
            last_viewport_size: None,
            home_was_maximized: false,
        };
        if auto_host {
            app.start_hosting();
        }
        if lang == Lang::En {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Title(app.window_title()));
        }
        if let Some(path) = initial_file {
            app.load_file(path);
        }
        app
    }

    fn palette(&self) -> Palette {
        if self.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    fn window_title(&self) -> String {
        tr!(
            self.lang,
            "QRDrop — Chia sẻ tệp qua mã QR",
            "QRDrop — Offline QR File Transfer"
        )
        .to_string()
    }

    fn set_language(&mut self, ctx: &egui::Context, lang: Lang) {
        if lang == self.lang {
            return;
        }
        self.lang = lang;
        self.error = None;
        self.notice = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.window_title()));
        ctx.request_repaint();
    }

    fn set_theme(&mut self, ctx: &egui::Context, dark: bool) {
        if dark == self.dark_mode {
            return;
        }
        self.dark_mode = dark;
        apply_visuals(ctx, dark);
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if dark {
            egui::SystemTheme::Dark
        } else {
            egui::SystemTheme::Light
        }));
        ctx.request_repaint();
    }

    fn file_info(&self) -> Option<FileInfo> {
        self.prepared.as_ref().map(|p| FileInfo {
            filename: p.filename.clone(),
            original: p.original_len,
            payload: p.container.len(),
            encoding: p.encoding,
            saved: p.saved_bytes(),
        })
    }

    fn grid_config(&self) -> GridConfig {
        GridConfig::for_count(self.qr_count)
    }

    fn estimate_seconds(&self, payload: usize) -> f64 {
        let cfg = self.grid_config();
        payload as f64 / cfg.offered_bytes_per_sec(self.fps.max(1)).max(1.0) * 1.20
    }

    fn progress_info(&self) -> Option<ProgressInfo> {
        let enc = self.encoder.as_ref()?;
        let k = enc.layout().k;
        let sent = self.next_esi;
        let sent_source = sent.min(k as u64);
        let repair_symbols = sent.saturating_sub(k as u64);
        Some(ProgressInfo {
            k,
            sent_symbols: sent,
            sent_source,
            repair_symbols,
            fraction: sent_source as f32 / k as f32,
            source_done: sent >= k as u64,
        })
    }

    fn stop_play_clock(&mut self) {
        if let Some(t) = self.play_resumed.take() {
            self.play_time += t.elapsed();
        }
    }

    fn reset_play_clock(&mut self) {
        self.play_resumed = None;
        self.play_time = Duration::ZERO;
    }

    fn load_file(&mut self, path: PathBuf) {
        match prepare_file(&path) {
            Ok(p) => {
                self.error = None;
                self.notice = None;
                self.show_host = false;
                self.prepared = Some(p);
                self.encoder = None;
                self.running = false;
                self.result = None;
                self.reset_play_clock();
                self.restart_encoder(true);
                self.begin_countdown();
                self.home_was_maximized = self.maximized;
                self.auto_maximize = !self.maximized;
                self.auto_maximize_wait = 0;
            }
            Err(e) => {
                let lang = self.lang;
                self.error = Some(tf!(lang, "Không thể đọc tệp {}: {e}", "Could not read file {}: {e}", path.display()));
            }
        }
    }

    fn restart_encoder(&mut self, new_session: bool) {
        let Some(p) = self.prepared.as_ref() else {
            return;
        };
        let cfg = self.grid_config();
        let need_new = new_session
            || self
                .encoder
                .as_ref()
                .map_or(true, |e| e.t() != cfg.t || e.payload_len() != p.container.len());
        if need_new {
            match Encoder::new(&p.container, cfg.t) {
                Ok(enc) => {
                    self.encoder = Some(enc);
                    self.session = random_session();
                    self.next_esi = 0;
                }
                Err(e) => {
                    let lang = self.lang;
                    self.error = Some(tf!(lang,
                            "Không thể chuẩn bị luồng mã QR: {e}",
                            "Could not prepare the QR stream: {e}"));
                    self.running = false;
                    self.countdown = None;
                    self.next_due = None;
                    return;
                }
            }
        }
        self.grid = Some(QrGrid::new(&cfg));
        self.texture = None;
        self.last_module_px = 0;
    }

    fn begin_countdown(&mut self) {
        if self.prepared.is_none() || self.encoder.is_none() {
            return;
        }
        self.running = false;
        self.result = None;
        self.next_due = None;
        if self.countdown_secs == 0 {
            self.countdown = None;
            self.start_now();
            return;
        }
        self.countdown = Some(Instant::now() + Duration::from_secs(self.countdown_secs));
    }

    fn start_now(&mut self) {
        if self.prepared.is_none() || self.encoder.is_none() {
            return;
        }
        if self.play_resumed.is_none() {
            self.play_resumed = Some(Instant::now());
        }
        self.running = true;
        self.countdown = None;
        self.result = None;
        self.next_due = Some(Instant::now());
    }

    fn pause(&mut self) {
        if self.prepared.is_none() || !self.running {
            return;
        }
        self.running = false;
        self.countdown = None;
        self.next_due = None;
        self.stop_play_clock();
    }

    fn finish_share(&mut self) {
        if self.prepared.is_none() || self.result.is_some() {
            return;
        }
        let Some(prog) = self.progress_info() else {
            return;
        };
        if !prog.source_done {
            return;
        }
        self.running = false;
        self.countdown = None;
        self.next_due = None;
        self.stop_play_clock();
        let Some(info) = self.file_info() else {
            return;
        };
        let cfg = self.grid_config();
        self.result = Some(ShareResult {
            filename: info.filename,
            original_len: info.original,
            payload_len: info.payload,
            encoding: info.encoding,
            saved: info.saved,
            sent_symbols: prog.sent_symbols,
            source_blocks: prog.k,
            repair_symbols: prog.repair_symbols,
            play_secs: self.play_time.as_secs_f64(),
            count: cfg.count(),
            cols: cfg.cols,
            rows: cfg.rows,
            fps: self.fps,
            module_px: self.last_module_px,
        });
    }

    fn restart_from_scratch(&mut self) {
        if self.prepared.is_none() {
            return;
        }
        self.result = None;
        self.stop_play_clock();
        self.play_time = Duration::ZERO;
        self.encoder = None;
        self.restart_encoder(true);
        self.begin_countdown();
        let lang = self.lang;
        self.notice = Some(
            tr!(
                lang,
                "Đã tạo phiên mới từ mã đầu tiên. Trên điện thoại bấm “Đặt lại” nếu đang nhận dở.",
                "Started a new session from the first code. Press “Reset” on the phone if it was mid-transfer."
            )
            .into(),
        );
    }

    fn apply_count(&mut self, new: QrCount) {
        if new == self.qr_count || self.running {
            return;
        }
        self.qr_count = new;
        self.count_user_set = true;
        if self.prepared.is_some() {
            self.result = None;
            self.stop_play_clock();
            self.play_time = Duration::ZERO;
            self.encoder = None;
            self.restart_encoder(true);
            self.begin_countdown();
            let lang = self.lang;
            let n = new.count();
            let cd = self.countdown_secs;
            self.notice = Some(tf!(lang,
                    "Đã đặt {n} mã QR mỗi khung — phiên mới, bắt đầu sau {cd} giây.",
                    "Set {n} QR codes per frame — new session, starting in {cd} s."));
        }
    }

    fn apply_fps(&mut self, new_fps: u32) {
        if self.running {
            return;
        }
        self.fps = new_fps.clamp(10, 30);
    }

    fn apply_countdown_secs(&mut self, new_secs: u64) {
        let new_secs = new_secs.min(MAX_COUNTDOWN_SECS);
        if new_secs == self.countdown_secs {
            return;
        }
        self.countdown_secs = new_secs;
        if self.countdown.is_some() {
            self.begin_countdown();
        }
    }

    fn adapt_count_to_monitor(&mut self, ctx: &egui::Context) {
        if self.qr_count != QrCount::Four || self.count_user_set || self.prepared.is_none() {
            return;
        }
        let ppp = ctx.pixels_per_point().max(0.1);
        let h_px = monitor_size_px()
            .or_else(|| {
                ctx.input(|i| i.viewport().monitor_size)
                    .map(|m| (m.x * ppp, m.y * ppp))
            })
            .map(|(_, h)| h)
            .unwrap_or(720.0 * ppp);
        let avail_h = (h_px - 150.0 * ppp).max(1.0);
        if avail_h / 290.0 < 3.0 {
            self.qr_count = QrCount::Two;
            self.encoder = None;
            self.restart_encoder(true);
            self.begin_countdown();
            let lang = self.lang;
            self.notice = Some(
                tr!(
                    lang,
                    "Màn hình thấp: đã tự giảm còn 2 mã (2×1) để mã QR to hơn. Có thể đổi lại trong màn hình chuẩn bị.",
                    "Small screen: switched to 2 codes (2×1) for larger QR modules. You can change it in the preparation screen."
                )
                .into(),
            );
        }
    }

    fn pick_file(&mut self) {
        let lang = self.lang;
        let dialog = rfd::FileDialog::new().set_title(tr!(
            lang,
            "Chọn tệp để chia sẻ",
            "Choose a file to share"
        ));
        // Own the dialog by the QRDrop HWND so it is always shown above the app window
        // (without a parent, Windows can open it behind a maximized/foreground app).
        let dialog = match &self.parent_window {
            Some(parent) => dialog.set_parent(parent),
            None => dialog,
        };
        if let Some(path) = dialog.pick_file() {
            self.load_file(path);
        }
    }

    fn set_maximized(&mut self, ctx: &egui::Context, on: bool) {
        self.maximized = on;
        // Keep re-asserting until the OS reports the requested state; also prevents the
        // viewport-sync pass from reading a stale state in the same frame.
        self.maximize_retries = if on { 30 } else { 15 };
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(on));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Follow real window state changes made from the Windows title bar (maximize, restore,
    /// resize, minimize) instead of only tracking our own buttons. When the countdown is
    /// running and the user has not chosen a QR count, enlarge/shrink the QR grid to match the
    /// window: maximized/big -> 4 codes, normal window -> 2 codes, very small -> 1 code.
    fn sync_window_state(&mut self, ctx: &egui::Context) {
        let (vp_maximized, minimized) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.maximized, vp.minimized.unwrap_or(false))
        });
        if self.maximize_retries == 0 && !self.auto_maximize {
            if let Some(actual) = vp_maximized {
                if actual != self.maximized {
                    self.maximized = actual;
                    ctx.request_repaint();
                }
            }
        }
        let size = ctx.screen_rect().size();
        let changed = self.last_viewport_size.map_or(true, |last| {
            (last.x - size.x).abs() > 1.0 || (last.y - size.y).abs() > 1.0
        });
        if changed && !minimized {
            self.last_viewport_size = Some(size);
            if self.prepared.is_some()
                && self.result.is_none()
                && !self.running
                && self.countdown.is_some()
                && !self.count_user_set
            {
                let wanted = auto_count_for_size(size);
                if wanted != self.qr_count {
                    self.qr_count = wanted;
                    self.encoder = None;
                    self.restart_encoder(true);
                }
            }
            ctx.request_repaint();
        }
    }

    fn toggle_maximize(&mut self, ctx: &egui::Context) {
        let on = !self.maximized;
        self.set_maximized(ctx, on);
    }

    fn back_to_home(&mut self, ctx: &egui::Context) {
        self.running = false;
        self.countdown = None;
        self.next_due = None;
        self.prepared = None;
        self.encoder = None;
        self.grid = None;
        self.texture = None;
        self.result = None;
        self.stop_play_clock();
        self.play_time = Duration::ZERO;
        self.error = None;
        self.notice = None;
        self.auto_maximize = false;
        self.auto_maximize_wait = 0;
        let target_max = self.home_was_maximized;
        self.maximized = target_max;
        self.maximize_retries = 18;
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(target_max));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn save_receiver_dialog(&mut self) {
        let lang = self.lang;
        let dialog = rfd::FileDialog::new()
            .set_title(tr!(
                lang,
                "Lưu trang nhận QRDrop (mở bằng trình duyệt điện thoại)",
                "Save the QRDrop receiver page (open in a phone browser)"
            ))
            .set_file_name("qrdrop-receiver.html")
            .add_filter(tr!(lang, "Trang HTML", "HTML page"), &["html"]);
        let dialog = match &self.parent_window {
            Some(parent) => dialog.set_parent(parent),
            None => dialog,
        };
        if let Some(path) = dialog.save_file() {
            match std::fs::write(&path, RECEIVER_HTML) {
                Ok(()) => {
                    self.error = None;
                    self.notice = Some(tf!(lang,
                            "Đã lưu trang nhận: {}. Mở tệp này bằng Chrome/Edge trên điện thoại để quét.",
                            "Saved receiver page: {}. Open it in Chrome/Edge on the phone to scan.", path.display()));
                    self.receiver_path = Some(path);
                }
                Err(e) => {
                    self.error = Some(tf!(lang,
                            "Không ghi được trang nhận: {e}",
                            "Could not write the receiver page: {e}"))
                }
            }
        }
    }

    fn open_receiver(&mut self) {
        let path = self
            .receiver_path
            .clone()
            .or_else(|| ensure_receiver(RECEIVER_HTML));
        let lang = self.lang;
        match path {
            Some(p) => match open_in_browser(&p) {
                Ok(()) => {
                    self.receiver_path = Some(p);
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(tf!(lang,
                            "Không mở được trình duyệt: {e}",
                            "Could not open the browser: {e}"))
                }
            },
            None => {
                self.error = Some(
                    tr!(
                        lang,
                        "Không tìm thấy trang nhận. Hãy bấm “Lưu trang nhận…” để chọn nơi lưu.",
                        "Receiver page not found. Use “Save receiver page…” to choose where to save it."
                    )
                    .into(),
                )
            }
        }
    }

    fn start_hosting(&mut self) {
        self.host.start(RECEIVER_HTML);
        self.host_status = self.host.status();
        self.host_qr_url = None;
        self.host_qr_tex = None;
        self.host_copied = false;
    }

    fn stop_hosting(&mut self) {
        self.host.stop();
        self.host_status = self.host.status();
        self.host_qr_url = None;
        self.host_qr_tex = None;
        self.host_copied = false;
    }

    fn poll_host(&mut self, ctx: &egui::Context) {
        let status = self.host.status();
        if status != self.host_status {
            self.host_status = status;
            self.host_copied = false;
        }
        if let HostStatus::Running { public_url, .. } = &self.host_status {
            if self.host_qr_url.as_deref() != Some(public_url.as_str()) {
                match url_qr_color_image(public_url, 8) {
                    Ok(image) => {
                        self.host_qr_tex = Some(ctx.load_texture(
                            "qrdrop-host-url",
                            image,
                            egui::TextureOptions::NEAREST,
                        ));
                        self.host_qr_url = Some(public_url.clone());
                    }
                    Err(e) => {
                        self.host_qr_tex = None;
                        self.host_qr_url = Some(public_url.clone());
                        self.error = Some(e);
                    }
                }
            }
        } else if self.host_qr_tex.is_some() || self.host_qr_url.is_some() {
            self.host_qr_tex = None;
            self.host_qr_url = None;
        }
        if self.host_status.is_working() {
            ctx.request_repaint_after(Duration::from_millis(150));
        } else if self.host_status.is_active() {
            ctx.request_repaint_after(Duration::from_millis(800));
        }
    }

    fn host_top_bar(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let pal = self.palette();
        let maximized = self.maximized;
        let status = self.host_status.clone();
        let is_running = matches!(&status, HostStatus::Running { .. });
        let active = status.is_active();
        let status_text = match &status {
            HostStatus::Stopped => tr!(lang, "Chưa host", "Not hosting").to_string(),
            HostStatus::StartingLocal { .. } => {
                tr!(lang, "Đang mở server cục bộ…", "Starting local server…").to_string()
            }
            HostStatus::Downloading { .. } => {
                tr!(lang, "Đang tải cloudflared…", "Downloading cloudflared…").to_string()
            }
            HostStatus::StartingTunnel { .. } => tr!(
                lang,
                "Đang tạo Cloudflare Tunnel…",
                "Starting Cloudflare Tunnel…"
            )
            .to_string(),
            HostStatus::Running { .. } => {
                tr!(lang, "Đang chạy · HTTPS", "Running · HTTPS").to_string()
            }
            HostStatus::Error { .. } => {
                tr!(lang, "Lỗi · chưa host", "Error · not hosted").to_string()
            }
        };
        let status_color = match &status {
            HostStatus::Running { .. } => pal.accent,
            HostStatus::Error { .. } => pal.error,
            HostStatus::Stopped => pal.muted,
            _ => pal.warn,
        };
        let mut back = false;
        let mut pick = false;
        let mut stop = false;
        let mut toggle_max = false;
        let frame = Frame::NONE
            .fill(pal.panel)
            .inner_margin(Margin::symmetric(14, 7));
        egui::TopBottomPanel::top("host_top")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(tr!(lang, "< Quay lại", "< Back")).strong(),
                        ))
                        .on_hover_text(tr!(
                            lang,
                            "Về màn hình chính (Esc) — host vẫn chạy nền",
                            "Back to home (Esc) — hosting keeps running in the background"
                        ))
                        .clicked()
                    {
                        back = true;
                    }
                    ui.label(
                        RichText::new("Web Receiver")
                            .font(semibold(16.0))
                            .color(pal.accent),
                    );
                    ui.label(RichText::new(status_text).size(12.5).color(status_color));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if maximized {
                                tr!(lang, "Thu nhỏ (F11)", "Restore (F11)")
                            } else {
                                tr!(lang, "Phóng to (F11)", "Maximize (F11)")
                            })
                            .clicked()
                        {
                            toggle_max = true;
                        }
                        if is_running
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tr!(
                                            lang,
                                            "Chọn tệp để chia sẻ",
                                            "Choose file to share"
                                        ))
                                        .strong()
                                        .color(pal.accent_dark),
                                    )
                                    .fill(pal.accent),
                                )
                                .clicked()
                        {
                            pick = true;
                        }
                        if active
                            && ui
                                .button(tr!(lang, "Dừng host", "Stop hosting"))
                                .clicked()
                        {
                            stop = true;
                        }
                    });
                });
            });
        if back {
            self.show_host = false;
        }
        if toggle_max {
            self.toggle_maximize(ctx);
        }
        if stop {
            self.stop_hosting();
        }
        if pick {
            self.pick_file();
        }
    }

    fn host_screen(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let pal = self.palette();
        let status = self.host_status.clone();
        let qr_tex = self.host_qr_tex.as_ref().map(|t| t.id());
        let copied = self.host_copied;
        let general_error = self.error.clone();
        let existing_bin = match &status {
            HostStatus::Stopped => crate::host::find_cloudflared(),
            _ => None,
        };
        let mut start = false;
        let mut stop = false;
        let mut pick = false;
        let mut copy_url: Option<String> = None;
        let mut open_public: Option<String> = None;
        let mut open_local: Option<String> = None;

        let frame = Frame::NONE.fill(pal.bg).inner_margin(Margin::symmetric(20, 10));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let avail = ui.available_width();
                let content_w = (avail - 24.0).clamp(360.0, 900.0);
                ui.horizontal(|ui| {
                    ui.add_space(((avail - content_w) * 0.5).max(0.0));
                    ui.allocate_ui_with_layout(
                        Vec2::new(content_w, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Trang nhận QRDrop qua web",
                                    "QRDrop web receiver"
                                ))
                                .font(semibold(28.0))
                                .color(pal.accent),
                            );
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Tự host bằng Cloudflare Quick Tunnel miễn phí — điện thoại quét QR để mở trang nhận, không cần cài APK.",
                                    "Self-host with a free Cloudflare Quick Tunnel — scan the QR on your phone to open the receiver, no APK install needed."
                                ))
                                .size(14.0)
                                .color(pal.muted),
                            );
                            ui.add_space(10.0);
                            if let Some(e) = &general_error {
                                Frame::NONE
                                    .fill(pal.error_bg)
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(12, 7))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(e).color(pal.error));
                                    });
                                ui.add_space(8.0);
                            }

                            Frame::NONE
                                .fill(pal.card)
                                .corner_radius(12)
                                .inner_margin(Margin::same(16))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    match &status {
                                        HostStatus::Stopped => {
                                            ui.with_layout(
                                                Layout::top_down(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Tự host trang nhận (miễn phí)",
                                                            "Self-host the receiver (free)"
                                                        ))
                                                        .font(semibold(20.0))
                                                        .color(pal.text),
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "App mở một server cục bộ chỉ phục vụ trang nhận QRDrop, rồi tạo đường hầm HTTPS miễn phí qua Cloudflare Quick Tunnel (không cần tài khoản). Điện thoại quét QR bên dưới để mở trang nhận và bật camera.",
                                                            "The app serves the QRDrop receiver page from a loopback server, then exposes it over a free Cloudflare Quick Tunnel HTTPS URL (no account required). Scan the QR below on your phone to open the receiver and start the camera."
                                                        ))
                                                        .size(13.5)
                                                        .color(pal.muted),
                                                    );
                                                    ui.add_space(4.0);
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Tệp không đi qua Cloudflare hay server: dữ liệu vẫn chỉ truyền bằng chuỗi mã QR từ màn hình sang camera. Website chỉ cung cấp trang nhận HTML.",
                                                            "File data never goes through Cloudflare or the server: it still travels only as the QR stream from screen to camera. The website only serves the receiver HTML."
                                                        ))
                                                        .size(13.0)
                                                        .color(pal.muted),
                                                    );
                                                    ui.add_space(8.0);
                                                    let bin_note = match &existing_bin {
                                                        Some(p) => tf!(lang,
                                                            "Đã tìm thấy cloudflared: {}",
                                                            "Found cloudflared: {}", p.display()),
                                                        None => tr!(
                                                            lang,
                                                            "Chưa có cloudflared — app sẽ tải bản chính thức từ GitHub Cloudflare (~40 MB) một lần vào %LOCALAPPDATA%\\QRDrop\\bin (không cần quyền admin).",
                                                            "cloudflared not found — the app will download the official Cloudflare release (~40 MB) once into %LOCALAPPDATA%\\QRDrop\\bin (no admin rights needed)."
                                                        ).to_string(),
                                                    };
                                                    ui.label(
                                                        RichText::new(bin_note)
                                                            .size(12.5)
                                                            .color(pal.muted),
                                                    );
                                                    ui.add_space(10.0);
                                                    if primary_button(
                                                        ui,
                                                        &pal,
                                                        tr!(
                                                            lang,
                                                            "Bắt đầu host (Cloudflare Tunnel)",
                                                            "Start hosting (Cloudflare Tunnel)"
                                                        ),
                                                    )
                                                    .clicked()
                                                    {
                                                        start = true;
                                                    }
                                                },
                                            );
                                        }
                                        HostStatus::StartingLocal { local_url }
                                        | HostStatus::Downloading { local_url }
                                        | HostStatus::StartingTunnel { local_url } => {
                                            ui.with_layout(
                                                Layout::top_down(Align::Center),
                                                |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spinner();
                                                        let text = match &status {
                                                            HostStatus::StartingLocal { .. } => tr!(
                                                                lang,
                                                                "Đang mở server cục bộ…",
                                                                "Starting the local server…"
                                                            ),
                                                            HostStatus::Downloading { .. } => tr!(
                                                                lang,
                                                                "Đang tải cloudflared chính thức (~40 MB)…",
                                                                "Downloading the official cloudflared (~40 MB)…"
                                                            ),
                                                            _ => tr!(
                                                                lang,
                                                                "Đang tạo Cloudflare Quick Tunnel…",
                                                                "Starting the Cloudflare Quick Tunnel…"
                                                            ),
                                                        };
                                                        ui.label(
                                                            RichText::new(text)
                                                                .font(semibold(17.0))
                                                                .color(pal.text),
                                                        );
                                                    });
                                                    ui.add_space(4.0);
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Thường mất vài giây; lần đầu tải cloudflared có thể lâu hơn. Giữ kết nối Internet.",
                                                            "Usually a few seconds; the first cloudflared download can take longer. Keep the Internet connection on."
                                                        ))
                                                        .size(13.0)
                                                        .color(pal.muted),
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(local_url)
                                                                .monospace()
                                                                .size(12.5)
                                                                .color(pal.muted),
                                                        )
                                                        .selectable(true),
                                                    );
                                                    ui.add_space(8.0);
                                                    if ui
                                                        .button(tr!(lang, "Dừng host", "Stop hosting"))
                                                        .clicked()
                                                    {
                                                        stop = true;
                                                    }
                                                },
                                            );
                                        }
                                        HostStatus::Running {
                                            local_url,
                                            public_url,
                                        } => {
                                            ui.with_layout(
                                                Layout::top_down(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Trang nhận đang chạy",
                                                            "Web receiver is live"
                                                        ))
                                                        .font(semibold(21.0))
                                                        .color(pal.accent),
                                                    );
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Quét mã QR này trên điện thoại để mở trang nhận HTTPS",
                                                            "Scan this QR on your phone to open the HTTPS receiver"
                                                        ))
                                                        .size(13.5)
                                                        .color(pal.text),
                                                    );
                                                    ui.add_space(8.0);
                                                    if let Some(id) = qr_tex {
                                                        let side = 256.0;
                                                        let (rect, _) = ui.allocate_exact_size(
                                                            Vec2::splat(side),
                                                            Sense::hover(),
                                                        );
                                                        let painter = ui.painter_at(rect);
                                                        painter.rect_filled(
                                                            rect,
                                                            12.0,
                                                            Color32::WHITE,
                                                        );
                                                        let inner = rect.shrink(10.0);
                                                        painter.image(
                                                            id,
                                                            inner,
                                                            egui::Rect::from_min_max(
                                                                egui::pos2(0.0, 0.0),
                                                                egui::pos2(1.0, 1.0),
                                                            ),
                                                            Color32::WHITE,
                                                        );
                                                    } else {
                                                        ui.add_space(120.0);
                                                        ui.spinner();
                                                        ui.label(
                                                            RichText::new(tr!(
                                                                lang,
                                                                "Đang tạo mã QR cho URL…",
                                                                "Generating the URL QR…"
                                                            ))
                                                            .size(13.0)
                                                            .color(pal.muted),
                                                        );
                                                        ui.add_space(120.0);
                                                    }
                                                    ui.add_space(8.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(public_url)
                                                                .monospace()
                                                                .size(14.5)
                                                                .color(pal.accent),
                                                        )
                                                        .selectable(true),
                                                    );
                                                    ui.add_space(8.0);
                                                    ui.horizontal(|ui| {
                                                        if primary_button(
                                                            ui,
                                                            &pal,
                                                            tr!(
                                                                lang,
                                                                "Chọn tệp để chia sẻ",
                                                                "Choose file to share"
                                                            ),
                                                        )
                                                        .clicked()
                                                        {
                                                            pick = true;
                                                        }
                                                        if ui
                                                            .button(tr!(
                                                                lang,
                                                                "Sao chép URL",
                                                                "Copy URL"
                                                            ))
                                                            .clicked()
                                                        {
                                                            copy_url = Some(public_url.clone());
                                                        }
                                                        if ui
                                                            .button(tr!(
                                                                lang,
                                                                "Mở trên máy tính",
                                                                "Open on this PC"
                                                            ))
                                                            .clicked()
                                                        {
                                                            open_public =
                                                                Some(public_url.clone());
                                                        }
                                                        if ui
                                                            .button(tr!(
                                                                lang,
                                                                "Dừng host",
                                                                "Stop hosting"
                                                            ))
                                                            .clicked()
                                                        {
                                                            stop = true;
                                                        }
                                                    });
                                                    if copied {
                                                        ui.label(
                                                            RichText::new(tr!(
                                                                lang,
                                                                "Đã sao chép URL vào clipboard.",
                                                                "URL copied to the clipboard."
                                                            ))
                                                            .size(12.0)
                                                            .color(pal.accent),
                                                        );
                                                    }
                                                    ui.add_space(6.0);
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Mở URL trên điện thoại (quét QR hoặc dán vào trình duyệt) · cấp quyền camera · quay lại đây bấm “Chọn tệp để chia sẻ”. Host vẫn chạy khi bạn quay lại màn hình chính hoặc chuyển sang phát mã QR. Cloudflare vừa cấp URL mới nên DNS có thể cần 10–20 giây để sẵn sàng — nếu điện thoại báo không tìm thấy trang, đợi vài giây rồi thử lại.",
                                                            "Open the URL on your phone (scan the QR or paste it into a browser) · allow camera access · come back and press “Choose file to share”. Hosting keeps running when you return home or start the QR stream. Cloudflare just issued a fresh URL, so DNS can take 10–20 seconds — if the phone says the site cannot be found, wait a few seconds and retry."
                                                        ))
                                                        .size(12.5)
                                                        .color(pal.muted),
                                                    );
                                                    ui.add_space(4.0);
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Tệp không đi qua Cloudflare — chỉ trang HTML được host; dữ liệu vẫn truyền qua chuỗi QR từ màn hình sang camera.",
                                                            "File data never goes through Cloudflare — only the HTML page is hosted; data still travels via the QR stream from screen to camera."
                                                        ))
                                                        .size(12.0)
                                                        .color(pal.muted),
                                                    );
                                                    ui.add_space(8.0);
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new(tf!(lang,
                                                                "Cục bộ (chỉ máy này): {local_url}",
                                                                "Local (this PC only): {local_url}"))
                                                            .size(12.0)
                                                            .color(pal.muted),
                                                        );
                                                        if ui
                                                            .small_button(tr!(
                                                                lang,
                                                                "Mở local",
                                                                "Open local"
                                                            ))
                                                            .clicked()
                                                        {
                                                            open_local =
                                                                Some(local_url.clone());
                                                        }
                                                    });
                                                },
                                            );
                                        }
                                        HostStatus::Error {
                                            local_url,
                                            message,
                                        } => {
                                            ui.with_layout(
                                                Layout::top_down(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Không tạo được Cloudflare Tunnel",
                                                            "Could not start the Cloudflare Tunnel"
                                                        ))
                                                        .font(semibold(19.0))
                                                        .color(pal.error),
                                                    );
                                                    ui.add_space(6.0);
                                                    Frame::NONE
                                                        .fill(pal.error_bg)
                                                        .corner_radius(8)
                                                        .inner_margin(Margin::symmetric(12, 8))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.label(
                                                                RichText::new(message)
                                                                    .size(13.0)
                                                                    .color(pal.error),
                                                            );
                                                        });
                                                    ui.add_space(6.0);
                                                    if let Some(u) = local_url {
                                                        ui.label(
                                                            RichText::new(tr!(
                                                                lang,
                                                                "Server cục bộ vẫn chạy (chỉ dùng để thử trên máy tính này):",
                                                                "The local server is still running (for testing on this PC only):"
                                                            ))
                                                            .size(12.5)
                                                            .color(pal.muted),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(u)
                                                                    .monospace()
                                                                    .size(12.5)
                                                                    .color(pal.accent),
                                                            )
                                                            .selectable(true),
                                                        );
                                                        if ui
                                                            .small_button(tr!(
                                                                lang,
                                                                "Mở local",
                                                                "Open local"
                                                            ))
                                                            .clicked()
                                                        {
                                                            open_local = Some(u.clone());
                                                        }
                                                        ui.add_space(4.0);
                                                    }
                                                    ui.label(
                                                        RichText::new(tr!(
                                                            lang,
                                                            "Kiểm tra kết nối Internet, tường lửa hoặc cài cloudflared thủ công và đặt biến QRDROP_CLOUDFLARED tới đường dẫn cloudflared.",
                                                            "Check the Internet connection or firewall, or install cloudflared manually and set QRDROP_CLOUDFLARED to its path."
                                                        ))
                                                        .size(12.5)
                                                        .color(pal.muted),
                                                    );
                                                    ui.add_space(10.0);
                                                    ui.horizontal(|ui| {
                                                        if primary_button(
                                                            ui,
                                                            &pal,
                                                            tr!(lang, "Thử lại", "Retry"),
                                                        )
                                                        .clicked()
                                                        {
                                                            start = true;
                                                        }
                                                        if ui
                                                            .button(tr!(
                                                                lang,
                                                                "Dừng host",
                                                                "Stop hosting"
                                                            ))
                                                            .clicked()
                                                        {
                                                            stop = true;
                                                        }
                                                    });
                                                },
                                            );
                                        }
                                    }
                                });

                            ui.add_space(12.0);
                            let steps: [(&str, &str); 3] = if lang.is_en() {
                                [
                                    (
                                        "1 · Start hosting",
                                        "Cloudflare Quick Tunnel is free and needs no account. If cloudflared is missing, the app downloads the official binary once.",
                                    ),
                                    (
                                        "2 · Scan the QR on your phone",
                                        "The HTTPS page starts the phone camera. No APK or file copy needed; keep the page open while sharing.",
                                    ),
                                    (
                                        "3 · Pick a file & scan QR frames",
                                        "Press Choose file to share and stream QR frames as usual. Only the receiver HTML is hosted; file bytes travel optically.",
                                    ),
                                ]
                            } else {
                                [
                                    (
                                        "1 · Bắt đầu host",
                                        "Cloudflare Quick Tunnel miễn phí, không cần tài khoản. Nếu chưa có cloudflared, app tải bản chính thức một lần.",
                                    ),
                                    (
                                        "2 · Quét QR trên điện thoại",
                                        "Trang HTTPS tự bật camera điện thoại. Không cần cài APK hay chép tệp; giữ trang mở trong lúc chia sẻ.",
                                    ),
                                    (
                                        "3 · Chọn tệp & quét mã QR",
                                        "Bấm Chọn tệp để chia sẻ rồi phát mã QR như bình thường. Chỉ trang HTML được host; dữ liệu tệp truyền bằng ánh sáng.",
                                    ),
                                ]
                            };
                            ui.columns(3, |cols| {
                                for (col, (title, body)) in cols.iter_mut().zip(steps) {
                                    Frame::NONE
                                        .fill(pal.card)
                                        .corner_radius(10)
                                        .inner_margin(Margin::same(12))
                                        .show(col, |ui| {
                                            ui.set_min_height(96.0);
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new(title)
                                                    .font(semibold(15.0))
                                                    .color(pal.text),
                                            );
                                            ui.add_space(3.0);
                                            ui.label(RichText::new(body).size(12.0).color(pal.muted));
                                        });
                                }
                            });
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(credit_text())
                                    .font(semibold(13.0))
                                    .color(pal.accent),
                            );
                        },
                    );
                });
            });
        });

        if let Some(u) = copy_url {
            ctx.copy_text(u);
            self.host_copied = true;
        }
        if let Some(u) = open_public {
            let _ = open_url(&u);
        }
        if let Some(u) = open_local {
            let _ = open_url(&u);
        }
        if start {
            self.start_hosting();
        }
        if stop {
            self.stop_hosting();
        }
        if pick {
            self.pick_file();
        }
    }

    fn render_frame(&mut self, ctx: &egui::Context) -> bool {
        let cfg = self.grid_config();
        let Some(enc) = self.encoder.as_ref() else {
            return false;
        };
        let Some(grid) = self.grid.as_mut() else {
            return false;
        };
        let session = self.session;
        let base_esi = self.next_esi;
        let t = enc.t();
        let l = enc.payload_len();

        grid.clear();
        for tile in 0..cfg.count() {
            let esi64 = base_esi + tile as u64;
            let esi = esi64 as u32;
            let symbol = enc.symbol(esi64);
            let code = match encode_code(session, l, t, esi, &symbol, 0) {
                Ok(c) => c,
                Err(e) => {
                    let lang = self.lang;
                    self.error = Some(tf!(lang, "Lỗi tạo khung: {e}", "Frame creation error: {e}"));
                    self.running = false;
                    self.next_due = None;
                    return false;
                }
            };
            match encode_qr(&code, cfg.qr_version) {
                Ok(qr) => grid.draw_qr(tile, &qr),
                Err(e) => {
                    self.error = Some(e);
                    self.running = false;
                    self.next_due = None;
                    return false;
                }
            }
        }
        let image = grid.color_image();
        let size = [grid.width, grid.height];
        match &mut self.texture {
            Some(tex) if tex.size() == size => tex.set(image, egui::TextureOptions::NEAREST),
            _ => {
                self.texture = Some(ctx.load_texture(
                    "qrdrop-stream",
                    image,
                    egui::TextureOptions::NEAREST,
                ));
            }
        }
        self.next_esi += cfg.count() as u64;
        true
    }

    fn poll_dropped(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            self.load_file(path);
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let (f11, esc, space) = ctx.input(|i| {
            (
                i.key_pressed(Key::F11),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Space),
            )
        });
        let focused = ctx.memory(|m| m.focused().is_some());
        if self.prepared.is_some() {
            if esc {
                self.back_to_home(ctx);
                return;
            }
            if f11 {
                self.toggle_maximize(ctx);
            }
            if space && !focused && self.result.is_none() {
                if self.running {
                    self.pause();
                } else if self.countdown.is_some() {
                    self.start_now();
                } else {
                    self.begin_countdown();
                }
            }
        } else {
            if self.show_host && esc {
                self.show_host = false;
                ctx.request_repaint();
                return;
            }
            if f11 {
                self.toggle_maximize(ctx);
            }
        }
    }

    // ---------- Home screen ----------

    fn home_top_bar(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let pal = self.palette();
        let mut pick = false;
        let mut new_dark = self.dark_mode;
        let mut new_lang = self.lang;
        let frame = Frame::NONE
            .fill(pal.panel)
            .inner_margin(Margin::symmetric(16, 10));
        egui::TopBottomPanel::top("top")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("QRDrop").font(semibold(24.0)).color(pal.accent));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(tr!(
                            lang,
                            "Chia sẻ tệp qua mã QR · không cần mạng",
                            "Offline QR file sharing · no network needed"
                        ))
                        .size(12.5)
                        .color(pal.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(
                            ui,
                            &pal,
                            tr!(lang, "Chọn tệp…", "Choose file…"),
                        )
                        .clicked()
                        {
                            pick = true;
                        }
                        ui.add_space(4.0);
                        if ui
                            .selectable_label(self.dark_mode, tr!(lang, "Tối", "Dark"))
                            .clicked()
                        {
                            new_dark = true;
                        }
                        if ui
                            .selectable_label(!self.dark_mode, tr!(lang, "Sáng", "Light"))
                            .clicked()
                        {
                            new_dark = false;
                        }
                        ui.label(
                            RichText::new(tr!(lang, "Giao diện:", "Theme:"))
                                .size(12.0)
                                .color(pal.muted),
                        );
                        ui.add_space(2.0);
                        egui::ComboBox::from_id_salt("lang")
                            .width(96.0)
                            .selected_text(match lang {
                                Lang::Vi => "Tiếng Việt",
                                Lang::En => "English",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut new_lang, Lang::Vi, "Tiếng Việt");
                                ui.selectable_value(&mut new_lang, Lang::En, "English");
                            });
                    });
                });
            });
        if new_lang != self.lang {
            self.set_language(ctx, new_lang);
        }
        if new_dark != self.dark_mode {
            self.set_theme(ctx, new_dark);
        }
        if pick {
            self.pick_file();
        }
    }

    fn home_bottom_bar(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let pal = self.palette();
        let mut save_receiver = false;
        let mut open_receiver = false;
        let receiver_ready = self.receiver_path.is_some();
        let frame = Frame::NONE
            .fill(pal.panel)
            .inner_margin(Margin::symmetric(14, 9));
        egui::TopBottomPanel::bottom("bottom")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr!(
                            lang,
                            "Sẵn sàng · mặc định 4 mã (2×2) · 30 fps · ~200 KB/s",
                            "Ready · default 4 codes (2×2) · 30 fps · ~200 KB/s"
                        ))
                        .size(12.0)
                        .color(pal.muted),
                    );
                    ui.label(
                        RichText::new(format!("· {}", credit_text()))
                            .size(12.0)
                            .color(pal.accent),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                receiver_ready,
                                egui::Button::new(tr!(
                                    lang,
                                    "Mở trang nhận",
                                    "Open receiver page"
                                )),
                            )
                            .on_hover_text(tr!(
                                lang,
                                "Mở qrdrop-receiver.html trong trình duyệt (dùng webcam laptop để thử)",
                                "Open qrdrop-receiver.html in a browser (use a laptop webcam to test)"
                            ))
                            .clicked()
                        {
                            open_receiver = true;
                        }
                        if ui
                            .button(tr!(lang, "Lưu trang nhận…", "Save receiver page…"))
                            .on_hover_text(tr!(
                                lang,
                                "Lưu trang nhận HTML để mở offline trên điện thoại",
                                "Save the offline HTML receiver page for a phone"
                            ))
                            .clicked()
                        {
                            save_receiver = true;
                        }
                    });
                });
            });
        if save_receiver {
            self.save_receiver_dialog();
        }
        if open_receiver {
            self.open_receiver();
        }
    }

    fn welcome(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let pal = self.palette();
        let mut pick = false;
        let mut dismiss_error = false;
        let mut open_host = false;
        let host_active = self.host_status.is_active();
        let host_running = matches!(self.host_status, HostStatus::Running { .. });
        let err = self.error.clone();
        let notice = self.notice.clone();
        let frame = Frame::NONE.fill(pal.bg).inner_margin(Margin::symmetric(20, 10));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let avail = ui.available_width();
                let content_w = (avail - 24.0).clamp(320.0, 1080.0);
                ui.horizontal(|ui| {
                    ui.add_space(((avail - content_w) * 0.5).max(0.0));
                    ui.allocate_ui_with_layout(
                        Vec2::new(content_w, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            if let Some(e) = &err {
                                Frame::NONE
                                    .fill(pal.error_bg)
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(12, 7))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(e).color(pal.error));
                                            if ui
                                                .small_button(tr!(lang, "Ẩn", "Hide"))
                                                .clicked()
                                            {
                                                dismiss_error = true;
                                            }
                                        });
                                    });
                                ui.add_space(4.0);
                            } else if let Some(n) = &notice {
                                Frame::NONE
                                    .fill(pal.notice_bg)
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(12, 7))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(n).color(pal.notice_text));
                                    });
                                ui.add_space(4.0);
                            }
                            ui.add_space(8.0);
                            ui.label(RichText::new("QRDrop").font(semibold(32.0)).color(pal.accent));
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Gửi tệp bằng ánh sáng",
                                    "Send files with light"
                                ))
                                .font(semibold(23.0))
                                .color(pal.text),
                            );
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Không cần Internet, Wi-Fi, Bluetooth hay cáp — chỉ cần màn hình và camera.",
                                    "No Internet, Wi-Fi, Bluetooth or cable — just a screen and a camera."
                                ))
                                .size(14.0)
                                .color(pal.muted),
                            );
                            ui.add_space(12.0);
                            if primary_button(
                                ui,
                                &pal,
                                tr!(lang, "Chọn tệp để chia sẻ", "Choose a file to share"),
                            )
                            .clicked()
                            {
                                pick = true;
                            }
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "hoặc kéo thả tệp vào cửa sổ này",
                                    "or drop a file into this window"
                                ))
                                .size(12.5)
                                .color(pal.muted),
                            );
                            ui.add_space(8.0);
                            let host_label = if host_running {
                                tr!(
                                    lang,
                                    "Trang nhận web · đang chạy (xem QR)",
                                    "Web receiver · live (show QR)"
                                )
                            } else if host_active {
                                tr!(
                                    lang,
                                    "Trang nhận web · đang mở…",
                                    "Web receiver · starting…"
                                )
                            } else {
                                tr!(
                                    lang,
                                    "Tự host trang nhận web (Cloudflare Tunnel)",
                                    "Host web receiver (Cloudflare Tunnel)"
                                )
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(host_label)
                                            .font(semibold(14.0))
                                            .color(pal.accent),
                                    )
                                    .fill(pal.notice_bg)
                                    .stroke(Stroke::new(1.0_f32, pal.accent))
                                    .min_size(Vec2::new(0.0, 34.0)),
                                )
                                .on_hover_text(tr!(
                                    lang,
                                    "Mở trang nhận trên điện thoại bằng QR qua HTTPS, không cần cài APK",
                                    "Open the receiver on a phone via an HTTPS QR, no APK install needed"
                                ))
                                .clicked()
                            {
                                open_host = true;
                            }
                            ui.add_space(12.0);

                            ui.columns(3, |cols| {
                                let steps: [(&str, &str); 3] = if lang.is_en() {
                                    [
                                        (
                                            "1 · Pick a file",
                                            "Files 5–10 MB (up to 256 MB). You can adjust the QR count, speed and countdown before starting.",
                                        ),
                                        (
                                            "2 · Aim the camera",
                                            "Open QRDrop Receiver on the phone — the APK starts the camera automatically; on an HTML or hosted web receiver press Start camera.",
                                        ),
                                        (
                                            "3 · Scan all codes",
                                            "Default is 4 codes (2×2); choose 1, 2, 4 or 6. The phone scans them all at once — you never pick one — then saves with the original filename.",
                                        ),
                                    ]
                                } else {
                                    [
                                        (
                                            "1 · Chọn tệp",
                                            "Tệp 5–10 MB (tối đa 256 MB). Bạn có thể chỉnh số mã QR, tốc độ và số giây đếm ngược trước khi bắt đầu.",
                                        ),
                                        (
                                            "2 · Hướng camera",
                                            "Mở QRDrop Receiver trên điện thoại — APK tự bật camera; trang HTML hoặc trang web đã host thì bấm Bật camera.",
                                        ),
                                        (
                                            "3 · Quét tất cả mã",
                                            "Mặc định 4 mã (2×2), có thể chọn 1, 2, 4 hoặc 6 mã. Điện thoại tự quét tất cả cùng lúc, không cần chọn mã nào, rồi lưu đúng tên gốc.",
                                        ),
                                    ]
                                };
                                for (col, (title, body)) in cols.iter_mut().zip(steps) {
                                    Frame::NONE
                                        .fill(pal.card)
                                        .corner_radius(10)
                                        .inner_margin(Margin::same(12))
                                        .show(col, |ui| {
                                            ui.set_min_height(108.0);
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                RichText::new(title)
                                                    .font(semibold(15.5))
                                                    .color(pal.text),
                                            );
                                            ui.add_space(3.0);
                                            ui.label(RichText::new(body).size(12.5).color(pal.muted));
                                        });
                                }
                            });

                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Không cần chọn mã nào: cả lưới là một tệp. Càng ít mã, mỗi mã càng to nhưng truyền càng chậm. Mặc định 4 mã (2×2) phù hợp tệp 5–10 MB.",
                                    "No need to pick a code: the whole grid is one file. Fewer codes mean larger modules but slower transfer. The default 4 codes (2×2) suits 5–10 MB files."
                                ))
                                .size(12.5)
                                .color(pal.muted),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Chọn tệp xong, ứng dụng tự phóng to, hiện màn hình chuẩn bị có thanh tiến trình và kết quả sau khi phát xong. Nút “< Quay lại” hoặc Esc luôn đưa bạn về màn hình này.",
                                    "After you pick a file, the app maximizes, shows a preparation screen with a progress bar and a result when done. “< Back” or Esc always returns to this screen."
                                ))
                                .size(12.5)
                                .color(pal.muted),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(credit_text())
                                    .font(semibold(13.5))
                                    .color(pal.accent),
                            );
                        },
                    );
                });
            });
        });
        if dismiss_error {
            self.error = None;
        }
        if open_host {
            self.show_host = true;
        }
        if pick {
            self.pick_file();
        }
    }

    // ---------- Share screen ----------

    fn share_top_bar(&mut self, ctx: &egui::Context) {
        let Some(info) = self.file_info() else {
            return;
        };
        let lang = self.lang;
        let pal = self.palette();
        let running = self.running;
        let countdown_active = self.countdown.is_some();
        let result_shown = self.result.is_some();
        let maximized = self.maximized;
        let cfg = self.grid_config();
        let source_done = self.progress_info().map(|p| p.source_done).unwrap_or(false);
        let status = if result_shown {
            tr!(lang, "Đã phát xong", "Transmission complete").to_string()
        } else if running {
            if source_done {
                tr!(
                    lang,
                    "Đã phát đủ 100% · đang bù mã",
                    "100% source sent · sending repairs"
                )
                .to_string()
            } else {
                tf!(lang,
                        "Đang phát · {} mã · {} fps",
                        "Sending · {} codes · {} fps", cfg.count(),
                    self.fps)
            }
        } else if countdown_active {
            tf!(lang,
                    "Chuẩn bị… · {} mã",
                    "Preparing… · {} codes", cfg.count())
        } else {
            tf!(lang, "Tạm dừng · {} mã", "Paused · {} codes", cfg.count())
        };
        let status_color = if result_shown || running {
            pal.accent
        } else if countdown_active {
            pal.warn
        } else {
            pal.muted
        };

        let mut back = false;
        let mut pause = false;
        let mut start_now = false;
        let mut resume = false;
        let mut finish = false;
        let mut toggle_max = false;

        let frame = Frame::NONE
            .fill(pal.panel)
            .inner_margin(Margin::symmetric(14, 7));
        egui::TopBottomPanel::top("share_top")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(tr!(lang, "< Quay lại", "< Back")).strong(),
                        ))
                        .on_hover_text(tr!(
                            lang,
                            "Về màn hình chính (Esc)",
                            "Back to the home screen (Esc)"
                        ))
                        .clicked()
                    {
                        back = true;
                    }
                    ui.label(
                        RichText::new(ellipsize(&info.filename, 26))
                            .font(semibold(16.0))
                            .color(pal.text),
                    );
                    ui.label(RichText::new(status).size(12.5).color(status_color));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if maximized {
                                tr!(lang, "Thu nhỏ (F11)", "Restore (F11)")
                            } else {
                                tr!(lang, "Phóng to (F11)", "Maximize (F11)")
                            })
                            .clicked()
                        {
                            toggle_max = true;
                        }
                        if !result_shown {
                            if running {
                                if source_done
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr!(lang, "Kết thúc", "Finish"))
                                                    .strong()
                                                    .color(pal.accent_dark),
                                            )
                                            .fill(pal.accent),
                                        )
                                        .on_hover_text(tr!(
                                            lang,
                                            "Dừng phát và xem kết quả",
                                            "Stop sending and view the result"
                                        ))
                                        .clicked()
                                {
                                    finish = true;
                                }
                                if ui
                                    .button(tr!(lang, "Tạm dừng", "Pause"))
                                    .on_hover_text(tr!(
                                        lang,
                                        "Tạm dừng phát (Space)",
                                        "Pause sending (Space)"
                                    ))
                                    .clicked()
                                {
                                    pause = true;
                                }
                            } else if countdown_active {
                                if ui
                                    .button(tr!(lang, "Bắt đầu ngay", "Start now"))
                                    .clicked()
                                {
                                    start_now = true;
                                }
                            } else if ui.button(tr!(lang, "Tiếp tục", "Resume")).clicked() {
                                resume = true;
                            }
                        }
                    });
                });
            });

        if back {
            self.back_to_home(ctx);
            return;
        }
        if toggle_max {
            self.toggle_maximize(ctx);
        }
        if finish {
            self.finish_share();
        } else if pause {
            self.pause();
        } else if start_now {
            self.start_now();
        } else if resume {
            self.begin_countdown();
        }
    }

    fn share_progress_bar(&mut self, ctx: &egui::Context) {
        let Some(prog) = self.progress_info() else {
            return;
        };
        let lang = self.lang;
        let pal = self.palette();
        let cfg = self.grid_config();
        let pct = (prog.fraction * 100.0).floor().min(100.0) as u32;
        let module_px = self.last_module_px;
        let text = if prog.source_done {
            tf!(lang,
                    "Đã phát xong 100% dữ liệu gốc ({} khối nguồn) · đang gửi {} mã bù · kiểm tra điện thoại!",
                    "100% of source data sent ({} source blocks) · {} repair codes sent · check your phone!", prog.k, prog.repair_symbols)
        } else {
            let remaining_symbols = prog.k.saturating_sub(prog.sent_source as usize);
            let secs = remaining_symbols as f64 / (cfg.count() as f64 * self.fps.max(1) as f64);
            let duration = fmt_duration(secs, lang.is_en());
            let mut s = tf!(lang,
                    "Đang phát {pct}% dữ liệu gốc · {sent}/{k} khối · còn ~{dur}",
                    "Sending {pct}% of source data · {sent}/{k} blocks · ~{dur} left", pct = pct,
                sent = prog.sent_source,
                k = prog.k,
                dur = duration);
            if module_px > 0 {
                s.push_str(&format!(" · {module_px} px/module"));
                if module_px < 3 {
                    s.push_str(tr!(
                        lang,
                        " (mã nhỏ — nên giảm số mã)",
                        " (small codes — reduce the count)"
                    ));
                }
            }
            s
        };
        let bar_color = if prog.source_done { pal.accent } else { pal.bar_blue };
        let text_color = if prog.source_done { pal.accent } else { pal.text };
        let frame = Frame::NONE
            .fill(pal.panel)
            .inner_margin(Margin::symmetric(14, 5));
        egui::TopBottomPanel::top("progress")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::ProgressBar::new(if prog.source_done { 1.0 } else { prog.fraction })
                            .desired_width(360.0)
                            .desired_height(14.0)
                            .fill(bar_color)
                            .text(format!("{pct}%")),
                    );
                    ui.label(RichText::new(text).size(12.5).color(text_color));
                });
            });
    }

    fn share_prep(&mut self, ctx: &egui::Context) {
        let Some(info) = self.file_info() else {
            return;
        };
        let lang = self.lang;
        let pal = self.palette();
        let cfg = self.grid_config();
        let now = Instant::now();
        let remaining_secs = self.countdown.map(|deadline| {
            let r = deadline.saturating_duration_since(now);
            r.as_secs() + u64::from(r.subsec_millis() > 0)
        });
        let prog = self.progress_info();
        let has_progress = self.next_esi > 0;
        let source_done = prog.map(|p| p.source_done).unwrap_or(false);
        let err = self.error.clone();
        let notice = self.notice.clone();
        let est = self.estimate_seconds(info.payload);
        let est_text = fmt_duration(est, lang.is_en());
        let total_codes = cfg.count();
        let cols = cfg.cols;
        let rows = cfg.rows;
        let offered_kb = (cfg.offered_bytes_per_sec(self.fps) / 1024.0).round();
        let enc_badge = match info.encoding {
            Encoding::Gzip => tf!(lang, "gzip · tiết kiệm {}", "gzip · saved {}", fmt_bytes(info.saved as u64)),
            Encoding::Raw => tr!(
                lang,
                "không nén thêm",
                "not compressed further"
            )
            .to_string(),
        };
        let file_line = tf!(lang,
                "{} gốc -> {} truyền · {} · ước tính {}",
                "{} original -> {} sent · {} · est. {}", fmt_bytes(info.original as u64),
            fmt_bytes(info.payload as u64),
            enc_badge,
            est_text);
        let config_line = tf!(lang,
                "Đang đặt: {total_codes} mã ({cols}×{rows}) · {fps} fps · ~{kb} KB/s · {detail}",
                "Current: {total_codes} codes ({cols}×{rows}) · {fps} fps · ~{kb} KB/s · {detail}", total_codes = total_codes,
            cols = cols,
            rows = rows,
            fps = self.fps,
            kb = offered_kb,
            detail = tf!(
                lang,
                "lưới {cols}×{rows} = {total_codes} mã QR v30",
                "{cols}×{rows} grid = {total_codes} QR codes v30",
                cols = cols,
                rows = rows,
                total_codes = total_codes
            ));
        let explain = tf!(lang,
                "Màn hình sẽ phát lưới {cols}×{rows} gồm {n} mã QR. Cả {n} mã là {n} phần của cùng một tệp — điện thoại tự quét tất cả cùng lúc. Bạn không cần chọn mã nào; chỉ cần đưa toàn bộ lưới vào khung hình và giữ máy chắc tay.",
                "The screen will show a {cols}×{rows} grid of {n} QR codes. All {n} codes are {n} parts of one file — the phone scans them all at once. You never pick a code; just fit the whole grid in the camera view and hold steady.", cols = cols,
            rows = rows,
            n = total_codes);
        let cd = self.countdown_secs;
        let primary_label: String = if remaining_secs.is_some() || (cd == 0 && !has_progress) {
            tr!(lang, "Bắt đầu ngay", "Start now").to_string()
        } else if cd == 0 {
            tr!(lang, "Bắt đầu", "Start").to_string()
        } else {
            tf!(lang, "Tiếp tục ({} giây)", "Resume ({} s)", cd)
        };
        let heading = if remaining_secs.is_some() {
            if has_progress {
                tr!(lang, "Tiếp tục phát mã QR", "Resume QR transmission")
            } else {
                tr!(lang, "Chuẩn bị phát mã QR", "Ready to send QR codes")
            }
        } else {
            tr!(lang, "Sẵn sàng phát", "Ready to send")
        };
        let sub = if remaining_secs.is_some() {
            tr!(
                lang,
                "Hướng camera điện thoại vào màn hình ngay bây giờ.",
                "Aim the phone camera at the screen now."
            )
            .to_string()
        } else if has_progress {
            if cd == 0 {
                tr!(
                    lang,
                    "Phiên hiện tại được giữ nguyên; bấm Bắt đầu để phát tiếp ngay.",
                    "The current session is kept; press Start to continue immediately."
                )
                .to_string()
            } else {
                tf!(lang,
                        "Phiên hiện tại được giữ nguyên; bấm Tiếp tục để phát tiếp sau {cd} giây đếm ngược.",
                        "The current session is kept; press Resume to continue after a {cd}-second countdown.", cd = cd)
            }
        } else if cd == 0 {
            tr!(
                lang,
                "Bấm Bắt đầu để phát ngay (đếm ngược đang đặt 0 giây).",
                "Press Start to send immediately (countdown is set to 0 s)."
            )
            .to_string()
        } else {
            tf!(lang,
                    "Bấm Tiếp tục để bắt đầu sau {cd} giây đếm ngược.",
                    "Press Resume to start after a {cd}-second countdown.", cd = cd)
        };

        let mut start_now = false;
        let mut resume = false;
        let mut restart = false;
        let mut finish = false;
        let mut dismiss_error = false;
        let mut chosen_count = self.qr_count;
        let mut chosen_fps = self.fps;
        let mut chosen_cd = self.countdown_secs;

        let frame = Frame::NONE.fill(pal.bg).inner_margin(Margin::symmetric(20, 10));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let avail = ui.available_width();
                let content_w = (avail - 24.0).clamp(320.0, 900.0);
                ui.horizontal(|ui| {
                    ui.add_space(((avail - content_w) * 0.5).max(0.0));
                    ui.allocate_ui_with_layout(
                        Vec2::new(content_w, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            if let Some(e) = &err {
                                Frame::NONE
                                    .fill(pal.error_bg)
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(12, 7))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(e).color(pal.error));
                                            if ui
                                                .small_button(tr!(lang, "Ẩn", "Hide"))
                                                .clicked()
                                            {
                                                dismiss_error = true;
                                            }
                                        });
                                    });
                                ui.add_space(4.0);
                            }

                            ui.add_space(2.0);
                            ui.label(RichText::new(heading).font(semibold(25.0)).color(pal.text));
                            if let Some(secs) = remaining_secs {
                                ui.label(
                                    RichText::new(tr!(lang, "Bắt đầu sau", "Starting in"))
                                        .size(13.0)
                                        .color(pal.muted),
                                );
                                ui.label(
                                    RichText::new(secs.to_string())
                                        .font(semibold(54.0))
                                        .color(pal.accent),
                                );
                                ui.label(RichText::new(&sub).size(13.5).color(pal.muted));
                            } else {
                                ui.label(RichText::new(&sub).size(13.5).color(pal.muted));
                            }
                            ui.add_space(8.0);

                            Frame::NONE
                                .fill(pal.card)
                                .corner_radius(10)
                                .inner_margin(Margin::same(13))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        ui.label(
                                            RichText::new(&info.filename)
                                                .font(semibold(16.5))
                                                .color(pal.text),
                                        );
                                        ui.label(
                                            RichText::new(&file_line).size(12.5).color(pal.muted),
                                        );
                                    });
                                });

                            ui.add_space(8.0);
                            Frame::NONE
                                .fill(pal.card)
                                .corner_radius(10)
                                .inner_margin(Margin::same(13))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        ui.label(
                                            RichText::new(tr!(
                                                lang,
                                                "Tùy chỉnh trước khi bắt đầu",
                                                "Customize before starting"
                                            ))
                                            .font(semibold(16.0))
                                            .color(pal.text),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(tr!(lang, "Số mã QR:", "QR codes:"))
                                                    .color(pal.muted),
                                            );
                                            egui::ComboBox::from_id_salt("qr_count")
                                                .width(128.0)
                                                .selected_text(count_label(chosen_count, lang))
                                                .show_ui(ui, |ui| {
                                                    for c in QrCount::ALL {
                                                        ui.selectable_value(
                                                            &mut chosen_count,
                                                            c,
                                                            count_label(c, lang),
                                                        );
                                                    }
                                                });
                                            ui.label(
                                                RichText::new(tr!(lang, "Tốc độ:", "Speed:"))
                                                    .color(pal.muted),
                                            );
                                            ui.add(
                                                egui::Slider::new(&mut chosen_fps, 10..=30)
                                                    .suffix(" fps")
                                                    .show_value(true),
                                            );
                                            ui.label(
                                                RichText::new(tr!(
                                                    lang,
                                                    "Đếm ngược:",
                                                    "Countdown:"
                                                ))
                                                .color(pal.muted),
                                            );
                                            ui.add(
                                                egui::DragValue::new(&mut chosen_cd)
                                                    .range(0..=MAX_COUNTDOWN_SECS)
                                                    .speed(1)
                                                    .suffix(tr!(lang, " giây", " s")),
                                            );
                                        });
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(&config_line)
                                                .size(12.5)
                                                .color(pal.text),
                                        );
                                        ui.label(
                                            RichText::new(tr!(
                                                lang,
                                                "Càng ít mã, mỗi mã càng to và dễ quét hơn nhưng truyền chậm hơn. Đổi số mã sẽ tạo phiên mới. Đếm ngược 0 giây = bắt đầu ngay.",
                                                "Fewer codes mean larger, easier-to-scan modules but slower transfer. Changing the count starts a new session. 0 s countdown = start immediately."
                                            ))
                                            .size(12.0)
                                            .color(pal.muted),
                                        );
                                    });
                                });

                            ui.add_space(8.0);
                            Frame::NONE
                                .fill(pal.notice_bg)
                                .corner_radius(10)
                                .inner_margin(Margin::same(13))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        ui.label(
                                            RichText::new(tf!(lang,
                                                    "Quét mã nào? Cả {n} mã!",
                                                    "Which code should I scan? All {n}!", n = total_codes))
                                            .font(semibold(16.5))
                                            .color(pal.notice_text),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(RichText::new(&explain).size(13.0).color(pal.text));
                                        ui.add_space(3.0);
                                        ui.label(
                                            RichText::new(tr!(
                                                lang,
                                                "Trên điện thoại: mở QRDrop Receiver (APK tự bật camera) hoặc trang nhận HTML rồi bấm Bật camera. Cả lưới mã nằm trong một khung hình là được.",
                                                "On the phone: open QRDrop Receiver (the APK starts the camera automatically) or the HTML receiver and press Start camera. Keep the whole grid inside the camera view."
                                            ))
                                            .size(12.0)
                                            .color(pal.muted),
                                        );
                                    });
                                });

                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, &pal, &primary_label).clicked() {
                                    if remaining_secs.is_some() || (cd == 0 && !has_progress) {
                                        start_now = true;
                                    } else {
                                        resume = true;
                                    }
                                }
                                if source_done && has_progress {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr!(lang, "Kết thúc", "Finish"))
                                                    .strong()
                                                    .color(pal.accent_dark),
                                            )
                                            .fill(pal.accent),
                                        )
                                        .on_hover_text(tr!(
                                            lang,
                                            "Dừng phát và xem kết quả",
                                            "Stop sending and view the result"
                                        ))
                                        .clicked()
                                    {
                                        finish = true;
                                    }
                                }
                                if has_progress
                                    && ui
                                        .button(tr!(
                                            lang,
                                            "Bắt đầu lại từ đầu",
                                            "Restart from scratch"
                                        ))
                                        .on_hover_text(tr!(
                                            lang,
                                            "Tạo phiên mới, quét lại từ mã đầu tiên",
                                            "Create a new session and scan again from the first code"
                                        ))
                                        .clicked()
                                {
                                    restart = true;
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Nút “< Quay lại” (hoặc Esc) luôn ở góc trên để về màn hình chính. Space: tạm dừng / tiếp tục. F11: phóng to / thu nhỏ.",
                                    "The “< Back” button (or Esc) is always at the top to return home. Space: pause / resume. F11: maximize / restore."
                                ))
                                .size(12.0)
                                .color(pal.muted),
                            );
                            ui.label(
                                RichText::new(credit_text())
                                    .size(12.0)
                                    .color(pal.accent),
                            );
                            if let Some(n) = &notice {
                                ui.add_space(3.0);
                                ui.label(RichText::new(n).size(12.5).color(pal.warn));
                            }
                        },
                    );
                });
            });
        });

        if dismiss_error {
            self.error = None;
        }
        if chosen_fps != self.fps {
            self.apply_fps(chosen_fps);
        }
        if chosen_cd != self.countdown_secs {
            self.apply_countdown_secs(chosen_cd);
        }
        if chosen_count != self.qr_count {
            self.apply_count(chosen_count);
        }
        if finish {
            self.finish_share();
        } else if start_now {
            self.start_now();
        } else if resume {
            self.begin_countdown();
        } else if restart {
            self.restart_from_scratch();
        }
    }

    fn share_qr(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let pal = self.palette();
        let tex_info = self.texture.as_ref().map(|t| (t.id(), t.size()));
        let mut module_px = 0u32;
        let frame = Frame::NONE.fill(pal.bg).inner_margin(Margin::symmetric(12, 8));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let available = ui.available_size();
            if available.x < 80.0 || available.y < 80.0 {
                return;
            }
            let (rect, _) = ui.allocate_exact_size(available, Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 10.0, pal.qr_panel);
            painter.rect_stroke(
                rect,
                10.0,
                Stroke::new(1.0_f32, pal.qr_border),
                egui::StrokeKind::Inside,
            );
            let inner = rect.shrink(8.0);
            if inner.width() < 40.0 || inner.height() < 40.0 {
                return;
            }
            if let Some((tex_id, [w, h])) = tex_info {
                let ppp = ui.ctx().pixels_per_point().max(0.1);
                let px_per_module = ((inner.width() * ppp) / w as f32)
                    .min((inner.height() * ppp) / h as f32)
                    .floor()
                    .max(1.0);
                let mut dest_size = Vec2::new(
                    w as f32 * px_per_module / ppp,
                    h as f32 * px_per_module / ppp,
                );
                dest_size.x = dest_size.x.min(inner.width());
                dest_size.y = dest_size.y.min(inner.height());
                let dest = egui::Rect::from_center_size(inner.center(), dest_size);
                painter.image(
                    tex_id,
                    dest,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                module_px = px_per_module.round() as u32;
            } else {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    tr!(lang, "Đang tạo mã QR…", "Generating QR codes…"),
                    FontId::proportional(18.0),
                    Color32::from_rgb(30, 41, 59),
                );
            }
        });
        self.last_module_px = module_px;
    }

    fn share_result(&mut self, ctx: &egui::Context) {
        let Some(r) = self.result.clone() else {
            return;
        };
        let lang = self.lang;
        let pal = self.palette();
        let mut home = false;
        let mut replay = false;
        let mut repair = false;
        let enc_text = match r.encoding {
            Encoding::Gzip => tf!(lang, "gzip · tiết kiệm {}", "gzip · saved {}", fmt_bytes(r.saved as u64)),
            Encoding::Raw => tr!(
                lang,
                "không nén thêm",
                "not compressed further"
            )
            .to_string(),
        };
        let elapsed = fmt_duration(r.play_secs, lang.is_en());
        let px_text = if r.module_px > 0 {
            format!("{} px/module", r.module_px)
        } else {
            "—".to_string()
        };
        let frame = Frame::NONE.fill(pal.bg).inner_margin(Margin::symmetric(20, 12));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let avail = ui.available_width();
                let content_w = (avail - 24.0).clamp(320.0, 860.0);
                ui.horizontal(|ui| {
                    ui.add_space(((avail - content_w) * 0.5).max(0.0));
                    ui.allocate_ui_with_layout(
                        Vec2::new(content_w, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Đã phát xong tệp",
                                    "Transmission complete"
                                ))
                                .font(semibold(28.0))
                                .color(pal.accent),
                            );
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "Toàn bộ dữ liệu gốc đã được phát lên màn hình (100%).",
                                    "All source data has been shown on screen (100%)."
                                ))
                                .size(14.0)
                                .color(pal.text),
                            );
                            ui.add_space(12.0);

                            Frame::NONE
                                .fill(pal.card)
                                .corner_radius(10)
                                .inner_margin(Margin::same(15))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        ui.label(
                                            RichText::new(&r.filename)
                                                .font(semibold(18.0))
                                                .color(pal.text),
                                        );
                                        ui.label(
                                            RichText::new(tf!(lang,
                                                    "{} gốc -> {} truyền · {}",
                                                    "{} original -> {} sent · {}", fmt_bytes(r.original_len as u64),
                                                fmt_bytes(r.payload_len as u64),
                                                enc_text))
                                            .size(13.0)
                                            .color(pal.muted),
                                        );
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(tf!(lang,
                                                    "Đã phát {} symbol: {} khối nguồn + {} mã bù · {} mã QR mỗi khung ({}) · {}×{} · {} fps",
                                                    "Sent {} symbols: {} source blocks + {} repair codes · {} QR codes per frame ({}) · {}×{} · {} fps", r.sent_symbols,
                                                r.source_blocks,
                                                r.repair_symbols,
                                                r.count,
                                                px_text,
                                                r.cols,
                                                r.rows,
                                                r.fps))
                                            .size(13.0)
                                            .color(pal.text),
                                        );
                                        ui.label(
                                            RichText::new(tf!(lang,
                                                    "Thời gian phát (không tính lúc chờ/tạm dừng): {}",
                                                    "Sending time (excluding countdown/pauses): {}", elapsed))
                                            .size(13.0)
                                            .color(pal.muted),
                                        );
                                    });
                                });

                            ui.add_space(10.0);
                            Frame::NONE
                                .fill(pal.notice_bg)
                                .corner_radius(10)
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        ui.label(
                                            RichText::new(tr!(
                                                lang,
                                                "Kiểm tra trên điện thoại: ứng dụng nhận sẽ báo “Đã lưu <tên tệp>” khi xong.",
                                                "Check the phone: the receiver will show “Saved <filename>” when done."
                                            ))
                                            .size(13.5)
                                            .color(pal.text),
                                        );
                                        ui.add_space(3.0);
                                        ui.label(
                                            RichText::new(tr!(
                                                lang,
                                                "Lưu ý: truyền qua camera là một chiều — máy tính không nhận được tín hiệu xác nhận từ điện thoại. Kết quả này xác nhận phía gửi đã phát đủ 100% dữ liệu gốc. Nếu điện thoại chưa báo lưu xong, hãy bấm “Tiếp tục phát bù” và giữ camera thêm vài giây.",
                                                "Note: the camera link is one-way — the PC cannot receive an acknowledgement from the phone. This result confirms that the sender displayed 100% of the source data. If the phone has not reported a saved file yet, press “Send more repair codes” and keep the camera aimed for a few more seconds."
                                            ))
                                            .size(12.5)
                                            .color(pal.muted),
                                        );
                                    });
                                });

                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                if primary_button(
                                    ui,
                                    &pal,
                                    tr!(lang, "Về màn hình chính", "Back to home"),
                                )
                                .clicked()
                                {
                                    home = true;
                                }
                                if ui
                                    .button(tr!(lang, "Phát lại từ đầu", "Send again"))
                                    .clicked()
                                {
                                    replay = true;
                                }
                                if ui
                                    .button(tr!(
                                        lang,
                                        "Tiếp tục phát bù",
                                        "Send more repair codes"
                                    ))
                                    .clicked()
                                {
                                    repair = true;
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr!(
                                    lang,
                                    "“Tiếp tục phát bù” sẽ phát thêm mã sửa lỗi cho các khung điện thoại bị lỡ, sau một đếm ngược ngắn.",
                                    "“Send more repair codes” streams extra error-correction symbols for frames the phone missed, after a short countdown."
                                ))
                                .size(12.0)
                                .color(pal.muted),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(credit_text())
                                    .size(12.5)
                                    .color(pal.accent),
                            );
                        },
                    );
                });
            });
        });

        if home {
            self.back_to_home(ctx);
        } else if replay {
            self.restart_from_scratch();
        } else if repair {
            self.result = None;
            self.begin_countdown();
        }
    }
}

impl eframe::App for QrDropApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_dropped(ctx);
        self.handle_keys(ctx);
        self.poll_host(ctx);
        self.sync_window_state(ctx);

        if self.auto_maximize {
            self.auto_maximize_wait = self.auto_maximize_wait.saturating_add(1);
            if self.auto_maximize_wait >= 2 {
                self.auto_maximize = false;
                self.adapt_count_to_monitor(ctx);
                if !self.maximized {
                    self.set_maximized(ctx, true);
                }
            } else {
                ctx.request_repaint();
            }
        }

        if self.maximize_retries > 0 {
            match ctx.input(|i| i.viewport().maximized) {
                Some(actual) if actual == self.maximized => self.maximize_retries = 0,
                _ => {
                    self.maximize_retries -= 1;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.maximized));
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
            }
        }

        if self.prepared.is_some() && self.result.is_none() {
            if let Some(deadline) = self.countdown {
                let now = Instant::now();
                if now >= deadline {
                    self.start_now();
                } else {
                    let wait = (deadline - now).min(Duration::from_millis(100));
                    ctx.request_repaint_after(wait);
                }
            }
        }

        if self.running && self.result.is_none() {
            let now = Instant::now();
            let due = self.next_due.map_or(true, |d| now >= d);
            if due {
                if self.render_frame(ctx) {
                    let interval = Duration::from_secs_f64(1.0 / self.fps.max(1) as f64);
                    let base = self.next_due.unwrap_or(now);
                    let mut next = base + interval;
                    if next <= now {
                        next = now + interval;
                    }
                    self.next_due = Some(next);
                }
            }
            if let Some(due) = self.next_due {
                ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
            }
        }

        if self.prepared.is_none() && self.show_host {
            self.host_top_bar(ctx);
            if self.prepared.is_none() {
                self.host_screen(ctx);
            }
            if self.prepared.is_none() {
                return;
            }
        }

        if self.prepared.is_some() {
            self.share_top_bar(ctx);
            if self.prepared.is_none() {
                self.home_top_bar(ctx);
                self.home_bottom_bar(ctx);
                self.welcome(ctx);
                return;
            }
            if self.result.is_some() {
                self.share_result(ctx);
            } else if self.running {
                self.share_progress_bar(ctx);
                self.share_qr(ctx);
            } else {
                self.share_prep(ctx);
            }
        } else {
            self.home_top_bar(ctx);
            self.home_bottom_bar(ctx);
            self.welcome(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_count_scales_with_window_size() {
        assert_eq!(
            auto_count_for_size(Vec2::new(1536.0, 793.0)),
            QrCount::Four
        );
        assert_eq!(
            auto_count_for_size(Vec2::new(1000.0, 640.0)),
            QrCount::Two
        );
        assert_eq!(
            auto_count_for_size(Vec2::new(680.0, 480.0)),
            QrCount::One
        );
    }
}
