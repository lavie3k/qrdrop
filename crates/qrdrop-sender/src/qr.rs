//! QR grid renderer for qbeam v3 frames.
//!
//! Every frame is a cols x rows grid of QR codes, encoded in byte mode at ECC level L with
//! fixed mask 2 (same choice as qbeam's sender: skips the 8-mask search, ~10x faster and no
//! decode loss), and a 4-module quiet zone per code. The composite image is uploaded at one
//! pixel per module so the GPU scales it crisply with nearest-neighbour sampling.
//!
//! The user chooses how many QR codes are shown at once:
//!   1 code  -> 1x1 grid, 1 row of modules
//!   2 codes -> 2x1 grid, 1 row of modules
//!   4 codes -> 2x2 grid (default)
//!   6 codes -> 3x2 grid (fastest)
//! All codes belong to the same transfer; the receiver scans them together.

use eframe::egui;
use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};

pub const QR_ECC: QrCodeEcc = QrCodeEcc::Low;
pub const QR_MASK: u8 = 2;
pub const QR_VERSION: u8 = 30;

/// Byte capacities at ECC L, ISO/IEC 18004 (same table as qbeam web/sender_app.js).
#[cfg(test)]
const CAP_L_V25: usize = 1273;
const CAP_L_V30: usize = 1732;

/// Number of QR codes displayed on screen at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QrCount {
    One,
    Two,
    Four,
    Six,
}

impl QrCount {
    pub const ALL: [QrCount; 4] = [QrCount::One, QrCount::Two, QrCount::Four, QrCount::Six];

    pub fn count(self) -> usize {
        match self {
            QrCount::One => 1,
            QrCount::Two => 2,
            QrCount::Four => 4,
            QrCount::Six => 6,
        }
    }

    pub fn cols(self) -> usize {
        match self {
            QrCount::One => 1,
            QrCount::Two => 2,
            QrCount::Four => 2,
            QrCount::Six => 3,
        }
    }

    pub fn rows(self) -> usize {
        match self {
            QrCount::One => 1,
            QrCount::Two => 1,
            QrCount::Four => 2,
            QrCount::Six => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            QrCount::One => "1 mã · 1×1",
            QrCount::Two => "2 mã · 2×1",
            QrCount::Four => "4 mã · 2×2",
            QrCount::Six => "6 mã · 3×2",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GridConfig {
    pub cols: usize,
    pub rows: usize,
    pub qr_version: u8,
    pub t: usize,
}

impl GridConfig {
    pub fn for_count(count: QrCount) -> Self {
        Self {
            cols: count.cols(),
            rows: count.rows(),
            qr_version: QR_VERSION,
            t: CAP_L_V30 - qrdrop_core::OVERHEAD_BYTES,
        }
    }

    pub fn count(&self) -> usize {
        self.cols * self.rows
    }

    pub fn offered_bytes_per_sec(&self, fps: u32) -> f64 {
        (self.count() * self.t) as f64 * fps as f64
    }
}

/// Encode one framed byte string as a QR code using the fixed mask and chosen version.
pub fn encode_qr(data: &[u8], version: u8) -> Result<QrCode, String> {
    let segments = [QrSegment::make_bytes(data)];
    let v = Version::new(version);
    QrCode::encode_segments_advanced(
        &segments,
        QR_ECC,
        v,
        v,
        Some(Mask::new(QR_MASK)),
        false,
    )
    .map_err(|e| format!("dữ liệu không vừa mã QR v{version}: {e:?}"))
}

/// Render a standalone QR code (auto version, ECC Medium, 4-module quiet zone) for a URL such
/// as the hosted receiver page. `scale` is output pixels per module; 8 gives a crisp ~330 px
/// image that egui displays with nearest-neighbour sampling.
pub fn url_qr_color_image(text: &str, scale: usize) -> Result<egui::ColorImage, String> {
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium)
        .map_err(|e| format!("URL không vừa mã QR: {e:?}"))?;
    let n = qr.size() as usize;
    let border = 4usize;
    let scale = scale.max(1);
    let total = (n + 2 * border) * scale;
    let mut pixels = vec![255u8; total * total * 4];
    for y in 0..n {
        for x in 0..n {
            if qr.get_module(x as i32, y as i32) {
                let px0 = (x + border) * scale;
                let py0 = (y + border) * scale;
                for dy in 0..scale {
                    let row = (py0 + dy) * total;
                    for dx in 0..scale {
                        let p = 4 * (row + px0 + dx);
                        pixels[p] = 0;
                        pixels[p + 1] = 0;
                        pixels[p + 2] = 0;
                    }
                }
            }
        }
    }
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [total, total],
        &pixels,
    ))
}

/// Composite RGBA image of all QR tiles at 1 pixel per module (including quiet zones).
pub struct QrGrid {
    pub cols: usize,
    pub rows: usize,
    pub qr_size: usize,
    pub cell: usize,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl QrGrid {
    pub fn new(cfg: &GridConfig) -> Self {
        let qr_size = 17 + 4 * cfg.qr_version as usize;
        let cell = qr_size + 8; // 4-module quiet zone on every side
        let width = cfg.cols * cell;
        let height = cfg.rows * cell;
        Self {
            cols: cfg.cols,
            rows: cfg.rows,
            qr_size,
            cell,
            width,
            height,
            pixels: vec![255u8; width * height * 4],
        }
    }

    pub fn clear(&mut self) {
        self.pixels.fill(255);
    }

    /// Draw one QR into grid slot `tile` (row-major). QR must have `self.qr_size` modules.
    pub fn draw_qr(&mut self, tile: usize, qr: &QrCode) {
        debug_assert_eq!(qr.size() as usize, self.qr_size);
        debug_assert!(tile < self.cols * self.rows);
        let tx = tile % self.cols;
        let ty = tile / self.cols;
        let x0 = tx * self.cell + 4;
        let y0 = ty * self.cell + 4;
        let n = self.qr_size;
        for y in 0..n {
            let row_base = (y0 + y) * self.width;
            for x in 0..n {
                if qr.get_module(x as i32, y as i32) {
                    let p = 4 * (row_base + x0 + x);
                    self.pixels[p] = 0;
                    self.pixels[p + 1] = 0;
                    self.pixels[p + 2] = 0;
                }
            }
        }
    }

    pub fn color_image(&self) -> egui::ColorImage {
        egui::ColorImage::from_rgba_unmultiplied([self.width, self.height], &self.pixels)
    }

    /// Greyscale buffer (0 = black, 255 = white), exposed for the QR round-trip test.
    #[cfg(test)]
    pub fn greyscale(&self) -> Vec<u8> {
        self.pixels.chunks_exact(4).map(|p| p[0]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qrdrop_core::{encode_code, prepare_bytes, Encoder, Encoding, OVERHEAD_BYTES};

    fn roundtrip_grid(count: QrCount, file: &[u8]) -> Vec<Vec<u8>> {
        let cfg = GridConfig::for_count(count);
        let prepared = prepare_bytes("test.bin", file).unwrap();
        let enc = Encoder::new(&prepared.container, cfg.t).unwrap();
        let mut grid = QrGrid::new(&cfg);
        grid.clear();
        let session = 0x1234_5678;
        for tile in 0..cfg.count() {
            let esi = (cfg.count() + tile) as u32; // repair symbols exercise dense coefficients
            let symbol = enc.symbol(esi as u64);
            let code =
                encode_code(session, prepared.container.len(), cfg.t, esi, &symbol, 0).unwrap();
            let qr = encode_qr(&code, cfg.qr_version).unwrap();
            grid.draw_qr(tile, &qr);
        }
        let grey = grid.greyscale();
        // rqrr's multi-symbol detector is flaky on a tiled image, so validate each grid slot
        // independently at 3 px/module (a camera-like scale; its finder-pattern scan cannot run
        // at 1 px/module). This still exercises tile offsets, quiet zones and every pixel of the
        // composite buffer.
        const SCALE: usize = 3;
        let cell = grid.cell;
        let mut decoded = Vec::new();
        for tile in 0..cfg.count() {
            let tx = (tile % grid.cols) * cell;
            let ty = (tile / grid.cols) * cell;
            let sw = cell * SCALE;
            let sh = cell * SCALE;
            let mut img = rqrr::PreparedImage::prepare_from_greyscale(sw, sh, |x, y| {
                grey[(ty + y / SCALE) * grid.width + (tx + x / SCALE)]
            });
            let grids = img.detect_grids();
            assert_eq!(grids.len(), 1, "tile {tile} must be detectable");
            let mut out = Vec::new();
            grids[0]
                .decode_to(&mut out)
                .unwrap_or_else(|e| panic!("tile {tile} failed to decode: {e:?}"));
            decoded.push(out);
        }
        decoded
    }

    #[test]
    fn count_layouts_are_correct() {
        assert_eq!(QrCount::One.cols() * QrCount::One.rows(), 1);
        assert_eq!(QrCount::Two.cols(), 2);
        assert_eq!(QrCount::Two.rows(), 1);
        assert_eq!(QrCount::Four.cols() * QrCount::Four.rows(), 4);
        assert_eq!(QrCount::Six.cols() * QrCount::Six.rows(), 6);
        let cfg = GridConfig::for_count(QrCount::Four);
        assert_eq!(cfg.qr_version, QR_VERSION);
        assert_eq!(cfg.t + OVERHEAD_BYTES, CAP_L_V30);
    }

    #[test]
    fn qr_roundtrip_all_counts_binary_frames() {
        // Incompressible file: the container stays large and every frame carries dense binary
        // symbol data across all 256 byte values (also exercises the raw/no-gzip path).
        let mut file = Vec::with_capacity(50_000);
        let mut x = 0x243f_6a88_85a3_08d3u64;
        while file.len() < 50_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            file.extend_from_slice(&((x >> 32) as u32).to_le_bytes());
        }
        file.truncate(50_000);

        for count in QrCount::ALL {
            let cfg = GridConfig::for_count(count);
            assert_eq!(
                cfg.t + OVERHEAD_BYTES,
                match cfg.qr_version {
                    25 => CAP_L_V25,
                    30 => CAP_L_V30,
                    v => panic!("unexpected version {v}"),
                }
            );
            let decoded = roundtrip_grid(count, &file);
            assert_eq!(
                decoded.len(),
                cfg.count(),
                "{count:?}: all tiles must decode"
            );
            // Every decoded QR must be a valid qbeam frame with the expected session and a unique ESI.
            let mut esis = std::collections::HashSet::new();
            for bytes in decoded {
                match qrdrop_core::parse_code(&bytes) {
                    qrdrop_core::ParseCode::Code(p) => {
                        assert_eq!(p.session, 0x1234_5678);
                        assert_eq!(p.t, cfg.t);
                        assert_eq!(p.symbol.len(), cfg.t);
                        assert!(esis.insert(p.esi), "duplicate ESI {}", p.esi);
                    }
                    other => panic!("{count:?} produced invalid frame: {other:?}"),
                }
            }
            for tile in 0..cfg.count() {
                let expected_esi = (cfg.count() + tile) as u32;
                assert!(
                    esis.contains(&expected_esi),
                    "{count:?}: missing ESI {expected_esi}"
                );
            }
        }
    }

    #[test]
    fn frame_of_full_capacity_fits_exactly() {
        for (ver, cap) in [(25, CAP_L_V25), (30, CAP_L_V30)] {
            let t = cap - OVERHEAD_BYTES;
            let symbol = vec![0xA5u8; t];
            let code = encode_code(7, t, t, 0, &symbol, 0).unwrap();
            assert_eq!(code.len(), cap);
            let qr = encode_qr(&code, ver).unwrap();
            assert_eq!(qr.size() as usize, 17 + 4 * ver as usize);
        }
    }

    #[test]
    fn hosted_url_qr_roundtrip() {
        let url = "https://brave-lion-seven.trycloudflare.com";
        let img = url_qr_color_image(url, 4).unwrap();
        let [w, h] = img.size;
        let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| {
            img.pixels[y * w + x].r()
        });
        let grids = prepared.detect_grids();
        assert_eq!(grids.len(), 1);
        let mut out = Vec::new();
        grids[0].decode_to(&mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), url);
    }

    #[test]
    fn prepared_container_uses_gzip_only_when_smaller() {
        let text = vec![b'A'; 20_000];
        let p = prepare_bytes("a.txt", &text).unwrap();
        assert_eq!(p.encoding, Encoding::Gzip);
        assert!(p.container.len() < text.len());
    }
}
