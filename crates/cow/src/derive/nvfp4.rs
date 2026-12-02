//! NVFP4 element prediction: E4M3 block scales, E2M1 nearest-level rounding.

use crate::error::{Error, Result};

/// Elements sharing one block scale.
pub const BLOCK: usize = 16;

const MIDPOINTS: [f32; 7] = [0.25, 0.75, 1.25, 1.75, 2.5, 3.5, 5.0];

/// Decodes an E4M3 (finite-only) byte: bias 7, subnormals, NaN at 0x7f and 0xff.
pub fn e4m3_to_f32(b: u8) -> f32 {
    let neg = b & 0x80 != 0;
    let exp = i32::from((b >> 3) & 0xf);
    let man = f32::from(b & 7);
    let mag = if exp == 15 && b & 7 == 7 {
        return f32::NAN;
    } else if exp == 0 {
        man / 8.0 * 2f32.powi(-6)
    } else {
        (1.0 + man / 8.0) * 2f32.powi(exp - 7)
    };
    if neg {
        -mag
    } else {
        mag
    }
}

/// Rounds a BF16-widened f32 bit pattern value to nearest-even BF16 bytes.
pub fn f32_to_bf16_bytes(x: f32) -> [u8; 2] {
    let bits = x.to_bits();
    let out = if x.is_nan() {
        ((bits >> 16) | 0x40) as u16
    } else {
        let lsb = (bits >> 16) & 1;
        ((bits.wrapping_add(0x7fff + lsb)) >> 16) as u16
    };
    out.to_le_bytes()
}

/// Maps a scaled value to its 4-bit E2M1 code: sign bit 3 set iff `q < 0`,
/// magnitude index of the nearest level, exact midpoints to the even index,
/// NaN to the largest magnitude.
pub fn e2m1_code(q: f32) -> u8 {
    let sign = u8::from(q < 0.0) << 3;
    let m = q.abs();
    if m.is_nan() {
        return sign | 7;
    }
    let mut i = MIDPOINTS.iter().filter(|&&mid| mid < m).count();
    if i < 7 && m == MIDPOINTS[i] && i % 2 == 1 {
        i += 1;
    }
    sign | i as u8
}

/// Predicts each element's code as `e2m1_code(w / (s * g))` with `s` the E4M3
/// scale of its block of `block` elements; `parent` holds little-endian BF16 values.
pub fn predict_codes(parent: &[u8], scales: &[u8], g: f32, block: usize) -> Result<Vec<u8>> {
    if block == 0 || !parent.len().is_multiple_of(2) {
        return Err(Error::Invalid("parent is not whole BF16 values"));
    }
    let n = parent.len() / 2;
    if scales.len() != n.div_ceil(block) {
        return Err(Error::Invalid("scale count does not match block count"));
    }
    let mut out = Vec::with_capacity(n);
    for (chunk, &sb) in parent.chunks(2 * block).zip(scales) {
        let sg = e4m3_to_f32(sb) * g;
        for v in chunk.chunks_exact(2) {
            let w = f32::from_bits(u32::from(u16::from_le_bytes([v[0], v[1]])) << 16);
            out.push(e2m1_code(w / sg));
        }
    }
    Ok(out)
}

/// Packs 4-bit codes two per byte, first element in the low nibble; an odd
/// final element leaves the high nibble zero.
pub fn pack_codes(codes: &[u8]) -> Vec<u8> {
    codes
        .chunks(2)
        .map(|c| (c[0] & 15) | (c.get(1).copied().unwrap_or(0) & 15) << 4)
        .collect()
}

/// Unpacks `n` codes; the length must be exact and any padding nibble zero.
pub fn unpack_codes(packed: &[u8], n: usize) -> Result<Vec<u8>> {
    if packed.len() != n.div_ceil(2) {
        return Err(Error::Invalid("packed length does not match element count"));
    }
    if n % 2 == 1 && packed[packed.len() - 1] >> 4 != 0 {
        return Err(Error::Invalid("nonzero padding nibble"));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = packed[i / 2];
        out.push(if i % 2 == 0 { b & 15 } else { b >> 4 });
    }
    Ok(out)
}
