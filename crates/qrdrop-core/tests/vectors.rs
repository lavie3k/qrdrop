use qrdrop_core::*;
use serde_json::Value;

const VECTORS: &str = include_str!("testdata/qbeam-v3.json");

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn coef_hex(seg_size: usize, coef: &[u32]) -> String {
    let mut out = vec![0u8; seg_size.div_ceil(8)];
    for j in 0..seg_size {
        if coef[j >> 5] & (1u32 << (j & 31)) != 0 {
            out[j >> 3] |= 1u8 << (j & 7);
        }
    }
    hex_encode(&out)
}

fn vector_payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 31 + 7) & 0xff) as u8).collect()
}

fn pseudo(seed: &mut u64) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 16) as u32
}

#[test]
fn constants_match() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    let c = &v["constants"];
    assert_eq!(MAGIC, [0xb3, 0x71]);
    assert_eq!(VERSION, 3);
    assert_eq!(HEADER_BYTES, c["headerBytes"].as_u64().unwrap() as usize);
    assert_eq!(OVERHEAD_BYTES, c["overheadBytes"].as_u64().unwrap() as usize);
    assert_eq!(KMAX, c["kmax"].as_u64().unwrap() as usize);
    assert_eq!(T_MIN, c["tMin"].as_u64().unwrap() as usize);
    assert_eq!(T_MAX, c["tMax"].as_u64().unwrap() as usize);
    assert_eq!(MAX_L, c["maxL"].as_u64().unwrap() as usize);
    assert_eq!(MAX_K, c["maxK"].as_u64().unwrap() as usize);
}

#[test]
fn crc32_vectors() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["crc32"].as_array().unwrap() {
        let input = case["asciiInput"].as_str().unwrap();
        let expected = case["crc32"].as_u64().unwrap() as u32;
        assert_eq!(crc32(input.as_bytes()), expected, "input={input:?}");
    }
}

#[test]
fn layout_vectors() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["layouts"].as_array().unwrap() {
        let l = case["L"].as_u64().unwrap() as usize;
        let t = case["T"].as_u64().unwrap() as usize;
        let lay = layout(l, t).unwrap();
        assert_eq!(lay.k, case["K"].as_u64().unwrap() as usize, "L={l} T={t}");
        assert_eq!(lay.s, case["S"].as_u64().unwrap() as usize, "L={l} T={t}");
        let expected: Vec<(usize, usize)> = case["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s[0].as_u64().unwrap() as usize,
                    s[1].as_u64().unwrap() as usize,
                )
            })
            .collect();
        let got: Vec<(usize, usize)> = lay.segments.iter().map(|s| (s.start, s.size)).collect();
        assert_eq!(got, expected, "L={l} T={t}");
    }
}

#[test]
fn fountain_vectors() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["fountain"].as_array().unwrap() {
        let l = case["L"].as_u64().unwrap() as usize;
        let t = case["T"].as_u64().unwrap() as usize;
        let payload = vector_payload(l);
        let enc = Encoder::new(&payload, t).unwrap();
        assert_eq!(enc.layout().k, case["K"].as_u64().unwrap() as usize);
        assert_eq!(enc.layout().s, case["S"].as_u64().unwrap() as usize);
        for sym in case["symbols"].as_array().unwrap() {
            let esi = sym["esi"].as_u64().unwrap();
            let expected_seg = sym["segment"].as_u64().unwrap() as usize;
            let (seg, coef) = coefficients(enc.layout(), esi);
            assert_eq!(seg, expected_seg, "L={l} esi={esi}");
            let n = enc.layout().segments[seg].size;
            assert_eq!(
                coef_hex(n, &coef),
                sym["coefHex"].as_str().unwrap(),
                "coef L={l} esi={esi}"
            );
            assert_eq!(
                hex_encode(&enc.symbol(esi)),
                sym["symbolHex"].as_str().unwrap(),
                "symbol L={l} esi={esi}"
            );
        }
    }
}

#[test]
fn session_container_and_codes_match() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    let s = &v["session"];
    let session = s["sessionId"].as_u64().unwrap() as u32;
    let t = s["T"].as_u64().unwrap() as usize;
    let filename = s["filename"].as_str().unwrap();
    let file = vector_payload(s["fileLen"].as_u64().unwrap() as usize);
    let container = hex_decode(s["containerHex"].as_str().unwrap());

    let sha: [u8; 32] = hex_decode(s["sha256Hex"].as_str().unwrap()).try_into().unwrap();
    let mine = encode_container(filename.as_bytes(), Encoding::Raw, sha, &file).unwrap();
    assert_eq!(hex_encode(&mine), hex_encode(&container));
    assert_eq!(container.len(), s["containerHex"].as_str().unwrap().len() / 2);

    let enc = Encoder::new(&container, t).unwrap();
    for case in s["codes"].as_array().unwrap() {
        let esi = case["esi"].as_u64().unwrap() as u32;
        let expected = case["codeHex"].as_str().unwrap();
        let code = encode_frame_from_encoder(&enc, session, esi, 0).unwrap();
        assert_eq!(hex_encode(&code), expected, "esi={esi}");
        match parse_code(&code) {
            ParseCode::Code(p) => {
                assert_eq!(p.session, session);
                assert_eq!(p.l, container.len());
                assert_eq!(p.t, t);
                assert_eq!(p.esi, esi);
                assert_eq!(p.flags, 0);
                assert_eq!(p.symbol, enc.symbol(esi as u64).as_slice());
            }
            other => panic!("unexpected parse result: {other:?}"),
        }
    }

    // The five sample codes reconstruct the whole session.
    let mut dec = Decoder::new(container.len(), t).unwrap();
    for case in s["codes"].as_array().unwrap() {
        let esi = case["esi"].as_u64().unwrap() as u32;
        let code = hex_decode(case["codeHex"].as_str().unwrap());
        let ParseCode::Code(p) = parse_code(&code) else {
            panic!("valid code rejected: {esi}");
        };
        dec.add(p.esi, p.symbol);
    }
    assert!(dec.complete());
    let payload = dec.payload().unwrap();
    assert_eq!(payload, container);
    let (name, data) = decode_container(&payload).unwrap();
    assert_eq!(name, filename);
    assert_eq!(data, file);
}

#[test]
fn reject_vectors() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["reject"].as_array().unwrap() {
        let reason = case["reason"].as_str().unwrap();
        let bytes = hex_decode(case["codeHex"].as_str().unwrap());
        let got = parse_code(&bytes);
        match (reason, got) {
            ("crc", ParseCode::Invalid(CodeError::Crc)) => {}
            ("version", ParseCode::Invalid(CodeError::Version(4))) => {}
            ("flags", ParseCode::Invalid(CodeError::Flags(0x02))) => {}
            ("length", ParseCode::Invalid(CodeError::Length)) => {}
            ("limits", ParseCode::Invalid(CodeError::Limits(_))) => {}
            (reason, other) => panic!("reject {reason}: got {other:?}"),
        }
    }
    assert_eq!(parse_code(b"Q2H123456|1|2"), ParseCode::Foreign);
    assert_eq!(parse_code(b"Q1D123"), ParseCode::Foreign);
    assert!(matches!(parse_code(&[0xb3, 0x71, 3]), ParseCode::Invalid(CodeError::Short)));
}

#[test]
fn encrypted_flag_code_is_recognised_not_rejected() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    let bytes = hex_decode(v["encryption"]["codeHex"].as_str().unwrap());
    match parse_code(&bytes) {
        ParseCode::Code(p) => assert_eq!(p.flags, FLAG_ENCRYPTED),
        other => panic!("encrypted code should parse: {other:?}"),
    }
}

#[test]
fn lossy_reorder_decode_single_segment() {
    let payload: Vec<u8> = (0..200_000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
    let t = 1710;
    let enc = Encoder::new(&payload, t).unwrap();
    let k = enc.layout().k as u32;
    let mut dec = Decoder::new(payload.len(), t).unwrap();

    // Drop every third source symbol, deliver the rest out of order.
    let mut source: Vec<u32> = (0..k).filter(|i| i % 3 != 0).collect();
    source.reverse();
    for esi in source {
        assert!(dec.add(esi, &enc.symbol(esi as u64)));
    }
    assert!(!dec.complete());

    // First repair symbol must help; the exact same ESI delivered again must be ignored.
    let first_repair = enc.symbol(k as u64);
    assert!(dec.add(k, &first_repair), "first repair symbol should add rank");
    assert!(!dec.add(k, &first_repair), "duplicate ESI must be ignored");

    // Repair symbols are rotated across segments; keep adding until complete.
    let mut esi = k + 1;
    let mut guard = 0;
    while !dec.complete() {
        let sym = enc.symbol(esi as u64);
        dec.add(esi, &sym);
        esi += 1;
        guard += 1;
        assert!(guard < 20_000, "decoder did not converge");
    }
    assert_eq!(dec.rank(), k as usize);
    assert_eq!(dec.payload().unwrap(), payload);
}

#[test]
fn lossy_decode_multi_segment_isolation() {
    // T=8 forces 3 segments; every 5th symbol lost, plus shuffled arrival.
    let payload: Vec<u8> = (0..40_000u32).map(|i| ((i * 17 + 3) & 0xff) as u8).collect();
    let t = 8;
    let enc = Encoder::new(&payload, t).unwrap();
    assert_eq!(enc.layout().s, 3);
    let k = enc.layout().k as u64;
    let mut dec = Decoder::new(payload.len(), t).unwrap();
    let mut rng = 0x9e3779b97f4a7c15u64;
    let mut order: Vec<u32> = (0..k as u32).filter(|i| i % 5 != 0).collect();
    for i in (1..order.len()).rev() {
        let j = pseudo(&mut rng) as usize % (i + 1);
        order.swap(i, j);
    }
    for esi in order {
        dec.add(esi, &enc.symbol(esi as u64));
    }
    let mut esi = k;
    while !dec.complete() {
        dec.add(esi as u32, &enc.symbol(esi));
        esi += 1;
        assert!(esi < k + 30_000, "decoder did not converge");
    }
    assert_eq!(dec.payload().unwrap(), payload);
}

#[test]
fn lossy_decode_large_segmented_payload() {
    // 1 MB with the v30 T=1710 preset: K=614 in one segment, 15% of source symbols lost.
    // (The 5 MB and 10 MB end-to-end runs live in examples/e2e.rs and run in release mode.)
    let payload: Vec<u8> = (0..1024 * 1024u32)
        .map(|i| (i.wrapping_mul(2654435761) >> 24) as u8)
        .collect();
    let t = 1710;
    let enc = Encoder::new(&payload, t).unwrap();
    assert_eq!(enc.layout().s, 1);
    let k = enc.layout().k as u64;
    let mut dec = Decoder::new(payload.len(), t).unwrap();
    for esi in 0..k {
        if esi % 7 != 0 {
            dec.add(esi as u32, &enc.symbol(esi));
        }
    }
    let mut esi = k;
    let mut guard = 0;
    while !dec.complete() {
        dec.add(esi as u32, &enc.symbol(esi));
        esi += 1;
        guard += 1;
        assert!(guard < 10_000, "decoder did not converge");
    }
    assert_eq!(dec.payload().unwrap(), payload);
}
