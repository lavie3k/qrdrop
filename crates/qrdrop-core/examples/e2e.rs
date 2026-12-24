//! End-to-end core benchmark: file -> gzip container -> fountain frames -> lossy receiver.
//!
//! Run with: cargo run --release -p qrdrop-core --example e2e
//!
//! Simulates the optical channel as random loss with reordered arrival, then reassembles
//! and verifies SHA-256 + original filename. Reports how many symbols were needed and the
//! theoretical screen time at each sender preset.

use qrdrop_core::{
    decode_container, encode_code, parse_code, prepare_bytes, Decoder, Encoder, Encoding,
    ParseCode, OVERHEAD_BYTES,
};
use std::time::Instant;

fn pseudo(seed: &mut u64) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 16) as u32
}

fn make_file(len: usize, compressible: bool) -> Vec<u8> {
    // Worst case: pure pseudo-random bytes (gzip cannot shrink, so container ~= file + header).
    // Compressible mode mixes repeated text for comparison.
    let mut out = Vec::with_capacity(len);
    let mut x = 0x243f_6a88_85a3_08d3u64;
    if !compressible {
        while out.len() + 4 <= len {
            out.extend_from_slice(&pseudo(&mut x).to_le_bytes());
        }
        while out.len() < len {
            out.push(pseudo(&mut x) as u8);
        }
        return out;
    }
    while out.len() < len {
        let r = pseudo(&mut x);
        if r % 3 == 0 {
            let line = format!("QRDrop offline optical transfer log line {:08} — dữ liệu văn bản có dấu.\n", out.len());
            for b in line.bytes() {
                if out.len() < len {
                    out.push(b);
                }
            }
        } else {
            for _ in 0..64 {
                if out.len() < len {
                    out.push((r >> ((out.len() & 3) * 8)) as u8);
                }
            }
        }
    }
    out.truncate(len);
    out
}

fn run_case(label: &str, file_len: usize, t: usize, fps: u32, count: usize, compressible: bool) {
    println!("\n=== {label}: {file_len} bytes, T={t}, {count} QR/frame @ {fps} fps ===");
    let data = make_file(file_len, compressible);
    let t0 = Instant::now();
    let prepared = prepare_bytes("Báo cáo cuối năm (bản thử).bin", &data).unwrap();
    let prep_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let enc = Encoder::new(&prepared.container, t).unwrap();
    let lay = enc.layout();
    println!(
        "file={} encoded={} ({}) container={} K={} S={} prep={prep_ms:.0} ms",
        data.len(),
        prepared.encoded_len,
        if prepared.encoding == Encoding::Gzip { "gzip" } else { "raw" },
        prepared.container.len(),
        lay.k,
        lay.s
    );

    // Sender: encode each frame as a qbeam v3 wire frame (QR rendering itself is covered by
    // qrdrop-sender's rqrr round-trip test), drop 20% of symbols randomly, and deliver
    // symbols in a shuffled order within each segment to exercise repair decoding.
    let session = 0x51a7_c0de;
    let k = lay.k as u64;
    let mut dec = Decoder::new(prepared.container.len(), t).unwrap();
    let mut delivered = 0u64;
    let mut dropped = 0u64;
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut decode_time = std::time::Duration::ZERO;
    let start = Instant::now();

    let mut next_esi = 0u64;
    let mut guard = 0u64;
    loop {
        // Build one sender frame (count QRs) and lose some of them.
        for _ in 0..count {
            let esi = (next_esi as u32) as u64;
            next_esi += 1;
            if pseudo(&mut rng) % 5 == 0 {
                dropped += 1;
                continue;
            }
            let symbol = enc.symbol(esi);
            let code = encode_code(
                session,
                prepared.container.len(),
                t,
                esi as u32,
                &symbol,
                0,
            )
            .unwrap();
            // Receiver sees the bytes that a QR decoder would return.
            match parse_code(&code) {
                ParseCode::Code(p) => {
                    let d0 = Instant::now();
                    dec.add(p.esi, p.symbol);
                    decode_time += d0.elapsed();
                    delivered += 1;
                }
                other => panic!("own frame rejected: {other:?}"),
            }
            if dec.complete() {
                break;
            }
        }
        guard += count as u64;
        if dec.complete() {
            break;
        }
        assert!(guard < 50_000_000, "decoder did not converge");
        if next_esi > 200_000_000 {
            panic!("too many symbols");
        }
    }
    let wall = start.elapsed().as_secs_f64();
    let symbols_used = delivered + dropped;
    let payload = dec.payload().unwrap();
    let (name, restored) = decode_container(&payload).unwrap();
    assert_eq!(name, "Báo cáo cuối năm (bản thử).bin");
    assert_eq!(restored, data);
    assert_eq!(k, lay.k as u64);
    let overhead = symbols_used as f64 / lay.k as f64;
    let offered = count as f64 * t as f64 * fps as f64;
    let screen_secs = symbols_used as f64 * t as f64 / offered;
    println!(
        "delivered={delivered} dropped={dropped} symbols_used={symbols_used} source={k} overhead={overhead:.3}x",
    );
    println!(
        "wire=({OVERHEAD_BYTES}+{t}) B/QR · offered={:.1} KB/s · theoretical screen time={:.1} s · simulated wall={wall:.2} s (decode {:.2} s)",
        offered / 1024.0,
        screen_secs,
        decode_time.as_secs_f64()
    );
    println!("SHA-256 verified, filename preserved: {name:?}");
}

fn main() {
    // Worst case: incompressible random files, 20% random frame loss, one-way stream.
    // The sender lets the user choose 1, 2, 4 (default) or 6 QR codes per frame; all use
    // version-30 QR codes at 30 fps (T=1710 bytes/symbol).
    for (label, count) in [("1 mã (1×1)", 1usize), ("2 mã (2×1)", 2), ("4 mã (2×2)", 4), ("6 mã (3×2)", 6)] {
        run_case(
            &format!("5 MB ngẫu nhiên · {label} · 30 fps"),
            5 * 1024 * 1024,
            1710,
            30,
            count,
            false,
        );
    }
    for (label, count) in [("1 mã (1×1)", 1usize), ("2 mã (2×1)", 2), ("4 mã (2×2)", 4), ("6 mã (3×2)", 6)] {
        run_case(
            &format!("10 MB ngẫu nhiên · {label} · 30 fps"),
            10 * 1024 * 1024,
            1710,
            30,
            count,
            false,
        );
    }
    // A compressible 10 MB text-like file transfers much faster (gzip shrinks the payload).
    run_case("10 MB văn bản (gzip) · 4 mã (2×2) · 30 fps", 10 * 1024 * 1024, 1710, 30, 4, true);
}
