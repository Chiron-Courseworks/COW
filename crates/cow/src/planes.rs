//! Reversible byte-plane transforms that expose low-entropy fields of tensor elements.

/// Element width in bytes for a safetensors dtype name.
pub fn elem_size(dtype: &str) -> usize {
    match dtype {
        "BF16" | "F16" | "I16" | "U16" => 2,
        "F32" | "I32" | "U32" => 4,
        "F64" | "I64" | "U64" | "C64" => 8,
        _ => 1,
    }
}

/// Splits `data` into planes. BF16 yields an exponent plane and a sign+mantissa plane;
/// other multi-byte dtypes yield one plane per byte position. Data whose length is not a
/// multiple of the element width, and single-byte dtypes, yield one plane.
pub fn split(dtype: &str, data: &[u8]) -> Vec<Vec<u8>> {
    let es = elem_size(dtype);
    if es == 1 || !data.len().is_multiple_of(es) {
        return vec![data.to_vec()];
    }
    let n = data.len() / es;
    if dtype == "BF16" {
        let mut exp = vec![0u8; n];
        let mut rest = vec![0u8; n];
        for ((c, e), r) in data.chunks_exact(2).zip(&mut exp).zip(&mut rest) {
            let v = u16::from_le_bytes([c[0], c[1]]);
            *e = ((v >> 7) & 0xff) as u8;
            *r = (((v >> 8) & 0x80) | (v & 0x7f)) as u8;
        }
        return vec![exp, rest];
    }
    let mut planes = vec![vec![0u8; n]; es];
    for (k, p) in planes.iter_mut().enumerate() {
        for (dst, c) in p.iter_mut().zip(data.chunks_exact(es)) {
            *dst = c[k];
        }
    }
    planes
}

/// Inverse of [`split`]; `len` is the original byte length.
pub fn join(dtype: &str, planes: &[Vec<u8>], len: usize) -> Vec<u8> {
    let es = elem_size(dtype);
    if es == 1 || !len.is_multiple_of(es) {
        return planes[0].clone();
    }
    let n = len / es;
    if dtype == "BF16" {
        let mut out = vec![0u8; len];
        for ((o, &e), &r) in out
            .chunks_exact_mut(2)
            .zip(&planes[0][..n])
            .zip(&planes[1][..n])
        {
            let (e, r) = (e as u16, r as u16);
            let v = ((r & 0x80) << 8) | (e << 7) | (r & 0x7f);
            o.copy_from_slice(&v.to_le_bytes());
        }
        return out;
    }
    let mut out = vec![0u8; len];
    for (k, p) in planes.iter().enumerate() {
        for (o, &b) in out.chunks_exact_mut(es).zip(&p[..n]) {
            o[k] = b;
        }
    }
    out
}

/// Splits little-endian F32 data into four byte planes: the 8 exponent bits, the sign
/// with the top 7 mantissa bits, the middle mantissa byte and the low mantissa byte.
/// Data whose length is not a multiple of 4 yields one plane.
pub fn split_f32_exp(data: &[u8]) -> Vec<Vec<u8>> {
    if !data.len().is_multiple_of(4) {
        return vec![data.to_vec()];
    }
    let n = data.len() / 4;
    let mut planes: Vec<Vec<u8>> = (0..4).map(|_| Vec::with_capacity(n)).collect();
    for c in data.chunks_exact(4) {
        let v = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        planes[0].push(((v >> 23) & 0xff) as u8);
        planes[1].push((((v >> 24) & 0x80) | ((v >> 16) & 0x7f)) as u8);
        planes[2].push((v >> 8) as u8);
        planes[3].push(v as u8);
    }
    planes
}

/// Inverse of [`split_f32_exp`]; `len` is the original byte length.
pub fn join_f32_exp(planes: &[Vec<u8>], len: usize) -> Vec<u8> {
    if !len.is_multiple_of(4) {
        return planes[0].clone();
    }
    let mut out = Vec::with_capacity(len);
    for (((&e, &h), &m), &l) in planes[0]
        .iter()
        .zip(&planes[1])
        .zip(&planes[2])
        .zip(&planes[3])
        .take(len / 4)
    {
        let (e, h, m, l) = (e as u32, h as u32, m as u32, l as u32);
        let v = ((h & 0x80) << 24) | (e << 23) | ((h & 0x7f) << 16) | (m << 8) | l;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}
