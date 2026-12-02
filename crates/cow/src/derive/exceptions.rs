//! Exception stream: positions where actual codes differ from predicted codes.
//!
//! Layout: `k: u8`, `count: u64 LE`, `gap_bytes: u64 LE`, the Rice-coded gaps
//! (unary quotient of ones ended by a zero, then `k` low bits, MSB first), then the
//! corrected 4-bit codes packed low nibble first. A gap is the number of
//! unflipped elements since the previous flip.

use crate::error::{Error, Result};

const HEADER: usize = 17;
const MAX_K: u8 = 32;

struct BitWriter {
    bytes: Vec<u8>,
    used: u8,
}

impl BitWriter {
    fn put(&mut self, bit: bool) {
        if self.used == 0 {
            self.bytes.push(0);
        }
        if bit {
            let last = self.bytes.len() - 1;
            self.bytes[last] |= 0x80 >> self.used;
        }
        self.used = (self.used + 1) % 8;
    }
}

struct BitReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl BitReader<'_> {
    fn get(&mut self) -> Option<bool> {
        let b = *self.bytes.get(self.pos / 8)?;
        let bit = b & (0x80 >> (self.pos % 8)) != 0;
        self.pos += 1;
        Some(bit)
    }
}

fn best_k(gaps: &[u64]) -> u8 {
    let mut best = (u64::MAX, 0u8);
    for k in 0..=MAX_K {
        let bits: u64 = gaps.iter().map(|g| (g >> k) + 1 + u64::from(k)).sum();
        if bits < best.0 {
            best = (bits, k);
        }
    }
    best.1
}

/// Encodes the elements of `actual` that differ from `pred`.
pub fn encode(actual: &[u8], pred: &[u8]) -> Result<Vec<u8>> {
    if actual.len() != pred.len() {
        return Err(Error::Invalid("actual and predicted lengths differ"));
    }
    if actual.iter().chain(pred).any(|&c| c > 15) {
        return Err(Error::Invalid("code exceeds 4 bits"));
    }
    let mut gaps = Vec::new();
    let mut fixes = Vec::new();
    let mut next = 0u64;
    for (i, (&a, &p)) in actual.iter().zip(pred).enumerate() {
        if a != p {
            gaps.push(i as u64 - next);
            fixes.push(a);
            next = i as u64 + 1;
        }
    }
    let k = best_k(&gaps);
    let mut w = BitWriter {
        bytes: Vec::new(),
        used: 0,
    };
    for &g in &gaps {
        for _ in 0..(g >> k) {
            w.put(true);
        }
        w.put(false);
        for b in (0..k).rev() {
            w.put((g >> b) & 1 == 1);
        }
    }
    let nibbles = super::nvfp4::pack_codes(&fixes);
    let mut out = Vec::with_capacity(HEADER + w.bytes.len() + nibbles.len());
    out.push(k);
    out.extend_from_slice(&(gaps.len() as u64).to_le_bytes());
    out.extend_from_slice(&(w.bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(&w.bytes);
    out.extend_from_slice(&nibbles);
    Ok(out)
}

/// Applies an exception stream to `pred`, returning the actual codes. Rejects any
/// malformed, non-canonical or out-of-range stream.
pub fn decode(pred: &[u8], exc: &[u8]) -> Result<Vec<u8>> {
    let bad = Error::Corrupt("malformed exception stream");
    if exc.len() < HEADER {
        return Err(bad);
    }
    if pred.iter().any(|&c| c > 15) {
        return Err(Error::Invalid("code exceeds 4 bits"));
    }
    let k = exc[0];
    let count = u64::from_le_bytes(exc[1..9].try_into().unwrap());
    let gap_bytes = u64::from_le_bytes(exc[9..17].try_into().unwrap());
    let body = (exc.len() - HEADER) as u64;
    if k > MAX_K || count > pred.len() as u64 || gap_bytes > body {
        return Err(bad);
    }
    let count = count as usize;
    let gap_bytes = gap_bytes as usize;
    if body - gap_bytes as u64 != count.div_ceil(2) as u64 {
        return Err(bad);
    }
    let gaps = &exc[HEADER..HEADER + gap_bytes];
    let fixes = &exc[HEADER + gap_bytes..];
    if count % 2 == 1 && fixes[fixes.len() - 1] >> 4 != 0 {
        return Err(bad);
    }
    let mut out = pred.to_vec();
    let mut r = BitReader {
        bytes: gaps,
        pos: 0,
    };
    let mut next = 0u64;
    for j in 0..count {
        let mut q = 0u64;
        while r.get().ok_or(Error::Corrupt("truncated gap stream"))? {
            q += 1;
        }
        let mut low = 0u64;
        for _ in 0..k {
            low = low << 1 | u64::from(r.get().ok_or(Error::Corrupt("truncated gap stream"))?);
        }
        let pos = q
            .checked_mul(1u64 << k)
            .and_then(|hi| hi.checked_add(low))
            .and_then(|gap| gap.checked_add(next))
            .filter(|&p| p < pred.len() as u64)
            .ok_or(Error::Corrupt("flip position out of range"))?;
        let b = fixes[j / 2];
        let code = if j % 2 == 0 { b & 15 } else { b >> 4 };
        if code == pred[pos as usize] {
            return Err(Error::Corrupt("exception equals prediction"));
        }
        out[pos as usize] = code;
        next = pos + 1;
    }
    let used = r.pos.div_ceil(8);
    let tail_clear = r.pos.is_multiple_of(8) || gaps[gaps.len() - 1] & (0xffu8 >> (r.pos % 8)) == 0;
    if used != gap_bytes || !tail_clear {
        return Err(bad);
    }
    Ok(out)
}
