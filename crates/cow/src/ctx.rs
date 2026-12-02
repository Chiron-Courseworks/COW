//! Context-selected static rANS coding of BF16 tensors.
//!
//! The exponent plane is coded with one frequency table per row-scale bin, where a row's
//! bin is the quantised mean of its exponent bytes. The sign|mantissa plane is coded with
//! one table per exponent value; exponents with few samples share a single table.

use crate::blob::Reader;
use crate::error::{Error, Result};
use crate::planes;
use crate::rans::{self, DecTable, Table};

/// Two independently rANS-coded planes, used when no row shape applies.
const MODE_PLANES: u8 = 0;
/// One rANS-coded byte stream, used for empty or odd-length data.
const MODE_RAW: u8 = 1;
/// Row-scale and exponent context coding.
const MODE_CTX: u8 = 2;

/// Number of row-scale bins.
const BIN_COUNT: usize = 16;
/// Fewest samples an exponent needs to receive its own sign|mantissa table.
const MIN_TABLE_SAMPLES: u64 = 1024;
/// Context id of the shared sign|mantissa table.
const SHARED: usize = 256;

fn applicable(len: usize, cols: usize) -> bool {
    cols > 0 && len > 0 && len.is_multiple_of(2) && (len / 2).is_multiple_of(cols)
}

fn put_block(out: &mut Vec<u8>, block: &[u8]) {
    out.extend_from_slice(&(block.len() as u64).to_le_bytes());
    out.extend_from_slice(block);
}

fn get_block<'a>(r: &mut Reader<'a>) -> Result<&'a [u8]> {
    let n = usize::try_from(r.u64()?).map_err(|_| Error::Corrupt("ctx block length"))?;
    r.take(n)
}

/// Codes `data` with the two-plane (or raw) coder.
fn encode_planes(data: &[u8]) -> Vec<u8> {
    if data.is_empty() || !data.len().is_multiple_of(2) {
        let mut out = vec![MODE_RAW];
        out.extend_from_slice(&rans::encode(data));
        return out;
    }
    let p = planes::split("BF16", data);
    let mut out = vec![MODE_PLANES];
    put_block(&mut out, &rans::encode(&p[0]));
    out.extend_from_slice(&rans::encode(&p[1]));
    out
}

/// Quantised mean exponent of each row, spread over [`BIN_COUNT`] bins.
fn row_bins(exp: &[u8], cols: usize) -> Vec<u8> {
    let means: Vec<u64> = exp
        .chunks_exact(cols)
        .map(|row| row.iter().map(|&e| e as u64).sum::<u64>() * 2 / cols as u64)
        .collect();
    let lo = *means.iter().min().unwrap();
    let hi = *means.iter().max().unwrap();
    let step = (hi - lo + 1).div_ceil(BIN_COUNT as u64);
    means.iter().map(|&m| ((m - lo) / step) as u8).collect()
}

fn encode_ctx(data: &[u8], cols: usize) -> Vec<u8> {
    let n = data.len() / 2;
    let mut p = planes::split("BF16", data);
    let sm = p.pop().unwrap();
    let exp = p.pop().unwrap();
    let bins = row_bins(&exp, cols);

    let mut bin_counts = vec![[0u64; 256]; BIN_COUNT];
    for (row, &b) in exp.chunks_exact(cols).zip(&bins) {
        for &e in row {
            bin_counts[b as usize][e as usize] += 1;
        }
    }
    let exp_tables: Vec<Option<Table>> = bin_counts
        .iter()
        .map(|c| (c.iter().sum::<u64>() > 0).then(|| rans::table_from_counts(c)))
        .collect();
    let exp_stream = rans::encode_with_tables(&exp, |i| bins[i / cols] as usize, &exp_tables);

    let mut sm_counts = vec![[0u64; 256]; 256];
    for (&e, &s) in exp.iter().zip(&sm) {
        sm_counts[e as usize][s as usize] += 1;
    }
    let mut own = [false; 256];
    let mut shared_counts = [0u64; 256];
    let mut sm_tables: Vec<Option<Table>> = vec![None; 257];
    for e in 0..256 {
        let total: u64 = sm_counts[e].iter().sum();
        if total >= MIN_TABLE_SAMPLES {
            own[e] = true;
            sm_tables[e] = Some(rans::table_from_counts(&sm_counts[e]));
        } else {
            for s in 0..256 {
                shared_counts[s] += sm_counts[e][s];
            }
        }
    }
    if shared_counts.iter().sum::<u64>() > 0 {
        sm_tables[SHARED] = Some(rans::table_from_counts(&shared_counts));
    }
    let sm_stream = rans::encode_with_tables(
        &sm,
        |i| {
            if own[exp[i] as usize] {
                exp[i] as usize
            } else {
                SHARED
            }
        },
        &sm_tables,
    );

    let mut out = vec![MODE_CTX];
    put_block(&mut out, &rans::encode(&bins));
    let mask = exp_tables
        .iter()
        .enumerate()
        .fold(0u16, |m, (b, t)| m | ((t.is_some() as u16) << b));
    out.extend_from_slice(&mask.to_le_bytes());
    for t in exp_tables.iter().flatten() {
        rans::write_table(&mut out, t);
    }
    put_block(&mut out, &exp_stream);
    let mut own_mask = [0u8; 32];
    for e in 0..256 {
        if own[e] {
            own_mask[e / 8] |= 1 << (e % 8);
        }
    }
    out.extend_from_slice(&own_mask);
    out.push(sm_tables[SHARED].is_some() as u8);
    if let Some(t) = &sm_tables[SHARED] {
        rans::write_table(&mut out, t);
    }
    for t in sm_tables[..256].iter().flatten() {
        rans::write_table(&mut out, t);
    }
    debug_assert_eq!(n, exp.len());
    out.extend_from_slice(&sm_stream);
    out
}

/// Encodes a BF16 tensor. `cols` is the row length in elements; when it is zero or does
/// not divide the element count the data is coded as two independent planes. The output
/// is the smaller of the context-coded and plane-coded forms.
pub fn encode_bf16(data: &[u8], cols: usize) -> Vec<u8> {
    let planes = encode_planes(data);
    if !applicable(data.len(), cols) {
        return planes;
    }
    let ctx = encode_ctx(data, cols);
    if ctx.len() < planes.len() {
        ctx
    } else {
        planes
    }
}

fn decode_planes(body: &[u8], len: usize) -> Result<Vec<u8>> {
    if !len.is_multiple_of(2) || len == 0 {
        return Err(Error::Corrupt("ctx plane length"));
    }
    let n = len / 2;
    let mut r = Reader::new(body);
    let exp = rans::decode_bounded(get_block(&mut r)?, n as u64)?;
    let sm = rans::decode_bounded(r.rest(), n as u64)?;
    if exp.len() != n || sm.len() != n {
        return Err(Error::Corrupt("ctx plane length"));
    }
    Ok(planes::join("BF16", &[exp, sm], len))
}

fn decode_ctx(body: &[u8], len: usize, cols: usize) -> Result<Vec<u8>> {
    if !applicable(len, cols) {
        return Err(Error::Corrupt("ctx shape"));
    }
    let n = len / 2;
    let rows = n / cols;
    let mut r = Reader::new(body);
    let bins = rans::decode_bounded(get_block(&mut r)?, rows as u64)?;
    if bins.len() != rows || bins.iter().any(|&b| b as usize >= BIN_COUNT) {
        return Err(Error::Corrupt("ctx row bins"));
    }
    let mask = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
    let mut exp_tables: Vec<Option<DecTable>> = Vec::new();
    for b in 0..BIN_COUNT {
        exp_tables.push(if mask >> b & 1 == 1 {
            Some(DecTable::new(&rans::read_table_compact(&mut r)?))
        } else {
            None
        });
    }
    let exp_stream = get_block(&mut r)?;
    let own_mask: [u8; 32] = r.take(32)?.try_into().unwrap();
    let own = |e: usize| own_mask[e / 8] >> (e % 8) & 1 == 1;
    let mut sm_tables: Vec<Option<DecTable>> = (0..257).map(|_| None).collect();
    match r.u8()? {
        0 => {}
        1 => sm_tables[SHARED] = Some(DecTable::new(&rans::read_table_compact(&mut r)?)),
        _ => return Err(Error::Corrupt("ctx shared flag")),
    }
    for e in (0..256).filter(|&e| own(e)) {
        sm_tables[e] = Some(DecTable::new(&rans::read_table_compact(&mut r)?));
    }
    let exp = rans::decode_runs(exp_stream, n, cols, |r| bins[r] as usize, &exp_tables)?;
    let sm = rans::decode_selected(
        r.rest(),
        &exp,
        |e| if own(e as usize) { e as usize } else { SHARED },
        &sm_tables,
    )?;
    Ok(planes::join("BF16", &[exp, sm], len))
}

/// Decodes a buffer produced by [`encode_bf16`] for a tensor of `len` bytes and row
/// length `cols`. Fails with an error, never a panic, on malformed, truncated or
/// inconsistent input; allocation grows only as symbols decode.
pub fn decode_bf16(enc: &[u8], len: usize, cols: usize) -> Result<Vec<u8>> {
    let (&mode, body) = enc.split_first().ok_or(Error::Corrupt("ctx header"))?;
    let out = match mode {
        MODE_RAW => rans::decode_bounded(body, len as u64)?,
        MODE_PLANES => decode_planes(body, len)?,
        MODE_CTX => decode_ctx(body, len, cols)?,
        _ => return Err(Error::Corrupt("ctx mode")),
    };
    if out.len() != len {
        return Err(Error::Corrupt("ctx length"));
    }
    Ok(out)
}
