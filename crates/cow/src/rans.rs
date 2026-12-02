//! Static-table 32-bit rANS entropy coder over bytes, using four interleaved states.
//!
//! Symbol `i` is coded by state `i % 4`. All states share one byte stream. The encoder
//! visits symbols in reverse order and the decoder in forward order, so renormalisation
//! bytes are consumed in exactly the order they were produced.
//!
//! State invariant: every state lies in `[RANS_L, RANS_L << 8)` between symbols. A decode
//! step maps `x` to `freq * (x >> PROB_BITS) + bias` with `bias < freq`, which is at least
//! `freq << 8 >= 256` and below `2^31`. Reading at most two bytes then lifts it to at
//! least `2^24 >= RANS_L` without leaving the range, so two conditional reads suffice.

use crate::error::{Error, Result};

const PROB_BITS: u32 = 15;
const PROB_SCALE: u32 = 1 << PROB_BITS;
/// Lower bound of the coder state; a multiple of `PROB_SCALE` so one byte of
/// renormalisation always restores the invariant `RANS_L <= x < RANS_L << 8`.
const RANS_L: u32 = 1 << 23;

/// Number of interleaved coder states.
const LANES: usize = 4;
/// Bytes holding the initial states at the start of a stream.
const STATE_BYTES: usize = 4 * LANES;
/// Symbols decoded between truncation checks and output growth; a multiple of `LANES`.
const BLOCK: usize = 1 << 16;

/// Output length limit applied by [`decode`].
pub const DEFAULT_MAX_LEN: u64 = 1 << 32;

/// Output bytes reserved up front when decoding, regardless of the declared length.
const PREALLOC_CAP: usize = 1 << 24;

/// Scales raw symbol counts to frequencies summing to `PROB_SCALE`, keeping every
/// present symbol at frequency >= 1.
fn normalize(counts: &[u64; 256]) -> [u32; 256] {
    let total: u64 = counts.iter().sum();
    let mut freq = [0u32; 256];
    let mut sum: i64 = 0;
    for i in 0..256 {
        if counts[i] > 0 {
            let f = ((counts[i] as u128 * PROB_SCALE as u128) / total as u128) as u32;
            freq[i] = f.max(1);
            sum += freq[i] as i64;
        }
    }
    let mut diff = PROB_SCALE as i64 - sum;
    while diff != 0 {
        if diff > 0 {
            let i = (0..256).max_by_key(|&i| freq[i]).unwrap();
            freq[i] += diff as u32;
            diff = 0;
        } else {
            let i = (0..256)
                .filter(|&i| freq[i] > 1)
                .max_by_key(|&i| freq[i])
                .unwrap();
            let take = ((-diff) as u32).min(freq[i] - 1);
            freq[i] -= take;
            diff += take as i64;
        }
    }
    freq
}

/// Encoder entry for one symbol: renormalisation bound, reciprocal of the frequency and
/// cumulative start.
#[derive(Clone, Copy)]
struct EncSym {
    x_max: u32,
    freq: u32,
    start: u32,
    mul: u32,
    shift: u32,
}

type EncTable = Box<[EncSym; 256]>;

/// Builds the encoder entries for a normalised table. The division by a symbol's
/// frequency is replaced by `((x * mul) >> 32) + x) >> shift`, exact for every 32-bit `x`.
fn enc_table(t: &Table) -> EncTable {
    let zero = EncSym {
        x_max: 0,
        freq: 0,
        start: 0,
        mul: 0,
        shift: 0,
    };
    let mut e = Box::new([zero; 256]);
    let mut acc = 0u32;
    for i in 0..256 {
        let f = t[i];
        if f > 0 {
            let shift = 32 - (f - 1).leading_zeros();
            let mul = ((((1u64 << shift) - f as u64) << 32) / f as u64 + 1) as u32;
            e[i] = EncSym {
                x_max: ((RANS_L >> PROB_BITS) << 8) * f,
                freq: f,
                start: acc,
                mul,
                shift,
            };
        }
        acc += f;
    }
    e
}

/// Encodes one symbol into state `x`, emitting at most two renormalisation bytes.
#[inline(always)]
fn enc_step(t: &[EncSym; 256], x: &mut u32, sym: u8, out: &mut Vec<u8>) {
    let e = &t[sym as usize];
    assert!(e.freq != 0, "symbol without frequency");
    let mut v = *x;
    if v >= e.x_max {
        out.push(v as u8);
        v >>= 8;
        if v >= e.x_max {
            out.push(v as u8);
            v >>= 8;
        }
    }
    let q = ((((v as u64 * e.mul as u64) >> 32) + v as u64) >> e.shift) as u32;
    let r = v - q * e.freq;
    *x = (q << PROB_BITS) + r + e.start;
}

/// Appends the interleaved coding of `syms` to `out`: the four initial states as
/// big-endian u32 followed by the renormalisation bytes. Symbol `i` uses the table
/// returned by `table_for(i)`.
fn encode_interleaved<'t>(
    syms: &[u8],
    table_for: impl Fn(usize) -> &'t [EncSym; 256],
    out: &mut Vec<u8>,
) {
    let base = out.len();
    out.resize(base + STATE_BYTES, 0);
    out.reserve(syms.len() / 2 + 16);
    let mut x = [RANS_L; LANES];
    let full = syms.len() / LANES * LANES;
    for i in (full..syms.len()).rev() {
        enc_step(table_for(i), &mut x[i - full], syms[i], out);
    }
    for (c, chunk) in syms[..full].chunks_exact(LANES).enumerate().rev() {
        for k in (0..LANES).rev() {
            enc_step(table_for(c * LANES + k), &mut x[k], chunk[k], out);
        }
    }
    out[base + STATE_BYTES..].reverse();
    for k in 0..LANES {
        out[base + 4 * k..base + 4 * k + 4].copy_from_slice(&x[k].to_be_bytes());
    }
}

/// Encodes `data`. Output layout: u64 length, 256 little-endian u16 frequencies
/// (omitted when the input is empty), four big-endian u32 initial states, then the
/// rANS byte stream shared by the four states.
pub fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + 600);
    out.extend_from_slice(&(data.len() as u64).to_le_bytes());
    if data.is_empty() {
        return out;
    }
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let freq = normalize(&counts);
    for f in freq {
        out.extend_from_slice(&(f as u16).to_le_bytes());
    }
    let table = enc_table(&freq);
    encode_interleaved(data, |_| &*table, &mut out);
    out
}

/// Decodes a buffer produced by [`encode`], refusing outputs over [`DEFAULT_MAX_LEN`].
pub fn decode(buf: &[u8]) -> Result<Vec<u8>> {
    decode_bounded(buf, DEFAULT_MAX_LEN)
}

/// Parses and validates the frequency table at the start of the stream section.
fn read_table(table: &[u8]) -> Result<Table> {
    let mut freq = [0u32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        let f = u16::from_le_bytes([table[2 * i], table[2 * i + 1]]) as u32;
        if f > PROB_SCALE - acc {
            return Err(Error::Corrupt("rans frequencies"));
        }
        freq[i] = f;
        acc += f;
    }
    if acc != PROB_SCALE {
        return Err(Error::Corrupt("rans frequency sum"));
    }
    Ok(freq)
}

/// Decodes a buffer produced by [`encode`]. Fails with an error, never a panic or an
/// allocation beyond `max_len`, on any malformed, truncated or oversize input.
pub fn decode_bounded(buf: &[u8], max_len: u64) -> Result<Vec<u8>> {
    if buf.len() < 8 {
        return Err(Error::Corrupt("rans header"));
    }
    let declared = u64::from_le_bytes(buf[..8].try_into().unwrap());
    if declared > max_len {
        return Err(Error::Corrupt("rans length exceeds limit"));
    }
    let n = usize::try_from(declared).map_err(|_| Error::Corrupt("rans length exceeds limit"))?;
    if n == 0 {
        return if buf.len() == 8 {
            Ok(Vec::new())
        } else {
            Err(Error::Corrupt("rans trailing bytes"))
        };
    }
    if buf.len() < 8 + 512 + STATE_BYTES {
        return Err(Error::Corrupt("rans table"));
    }
    let table = DecTable::new(&read_table(&buf[8..8 + 512])?);
    decode_interleaved(&buf[8 + 512..], n, |_| Ok(&table))
}

/// A normalised frequency table: 256 frequencies summing to the coder's probability scale.
pub(crate) type Table = [u32; 256];

/// Builds a [`Table`] from raw symbol counts; the counts must have a non-zero total.
pub(crate) fn table_from_counts(counts: &[u64; 256]) -> Table {
    normalize(counts)
}

/// Appends a compact table: a 256-bit presence mask followed by one little-endian u16
/// frequency per present symbol.
pub(crate) fn write_table(out: &mut Vec<u8>, t: &Table) {
    let mut mask = [0u8; 32];
    for i in 0..256 {
        if t[i] > 0 {
            mask[i / 8] |= 1 << (i % 8);
        }
    }
    out.extend_from_slice(&mask);
    for &f in t.iter().filter(|&&f| f > 0) {
        out.extend_from_slice(&(f as u16).to_le_bytes());
    }
}

/// Reads a table written by [`write_table`], validating that the frequencies are non-zero
/// for present symbols and sum exactly to the probability scale.
pub(crate) fn read_table_compact(r: &mut crate::blob::Reader) -> Result<Table> {
    let mask: [u8; 32] = r.take(32)?.try_into().unwrap();
    let mut t = [0u32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        if mask[i / 8] >> (i % 8) & 1 == 1 {
            let b = r.take(2)?;
            let f = u16::from_le_bytes([b[0], b[1]]) as u32;
            if f == 0 || f > PROB_SCALE - acc {
                return Err(Error::Corrupt("rans frequencies"));
            }
            t[i] = f;
            acc += f;
        }
    }
    if acc != PROB_SCALE {
        return Err(Error::Corrupt("rans frequency sum"));
    }
    Ok(t)
}

/// Encodes `syms` as one interleaved rANS stream (initial states included, no header);
/// symbol `i` is coded with `tables[ctx(i)]`, which must contain every symbol it is
/// asked to code.
pub(crate) fn encode_with_tables(
    syms: &[u8],
    ctx: impl Fn(usize) -> usize,
    tables: &[Option<Table>],
) -> Vec<u8> {
    let enc: Vec<Option<EncTable>> = tables.iter().map(|t| t.as_ref().map(enc_table)).collect();
    let mut out = Vec::new();
    encode_interleaved(
        syms,
        |i| &**enc[ctx(i)].as_ref().expect("table for context"),
        &mut out,
    );
    out
}

/// A [`Table`] expanded for decoding: per-symbol frequencies and one packed entry per
/// probability slot holding the symbol (low 8 bits) and the slot's offset from the start
/// of its symbol's range (high bits).
pub(crate) struct DecTable {
    freq: [u32; 256],
    slots: Box<[u32; PROB_SCALE as usize]>,
}

impl DecTable {
    /// Expands a validated table.
    pub(crate) fn new(t: &Table) -> Self {
        let mut slots: Box<[u32; PROB_SCALE as usize]> = vec![0u32; PROB_SCALE as usize]
            .into_boxed_slice()
            .try_into()
            .unwrap();
        let mut acc = 0usize;
        for (i, &f) in t.iter().enumerate() {
            for j in 0..f as usize {
                slots[acc + j] = i as u32 | (j as u32) << 8;
            }
            acc += f as usize;
        }
        DecTable { freq: *t, slots }
    }
}

/// Reads one stream byte, or zero past the end; the cursor still advances so a later
/// check of `pos > s.len()` detects truncation.
#[inline(always)]
fn take_byte(s: &[u8], pos: &mut usize) -> u32 {
    let b = s.get(*pos).copied().unwrap_or(0);
    *pos += 1;
    b as u32
}

/// Decodes one symbol from state `x` and renormalises it with at most two stream bytes.
#[inline(always)]
fn dec_step(t: &DecTable, x: &mut u32, s: &[u8], pos: &mut usize) -> u8 {
    let v = *x;
    let e = t.slots[(v & (PROB_SCALE - 1)) as usize];
    let sym = e as u8;
    let mut v = t.freq[sym as usize] * (v >> PROB_BITS) + (e >> 8);
    if v < RANS_L {
        v = (v << 8) | take_byte(s, pos);
        if v < RANS_L {
            v = (v << 8) | take_byte(s, pos);
        }
    }
    *x = v;
    sym
}

/// Coder states of the interleaved decoder.
pub(crate) type States = [u32; LANES];

/// Reads the initial states and drives `fill` over consecutive blocks of the output.
/// `fill(out, start, x, s, pos)` decodes the symbols `start..start + out.len()` into `out`,
/// where `start` is a multiple of [`LANES`]. Output grows one block at a time as symbols
/// decode and every block ends with a truncation check, so a truncated or malformed
/// stream fails before any allocation proportional to `n`.
pub(crate) fn decode_blocks(
    s: &[u8],
    n: usize,
    mut fill: impl FnMut(&mut [u8], usize, &mut States, &[u8], &mut usize) -> Result<()>,
) -> Result<Vec<u8>> {
    if s.len() < STATE_BYTES {
        return Err(Error::Corrupt("rans stream truncated"));
    }
    let mut x = [0u32; LANES];
    for k in 0..LANES {
        x[k] = u32::from_be_bytes(s[4 * k..4 * k + 4].try_into().unwrap());
        if !(RANS_L..RANS_L << 8).contains(&x[k]) {
            return Err(Error::Corrupt("rans initial state"));
        }
    }
    let mut pos = STATE_BYTES;
    let mut out: Vec<u8> = Vec::with_capacity(n.min(PREALLOC_CAP));
    let mut base = 0;
    while base < n {
        let len = (n - base).min(BLOCK);
        let at = out.len();
        out.resize(at + len, 0);
        fill(&mut out[at..], base, &mut x, s, &mut pos)?;
        if pos > s.len() {
            return Err(Error::Corrupt("rans stream truncated"));
        }
        base += len;
    }
    if x.iter().any(|&v| v != RANS_L) || pos != s.len() {
        return Err(Error::Corrupt("rans stream residue"));
    }
    Ok(out)
}

/// Decodes `n` symbols from a stream made by [`encode_interleaved`]; symbol `i` uses the
/// table returned by `table_for(i)`.
fn decode_interleaved<'t>(
    s: &[u8],
    n: usize,
    table_for: impl Fn(usize) -> Result<&'t DecTable>,
) -> Result<Vec<u8>> {
    decode_blocks(s, n, |out, start, x, s, pos| {
        let mut i = start;
        let mut chunks = out.chunks_exact_mut(LANES);
        for c in &mut chunks {
            for k in 0..LANES {
                c[k] = dec_step(table_for(i + k)?, &mut x[k], s, pos);
            }
            i += LANES;
        }
        for (k, o) in chunks.into_remainder().iter_mut().enumerate() {
            *o = dec_step(table_for(i + k)?, &mut x[k], s, pos);
        }
        Ok(())
    })
}

/// Decodes `out.len()` consecutive symbols with one table, the first of which belongs to
/// lane `lane`.
#[inline(always)]
fn dec_run(
    t: &DecTable,
    out: &mut [u8],
    mut lane: usize,
    x: &mut States,
    s: &[u8],
    pos: &mut usize,
) {
    let mut i = 0;
    while lane != 0 && i < out.len() {
        out[i] = dec_step(t, &mut x[lane], s, pos);
        i += 1;
        lane = (lane + 1) % LANES;
    }
    let mut chunks = out[i..].chunks_exact_mut(LANES);
    for c in &mut chunks {
        for k in 0..LANES {
            c[k] = dec_step(t, &mut x[k], s, pos);
        }
    }
    for (k, o) in chunks.into_remainder().iter_mut().enumerate() {
        *o = dec_step(t, &mut x[k], s, pos);
    }
}

/// Decodes `n` symbols grouped in consecutive runs of `run` symbols (the last may be
/// shorter); run `r` uses `tables[table_of_run(r)]`. Fails when a run names an absent
/// table.
pub(crate) fn decode_runs(
    s: &[u8],
    n: usize,
    run: usize,
    table_of_run: impl Fn(usize) -> usize,
    tables: &[Option<DecTable>],
) -> Result<Vec<u8>> {
    if run == 0 {
        return Err(Error::Corrupt("rans context"));
    }
    decode_blocks(s, n, |out, start, x, s, pos| {
        let mut g = start;
        let mut o = 0;
        while o < out.len() {
            let r = g / run;
            let t = tables
                .get(table_of_run(r))
                .and_then(|t| t.as_ref())
                .ok_or(Error::Corrupt("rans context"))?;
            let take = ((r + 1) * run - g).min(out.len() - o);
            dec_run(t, &mut out[o..o + take], g % LANES, x, s, pos);
            g += take;
            o += take;
        }
        Ok(())
    })
}

/// Decodes `sel.len()` symbols where symbol `i` uses `tables[table_of_sel[sel[i]]]`;
/// `sel` is the already-decoded selector byte of each symbol. Fails when a selector that
/// occurs names an absent table.
pub(crate) fn decode_selected(
    s: &[u8],
    sel: &[u8],
    table_of_sel: impl Fn(u8) -> usize,
    tables: &[Option<DecTable>],
) -> Result<Vec<u8>> {
    let mut seen = [false; 256];
    for &b in sel {
        seen[b as usize] = true;
    }
    let mut lut: [Option<&DecTable>; 256] = [None; 256];
    let mut any: Option<&DecTable> = None;
    for (b, (&present, slot)) in seen.iter().zip(lut.iter_mut()).enumerate() {
        if present {
            let t = tables
                .get(table_of_sel(b as u8))
                .and_then(|t| t.as_ref())
                .ok_or(Error::Corrupt("rans context"))?;
            *slot = Some(t);
            any = Some(t);
        }
    }
    let Some(fallback) = any else {
        return decode_blocks(s, 0, |_, _, _, _, _| Ok(()));
    };
    let lut: Vec<&DecTable> = lut.iter().map(|t| t.unwrap_or(fallback)).collect();
    decode_blocks(s, sel.len(), |out, start, x, s, pos| {
        let ids = &sel[start..start + out.len()];
        let mut chunks = out.chunks_exact_mut(LANES);
        let mut idc = ids.chunks_exact(LANES);
        for (c, e) in (&mut chunks).zip(&mut idc) {
            for k in 0..LANES {
                c[k] = dec_step(lut[e[k] as usize], &mut x[k], s, pos);
            }
        }
        for (k, (o, &e)) in chunks
            .into_remainder()
            .iter_mut()
            .zip(idc.remainder())
            .enumerate()
        {
            *o = dec_step(lut[e as usize], &mut x[k], s, pos);
        }
        Ok(())
    })
}
