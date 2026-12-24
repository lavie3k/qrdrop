//! Export a small QRDrop transfer as PNG frames for the browser receiver end-to-end test.
//!
//! Usage: cargo run -p qrdrop-sender --example export_frames -- [out_dir]
//! Default out_dir: tools/e2e/out (relative to workspace root).

use qrdrop_core::{encode_code, prepare_bytes, Encoder};
use qrdrop_sender::qr::{encode_qr, GridConfig, QrCount, QrGrid};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

const FILENAME: &str = "Báo cáo cuối năm (bản thử).bin";
const FRAMES: usize = 20;

fn pseudo(seed: &mut u64) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 16) as u32
}

fn write_png(path: &Path, width: usize, height: usize, rgba: &[u8]) -> Result<(), Box<dyn Error>> {
    let file = File::create(path)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let mut rgb = Vec::with_capacity(width * height * 3);
    for px in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    writer.write_image_data(&rgb)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("tools/e2e/out"));
    fs::create_dir_all(&out_dir)?;

    // 48 KB pseudo-random file: incompressible, so the container stays tiny and deterministic.
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut data = Vec::with_capacity(48 * 1024);
    while data.len() < 48 * 1024 {
        let r = pseudo(&mut seed);
        for b in r.to_le_bytes() {
            if data.len() < 48 * 1024 {
                data.push(b);
            }
        }
    }
    fs::write(out_dir.join("expected.bin"), &data)?;

    let prepared = prepare_bytes(FILENAME, &data)?;
    let fps = 30u32;
    let cfg = GridConfig::for_count(QrCount::Four);
    let enc = Encoder::new(&prepared.container, cfg.t)?;
    let session = 0x51a7_c0deu32;
    let mut grid = QrGrid::new(&cfg);
    println!(
        "file={} payload={} T={} K={} frames={} {session:08x}",
        data.len(),
        prepared.container.len(),
        cfg.t,
        enc.layout().k,
        FRAMES
    );

    for frame_idx in 0..FRAMES {
        grid.clear();
        for tile in 0..cfg.count() {
            let esi64 = (frame_idx * cfg.count() + tile) as u64;
            let esi = esi64 as u32;
            let symbol = enc.symbol(esi64);
            let code = encode_code(session, prepared.container.len(), cfg.t, esi, &symbol, 0)?;
            let qr = encode_qr(&code, cfg.qr_version)?;
            grid.draw_qr(tile, &qr);
        }
        let name = format!("frame_{frame_idx:04}.png");
        write_png(&out_dir.join(&name), grid.width, grid.height, &grid.pixels)?;
    }
    fs::write(
        out_dir.join("frames.json"),
        format!(
            "{{\n  \"width\": {},\n  \"height\": {},\n  \"fps\": {},\n  \"frames\": {},\n  \"filename\": \"{}\",\n  \"bytes\": {},\n  \"payload\": {},\n  \"t\": {},\n  \"k\": {}\n}}\n",
            grid.width,
            grid.height,
            fps,
            FRAMES,
            FILENAME,
            data.len(),
            prepared.container.len(),
            cfg.t,
            enc.layout().k
        ),
    )?;
    println!("wrote {} frames to {}", FRAMES, out_dir.display());
    Ok(())
}
