//! QRDrop core: a native Rust implementation of the qbeam protocol v3 wire format
//! (https://github.com/qbeam/qbeam, Apache-2.0).
//!
//! A file is wrapped in a container holding the original filename and SHA-256, split into
//! fixed-size blocks, grouped into segments of at most 2048 blocks, and encoded with a
//! systematic dense random linear fountain code over GF(2). Every QR code carries one
//! self-contained frame: 18-byte header + T-byte fountain symbol + 4-byte CRC-32.

mod codec;
mod file;
mod fountain;

pub use codec::{
    crc32, encode_code, encode_container, encode_frame_from_encoder, parse_container, parse_code,
    CodeError, Container, Encoding, ParseCode, ParsedCode, ENC_GZIP, ENC_RAW, FLAG_ENCRYPTED,
    HEADER_BYTES, MAGIC, OVERHEAD_BYTES, TRAILER_BYTES, VERSION,
};
pub use file::{
    decode_container, gunzip_capped, prepare_bytes, prepare_file, safe_filename, verify_prepared,
    FileError, PreparedFile, MAX_DECOMPRESSED_BYTES,
};
pub use fountain::{
    coefficients, layout, Decoder, Encoder, Error as FountainError, Layout, Segment, KMAX, MAX_K,
    MAX_L, T_MAX, T_MIN,
};
