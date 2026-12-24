//! qbeam v3 frame and container codec (wire-compatible).

use crate::fountain::{limits_error, Encoder};
use thiserror::Error;

pub const MAGIC: [u8; 2] = [0xb3, 0x71];
pub const VERSION: u8 = 3;
pub const HEADER_BYTES: usize = 18;
pub const TRAILER_BYTES: usize = 4;
pub const OVERHEAD_BYTES: usize = HEADER_BYTES + TRAILER_BYTES;

pub const FLAG_ENCRYPTED: u8 = 0x01;
pub const ENC_RAW: u8 = 0;
pub const ENC_GZIP: u8 = 1;

const MUST_UNDERSTAND: u8 = 0x0f;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CodeError {
    #[error("not a qbeam v3 frame")]
    Foreign,
    #[error("unsupported protocol version {0}")]
    Version(u8),
    #[error("unknown must-understand flags 0x{0:02x}")]
    Flags(u8),
    #[error("frame length does not match T")]
    Length,
    #[error("frame is too short")]
    Short,
    #[error("frame CRC mismatch")]
    Crc,
    #[error("invalid session limits: {0}")]
    Limits(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Raw,
    Gzip,
}

impl Encoding {
    pub fn as_u8(self) -> u8 {
        match self {
            Encoding::Raw => ENC_RAW,
            Encoding::Gzip => ENC_GZIP,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            ENC_RAW => Some(Encoding::Raw),
            ENC_GZIP => Some(Encoding::Gzip),
            _ => None,
        }
    }
}

/// CRC-32/ISO-HDLC (IEEE 802.3, as zlib).
pub fn crc32(data: &[u8]) -> u32 {
    crc32fast::hash(data)
}

/// Encode one self-contained frame: `[magic 2][version 1][flags 1][session 4][L 4][T 2][ESI 4]
/// [symbol T][CRC-32 4]`, all integers big-endian, CRC over all preceding bytes.
pub fn encode_code(
    session: u32,
    l: usize,
    t: usize,
    esi: u32,
    symbol: &[u8],
    flags: u8,
) -> Result<Vec<u8>, CodeError> {
    limits_error(l, t).map_err(|e| CodeError::Limits(e.to_string()))?;
    if symbol.len() != t {
        return Err(CodeError::Length);
    }
    let l32 = u32::try_from(l).map_err(|_| CodeError::Limits(format!("L={l} does not fit u32")))?;
    let mut out = Vec::with_capacity(OVERHEAD_BYTES + t);
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.push(flags);
    out.extend_from_slice(&session.to_be_bytes());
    out.extend_from_slice(&l32.to_be_bytes());
    out.extend_from_slice(&(t as u16).to_be_bytes());
    out.extend_from_slice(&esi.to_be_bytes());
    out.extend_from_slice(symbol);
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_be_bytes());
    Ok(out)
}

/// Convenience: encode the symbol for `esi` and wrap it in a frame.
pub fn encode_frame_from_encoder(
    encoder: &Encoder,
    session: u32,
    esi: u32,
    flags: u8,
) -> Result<Vec<u8>, CodeError> {
    let symbol = encoder.symbol(esi as u64);
    encode_code(session, encoder.payload_len(), encoder.t(), esi, &symbol, flags)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCode<'a> {
    pub session: u32,
    pub l: usize,
    pub t: usize,
    pub esi: u32,
    pub flags: u8,
    pub symbol: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseCode<'a> {
    /// Not a qbeam v3 frame at all (first bytes are not the magic).
    Foreign,
    /// Ours, but unusable; reason mirrors qbeam v3 `parseCode().error`.
    Invalid(CodeError),
    Code(ParsedCode<'a>),
}

/// Parse and validate a frame. Rejects bad length/CRC/flags/limits before allocating anything.
pub fn parse_code(bytes: &[u8]) -> ParseCode<'_> {
    if bytes.len() < 2 || bytes[0] != MAGIC[0] || bytes[1] != MAGIC[1] {
        return ParseCode::Foreign;
    }
    if bytes.len() < 3 {
        return ParseCode::Invalid(CodeError::Short);
    }
    if bytes[2] != VERSION {
        return ParseCode::Invalid(CodeError::Version(bytes[2]));
    }
    if bytes.len() < OVERHEAD_BYTES + 1 {
        return ParseCode::Invalid(CodeError::Short);
    }
    let t = u16::from_be_bytes([bytes[12], bytes[13]]) as usize;
    if t < 1 || bytes.len() != OVERHEAD_BYTES + t {
        return ParseCode::Invalid(CodeError::Length);
    }
    let body_end = HEADER_BYTES + t;
    let stored_crc = u32::from_be_bytes([
        bytes[body_end],
        bytes[body_end + 1],
        bytes[body_end + 2],
        bytes[body_end + 3],
    ]);
    if stored_crc != crc32(&bytes[..body_end]) {
        return ParseCode::Invalid(CodeError::Crc);
    }
    let flags = bytes[3];
    if flags & MUST_UNDERSTAND & !FLAG_ENCRYPTED != 0 {
        return ParseCode::Invalid(CodeError::Flags(flags));
    }
    let session = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let l32 = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let esi = u32::from_be_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
    let l = l32 as usize;
    if let Err(e) = limits_error(l, t) {
        return ParseCode::Invalid(CodeError::Limits(e.to_string()));
    }
    ParseCode::Code(ParsedCode {
        session,
        l,
        t,
        esi,
        flags,
        symbol: &bytes[HEADER_BYTES..body_end],
    })
}

/// Container: `[version=1][encoding][filename_len u16 BE][filename UTF-8][SHA-256 32][data]`.
pub fn encode_container(
    filename: &[u8],
    encoding: Encoding,
    sha256: [u8; 32],
    data: &[u8],
) -> Result<Vec<u8>, CodeError> {
    if filename.len() > u16::MAX as usize {
        return Err(CodeError::Limits("filename too long".into()));
    }
    let mut out = Vec::with_capacity(4 + filename.len() + 32 + data.len());
    out.push(1); // container version
    out.push(encoding.as_u8());
    out.extend_from_slice(&(filename.len() as u16).to_be_bytes());
    out.extend_from_slice(filename);
    out.extend_from_slice(&sha256);
    out.extend_from_slice(data);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container<'a> {
    pub encoding: Encoding,
    pub filename: &'a [u8],
    pub sha256: [u8; 32],
    pub data: &'a [u8],
}

pub fn parse_container(bytes: &[u8]) -> Result<Container<'_>, CodeError> {
    if bytes.len() < 36 {
        return Err(CodeError::Length);
    }
    if bytes[0] != 1 {
        return Err(CodeError::Version(bytes[0]));
    }
    let encoding =
        Encoding::from_u8(bytes[1]).ok_or(CodeError::Version(bytes[1]))?;
    let n = u16::from_be_bytes([bytes[2], bytes[3]]) as usize;
    if bytes.len() < 36 + n {
        return Err(CodeError::Length);
    }
    let mut sha256 = [0u8; 32];
    sha256.copy_from_slice(&bytes[4 + n..36 + n]);
    Ok(Container {
        encoding,
        filename: &bytes[4..4 + n],
        sha256,
        data: &bytes[36 + n..],
    })
}
