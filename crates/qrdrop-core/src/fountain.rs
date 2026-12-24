//! Segmented systematic dense random linear fountain code over GF(2).
//!
//! Wire-compatible with qbeam protocol v3 (`js/qbeam3.js`, `protocol/SPEC.md` §3-4).

use thiserror::Error;

pub const KMAX: usize = 2048;
pub const T_MIN: usize = 8;
pub const T_MAX: usize = 2931;
pub const MAX_L: usize = 256 * 1024 * 1024;
pub const MAX_K: usize = 1 << 20;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Error {
    #[error("invalid session limits: {0}")]
    Limits(String),
    #[error("symbol size {t} != {expected}")]
    SymbolSize { t: usize, expected: usize },
}

/// Check qbeam v3 receiver limits before allocating anything for a session.
pub fn limits_error(l: usize, t: usize) -> Result<(), Error> {
    if !(T_MIN..=T_MAX).contains(&t) {
        return Err(Error::Limits(format!(
            "symbol size {t} outside {T_MIN}-{T_MAX}"
        )));
    }
    if l > MAX_L {
        return Err(Error::Limits(format!(
            "payload of {l} bytes exceeds {MAX_L}"
        )));
    }
    let k = if l == 0 { 1 } else { l.div_ceil(t) };
    if k > MAX_K {
        return Err(Error::Limits(format!("more than {MAX_K} blocks")));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub index: usize,
    pub start: usize,
    pub size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub l: usize,
    pub t: usize,
    pub k: usize,
    pub s: usize,
    pub segments: Vec<Segment>,
}

/// Split `K = max(1, ceil(L/T))` blocks into `S = ceil(K/KMAX)` contiguous segments,
/// the first `K mod S` segments one block larger.
pub fn layout(l: usize, t: usize) -> Result<Layout, Error> {
    limits_error(l, t)?;
    let k = if l == 0 { 1 } else { l.div_ceil(t) };
    let s = k.div_ceil(KMAX);
    let base = k / s;
    let extra = k % s;
    let mut segments = Vec::with_capacity(s);
    let mut start = 0usize;
    for index in 0..s {
        let size = base + usize::from(index < extra);
        segments.push(Segment { index, start, size });
        start += size;
    }
    Ok(Layout { l, t, k, s, segments })
}

/// Reference `Math.imul`-compatible mulberry32 PRNG.
fn mulberry32(mut a: u32) -> impl FnMut() -> u32 {
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        let t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        t ^ (t >> 14)
    }
}

/// Segment and coefficient bitset (one bit per segment-local block) for an ESI.
///
/// `esi < K` is systematic (one bit set). `esi >= K` derives a dense repair vector from
/// `mulberry32(imul(repair+1, 0x9E3779B1) ^ imul(seg+1, 0x85EBCA6B) ^ n)`.
pub fn coefficients(lay: &Layout, esi: u64) -> (usize, Vec<u32>) {
    let k = lay.k as u64;
    let s = lay.s as u64;
    if esi < k {
        let base = (lay.k / lay.s) as u64;
        let extra = (lay.k % lay.s) as u64;
        let big = extra * (base + 1);
        let seg_idx = if esi < big {
            (esi / (base + 1)) as usize
        } else {
            (extra + (esi - big) / base) as usize
        };
        let seg = &lay.segments[seg_idx];
        let local = (esi - seg.start as u64) as usize;
        let mut coef = vec![0u32; seg.size.div_ceil(32)];
        coef[local >> 5] = 1u32 << (local & 31);
        return (seg_idx, coef);
    }

    let r = esi - k;
    let seg_idx = (r % s) as usize;
    let repair = r / s;
    let seg = &lay.segments[seg_idx];
    let n = seg.size;
    let words = n.div_ceil(32);
    let mut coef = vec![0u32; words];
    let seed = (repair as u32)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b1)
        ^ ((seg_idx as u32).wrapping_add(1)).wrapping_mul(0x85eb_ca6b)
        ^ (n as u32);
    let mut rand = mulberry32(seed);
    for w in &mut coef {
        *w = rand();
    }
    if n & 31 != 0 {
        coef[words - 1] &= (1u32 << (n & 31)) - 1;
    }
    let any = coef.iter().fold(0, |acc, w| acc | *w);
    if any == 0 {
        let b = (repair % n as u64) as usize;
        coef[b >> 5] = 1u32 << (b & 31);
    }
    (seg_idx, coef)
}

#[inline]
fn xor_into(dst: &mut [u8], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    for (d, s) in dst.iter_mut().zip(src.iter()) {
        *d ^= *s;
    }
}

/// Encoder for a single payload (container bytes).
pub struct Encoder {
    layout: Layout,
    t: usize,
    blocks: Vec<Vec<u8>>,
}

impl Encoder {
    pub fn new(payload: &[u8], t: usize) -> Result<Self, Error> {
        let layout = layout(payload.len(), t)?;
        let mut blocks = Vec::with_capacity(layout.k);
        for i in 0..layout.k {
            let start = i * t;
            let mut block = vec![0u8; t];
            if start < payload.len() {
                let end = (start + t).min(payload.len());
                block[..end - start].copy_from_slice(&payload[start..end]);
            }
            blocks.push(block);
        }
        Ok(Self {
            layout,
            t,
            blocks,
        })
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn t(&self) -> usize {
        self.t
    }

    pub fn payload_len(&self) -> usize {
        self.layout.l
    }

    /// T-byte fountain symbol for any ESI (source or repair).
    pub fn symbol(&self, esi: u64) -> Vec<u8> {
        if esi < self.layout.k as u64 {
            return self.blocks[esi as usize].clone();
        }
        let (seg_idx, coef) = coefficients(&self.layout, esi);
        let seg = &self.layout.segments[seg_idx];
        let mut out = vec![0u8; self.t];
        for (wi, &word) in coef.iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                let local = wi * 32 + bit;
                if local < seg.size {
                    xor_into(&mut out, &self.blocks[seg.start + local]);
                }
                bits &= bits - 1;
            }
        }
        out
    }
}

struct Pivot {
    coef: Vec<u32>,
    data: Vec<u8>,
}

/// One segment's GF(2) Gaussian-elimination decoder. Decodes once rank == n.
struct SegmentDecoder {
    n: usize,
    t: usize,
    words: usize,
    pivots: Vec<Option<Pivot>>,
    rank: usize,
    data: Option<Vec<u8>>,
}

impl SegmentDecoder {
    fn new(n: usize, t: usize) -> Self {
        Self {
            n,
            t,
            words: n.div_ceil(32),
            pivots: (0..n).map(|_| None).collect(),
            rank: 0,
            data: None,
        }
    }

    fn add(&mut self, mut coef: Vec<u32>, symbol: &[u8]) -> bool {
        if self.data.is_some() || self.rank == self.n {
            return false;
        }
        let mut data = symbol.to_vec();
        let mut w = 0usize;
        loop {
            while w < self.words && coef[w] == 0 {
                w += 1;
            }
            if w == self.words {
                return false;
            }
            let bit = w * 32 + coef[w].trailing_zeros() as usize;
            if self.pivots[bit].is_none() {
                self.pivots[bit] = Some(Pivot { coef, data });
                self.rank += 1;
                if self.rank == self.n {
                    self.solve();
                }
                return true;
            }
            let p = self.pivots[bit].as_ref().expect("checked above");
            for i in w..self.words {
                coef[i] ^= p.coef[i];
            }
            xor_into(&mut data, &p.data);
        }
    }

    fn solve(&mut self) {
        let n = self.n;
        let words = self.words;
        for col in (0..n).rev() {
            let w0 = col >> 5;
            let shift = (col & 31) as u32;
            // JS: ~((2 << (col & 31)) - 1) in 32-bit arithmetic; clears <= col in word w0.
            let keep_above = !(2u32.wrapping_shl(shift).wrapping_sub(1));
            let mut row = self.pivots[col].take().expect("full rank means every pivot exists");
            for w in w0..words {
                let mut bits = row.coef[w];
                if w == w0 {
                    bits &= keep_above;
                }
                while bits != 0 {
                    let bit = bits.trailing_zeros() as usize;
                    let idx = w * 32 + bit;
                    let src = self.pivots[idx].as_ref().expect("pivot already reduced");
                    xor_into(&mut row.data, &src.data);
                    bits &= bits - 1;
                }
            }
            self.pivots[col] = Some(row);
        }
        let mut out = Vec::with_capacity(n * self.t);
        for pivot in &self.pivots {
            let p = pivot.as_ref().expect("full rank");
            out.extend_from_slice(&p.data[..self.t]);
        }
        self.data = Some(out);
        self.pivots = Vec::new();
    }
}

/// Streaming decoder for one session `(L, T)`. Accepts symbols in any order, ignores duplicates.
pub struct Decoder {
    layout: Layout,
    t: usize,
    seen: std::collections::HashSet<u32>,
    segs: Vec<Option<SegmentDecoder>>,
    rank: usize,
}

impl Decoder {
    pub fn new(l: usize, t: usize) -> Result<Self, Error> {
        let layout = layout(l, t)?;
        let s = layout.s;
        Ok(Self {
            layout,
            t,
            seen: std::collections::HashSet::new(),
            segs: (0..s).map(|_| None).collect(),
            rank: 0,
        })
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn t(&self) -> usize {
        self.t
    }

    pub fn rank(&self) -> usize {
        self.rank
    }

    pub fn is_seen(&self, esi: u32) -> bool {
        self.seen.contains(&esi)
    }

    pub fn complete(&self) -> bool {
        self.rank == self.layout.k
    }

    /// Add one symbol. Returns true only if it carried new information.
    pub fn add(&mut self, esi: u32, symbol: &[u8]) -> bool {
        if symbol.len() != self.t || self.seen.contains(&esi) {
            return false;
        }
        self.seen.insert(esi);
        let (seg_idx, coef) = coefficients(&self.layout, esi as u64);
        let n = self.layout.segments[seg_idx].size;
        let sd = self.segs[seg_idx].get_or_insert_with(|| SegmentDecoder::new(n, self.t));
        if sd.add(coef, symbol) {
            self.rank += 1;
            true
        } else {
            false
        }
    }

    /// Reassembled payload (L bytes) once complete.
    pub fn payload(&self) -> Option<Vec<u8>> {
        if !self.complete() {
            return None;
        }
        let mut out = vec![0u8; self.layout.l];
        for (seg, sd) in self.layout.segments.iter().zip(self.segs.iter()) {
            let data = &sd.as_ref()?.data.as_ref()?;
            let start = seg.start * self.t;
            if start >= out.len() {
                break;
            }
            let take = data.len().min(out.len() - start);
            out[start..start + take].copy_from_slice(&data[..take]);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_matches_js_shape() {
        let mut r = mulberry32(0);
        assert_ne!(r(), 0);
    }

    #[test]
    fn layout_edge_cases() {
        assert_eq!(layout(0, 300).unwrap().k, 1);
        assert_eq!(layout(301, 300).unwrap().k, 2);
        assert_eq!(layout(2049 * 100, 100).unwrap().segments.len(), 2);
        assert!(layout(1, 7).is_err());
        assert!(layout(MAX_L + 1, 100).is_err());
    }
}
