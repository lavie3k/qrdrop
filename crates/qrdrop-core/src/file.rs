//! File-level helpers: gzip container preparation, capped gunzip, SHA-256 verification.

use crate::codec::{encode_container, parse_container, CodeError, Encoding};
use crate::fountain::{limits_error, MAX_L};
use flate2::read::GzDecoder;
use flate2::{Compression, GzBuilder};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use thiserror::Error;

pub const MAX_DECOMPRESSED_BYTES: usize = 1024 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Codec(#[from] CodeError),
    #[error("file is too large for a transfer: {0} bytes")]
    TooLarge(usize),
    #[error("gzip data is corrupt or expands beyond the {0} byte limit")]
    BadGzip(usize),
    #[error("SHA-256 mismatch: reconstructed data is corrupt")]
    ChecksumMismatch,
}

/// Container + metadata for one file ready to be fountained into frames.
#[derive(Debug, Clone)]
pub struct PreparedFile {
    pub filename: String,
    pub original_len: usize,
    pub encoded_len: usize,
    pub encoding: Encoding,
    pub sha256: [u8; 32],
    pub container: Vec<u8>,
}

impl PreparedFile {
    pub fn payload_len(&self) -> usize {
        self.container.len()
    }

    /// Bytes saved by gzip when the file was compressible (0 for raw).
    pub fn saved_bytes(&self) -> usize {
        self.original_len.saturating_sub(self.encoded_len)
    }
}

/// qbeam's receiver-side filename policy: strip path components and control characters,
/// reject `.` / `..`, and never return an empty name.
pub fn safe_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    let name = base.trim();
    if name.is_empty() || name == "." || name == ".." {
        "qrdrop-file".to_string()
    } else {
        name.to_string()
    }
}

fn sha256(data: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn gzip(data: &[u8]) -> Result<Vec<u8>, FileError> {
    let mut enc = GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), Compression::new(6));
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

/// Fast compressibility probe on up to 256 KiB. Photos, video, zip and other already-compressed
/// files fail this test, so we skip a pointless full gzip pass (which takes seconds for 10 MB).
fn looks_incompressible(data: &[u8]) -> bool {
    if data.len() < 4096 {
        return false;
    }
    let sample = &data[..data.len().min(256 * 1024)];
    let mut enc = GzBuilder::new().mtime(0).write(Vec::new(), Compression::fast());
    if enc.write_all(sample).is_err() {
        return false;
    }
    match enc.finish() {
        Ok(c) => c.len() * 100 >= sample.len() * 99,
        Err(_) => false,
    }
}

/// Gzip when it actually shrinks the payload; otherwise send raw bytes. The container hash is
/// always over the bytes the receiver saves (the original file).
pub fn prepare_bytes(filename: &str, data: &[u8]) -> Result<PreparedFile, FileError> {
    let filename = safe_filename(filename);
    let sha = sha256(data);
    let compressed = if looks_incompressible(data) {
        None
    } else {
        Some(gzip(data)?)
    };
    let (encoding, payload): (Encoding, &[u8]) = match &compressed {
        Some(c) if c.len() < data.len() => (Encoding::Gzip, c.as_slice()),
        _ => (Encoding::Raw, data),
    };
    let container = encode_container(filename.as_bytes(), encoding, sha, payload)?;
    if container.len() > MAX_L {
        return Err(FileError::TooLarge(container.len()));
    }
    // Validate limits for the smallest possible symbol too, so no preset can fail later on size alone.
    limits_error(container.len(), crate::fountain::T_MAX)
        .map_err(|_| FileError::TooLarge(container.len()))?;
    Ok(PreparedFile {
        filename,
        original_len: data.len(),
        encoded_len: payload.len(),
        encoding,
        sha256: sha,
        container,
    })
}

pub fn prepare_file(path: &Path) -> Result<PreparedFile, FileError> {
    let bytes = fs::read(path)?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "qrdrop-file".to_string());
    prepare_bytes(&name, &bytes)
}

/// Decompress at most `cap` bytes; refuses a gzip bomb instead of exhausting memory.
pub fn gunzip_capped(data: &[u8], cap: usize) -> Result<Vec<u8>, FileError> {
    let mut decoder = GzDecoder::new(data).take((cap as u64).saturating_add(1));
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|_| FileError::BadGzip(cap))?;
    if out.len() > cap {
        return Err(FileError::BadGzip(cap));
    }
    Ok(out)
}

/// Parse, decompress and verify a reconstructed container. Returns the safe filename and
/// the exact original bytes.
pub fn decode_container(container: &[u8]) -> Result<(String, Vec<u8>), FileError> {
    let c = parse_container(container)?;
    let name = safe_filename(&String::from_utf8_lossy(c.filename));
    let data = match c.encoding {
        Encoding::Raw => c.data.to_vec(),
        Encoding::Gzip => gunzip_capped(c.data, MAX_DECOMPRESSED_BYTES)?,
    };
    if sha256(&data) != c.sha256 {
        return Err(FileError::ChecksumMismatch);
    }
    Ok((name, data))
}

/// Convenience for callers that already have a `PreparedFile` and want to verify a decode.
pub fn verify_prepared(prepared: &PreparedFile, container: &[u8]) -> Result<Vec<u8>, FileError> {
    let (_, data) = decode_container(container)?;
    if sha256(&data) != prepared.sha256 {
        return Err(FileError::ChecksumMismatch);
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_strips_paths_and_dots() {
        assert_eq!(safe_filename("../../etc/passwd"), "passwd");
        assert_eq!(safe_filename("C:\\Users\\x\\report.pdf"), "report.pdf");
        assert_eq!(safe_filename(".."), "qrdrop-file");
        assert_eq!(safe_filename("a\u{0000}b.txt"), "ab.txt");
    }

    #[test]
    fn prepares_compressible_and_incompressible() {
        let text = vec![b'a'; 100_000];
        let p = prepare_bytes("notes.txt", &text).unwrap();
        assert_eq!(p.encoding, Encoding::Gzip);
        assert_eq!(p.original_len, 100_000);
        assert!(p.encoded_len < 10_000);
        let (name, data) = decode_container(&p.container).unwrap();
        assert_eq!(name, "notes.txt");
        assert_eq!(data, text);

        let mut noise = Vec::with_capacity(50_000);
        let mut x = 0x243f_6a88_85a3_08d3u64;
        while noise.len() < 50_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            noise.extend_from_slice(&((x >> 32) as u32).to_le_bytes());
        }
        noise.truncate(50_000);
        let p = prepare_bytes("noise.bin", &noise).unwrap();
        assert_eq!(p.encoding, Encoding::Raw);
        let (name, data) = decode_container(&p.container).unwrap();
        assert_eq!(name, "noise.bin");
        assert_eq!(data, noise);

        // Large incompressible data takes the fast path and still round-trips.
        let mut big = Vec::with_capacity(300_000);
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        while big.len() < 300_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            big.extend_from_slice(&((x >> 32) as u32).to_le_bytes());
        }
        big.truncate(300_000);
        let t0 = std::time::Instant::now();
        let p = prepare_bytes("big.bin", &big).unwrap();
        assert_eq!(p.encoding, Encoding::Raw);
        assert!(t0.elapsed().as_secs_f64() < 1.0, "incompressible fast path too slow");
        assert_eq!(decode_container(&p.container).unwrap().1, big);
    }
}
