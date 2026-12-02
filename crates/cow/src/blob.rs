//! A deduplicated, plane-coded byte range and its binary form.

use crate::error::{Error, Result};
use crate::{ctx, planes, rans};
use rayon::prelude::*;
use std::borrow::Cow;
use std::io::{Read, Seek, SeekFrom};

const MAGIC: &[u8; 4] = b"COWB";
const VERSION: u8 = 2;
const CHECKSUM_LEN: usize = 32;

/// Longest dtype name a blob can carry.
pub(crate) const MAX_DTYPE_LEN: usize = u8::MAX as usize;

/// One stored byte range, split into planes by dtype.
pub(crate) struct Blob<'a> {
    pub dtype: Option<String>,
    pub raw_len: u64,
    pub planes: Vec<Plane<'a>>,
}

/// Plane kind: bytes stored as they are.
const KIND_STORED: u8 = 0;
/// Plane kind: bytes rANS coded.
const KIND_RANS: u8 = 1;
/// Plane kind: the whole BF16 tensor as one context-coded stream, prefixed by the
/// row length as a little-endian u64.
const KIND_CTX_BF16: u8 = 2;
/// Flag added to a stored or rANS plane kind when the blob's F32 planes use the
/// exponent split of [`planes::split_f32_exp`] instead of per-byte planes.
const KIND_EXP_SPLIT: u8 = 4;

/// One entropy-coded (or stored) byte plane; `kind` is one of the `KIND_*` values.
pub(crate) struct Plane<'a> {
    pub kind: u8,
    pub bytes: Cow<'a, [u8]>,
}

/// Whether `v` is a plane kind a blob may carry.
fn kind(v: u8) -> Result<u8> {
    match v {
        KIND_STORED | KIND_RANS | KIND_CTX_BF16 => Ok(v),
        _ if v & !KIND_EXP_SPLIT <= KIND_RANS && v & KIND_EXP_SPLIT != 0 => Ok(v),
        _ => Err(Error::Corrupt("plane kind")),
    }
}

/// Bounds-checked little-endian cursor over a byte slice.
pub(crate) struct Reader<'a>(&'a [u8], usize);

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Reader(b, 0)
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let e = self
            .1
            .checked_add(n)
            .filter(|&e| e <= self.0.len())
            .ok_or(Error::Corrupt("truncated"))?;
        let s = &self.0[self.1..e];
        self.1 = e;
        Ok(s)
    }
    /// Current offset from the start of the slice.
    pub fn pos(&self) -> usize {
        self.1
    }
    /// The bytes between two offsets already passed.
    pub fn span(&self, from: usize, to: usize) -> &'a [u8] {
        &self.0[from..to]
    }
    /// The next `n` bytes without consuming them, if present.
    pub fn peek(&self, n: usize) -> Option<&'a [u8]> {
        self.0.get(self.1..self.1.checked_add(n)?)
    }
    /// Consumes and returns all remaining bytes.
    pub fn rest(&mut self) -> &'a [u8] {
        let s = &self.0[self.1..];
        self.1 = self.0.len();
        s
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

/// Splits `raw` into planes for `dtype` and entropy codes each plane that shrinks.
pub(crate) fn encode_blob(dtype: &Option<String>, raw: &[u8]) -> Blob<'static> {
    encode_blob_with_shape(dtype, raw, 0)
}

/// Like [`encode_blob`], with `cols` the row length in elements (0 when unknown). A BF16
/// blob with a row length that divides its element count is coded with the row-scale
/// context coder when that shrinks it; an F32 blob uses the exponent-split planes.
pub(crate) fn encode_blob_with_shape(
    dtype: &Option<String>,
    raw: &[u8],
    cols: usize,
) -> Blob<'static> {
    let blob = |planes| Blob {
        dtype: dtype.clone(),
        raw_len: raw.len() as u64,
        planes,
    };
    let code = |p: &Vec<u8>, flag: u8| {
        let c = rans::encode(p);
        if c.len() < p.len() {
            Plane {
                kind: KIND_RANS | flag,
                bytes: Cow::Owned(c),
            }
        } else {
            Plane {
                kind: KIND_STORED | flag,
                bytes: Cow::Owned(p.clone()),
            }
        }
    };
    let d = dtype.as_deref();
    if d == Some("BF16")
        && cols > 0
        && !raw.is_empty()
        && raw.len().is_multiple_of(2)
        && (raw.len() / 2).is_multiple_of(cols)
    {
        let mut bytes = (cols as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(&ctx::encode_bf16(raw, cols));
        if bytes.len() < raw.len() {
            return blob(vec![Plane {
                kind: KIND_CTX_BF16,
                bytes: Cow::Owned(bytes),
            }]);
        }
    }
    if d == Some("F32") && cols > 0 && !raw.is_empty() && raw.len().is_multiple_of(4) {
        let planes = planes::split_f32_exp(raw)
            .iter()
            .map(|p| code(p, KIND_EXP_SPLIT))
            .collect();
        return blob(planes);
    }
    let split = match d {
        Some(d) => planes::split(d, raw),
        None => vec![raw.to_vec()],
    };
    blob(split.iter().map(|p| code(p, 0)).collect())
}

/// Number of planes a typed blob of `len` bytes must carry.
fn plane_count(d: &str, len: usize) -> usize {
    let es = planes::elem_size(d);
    if es > 1 && len.is_multiple_of(es) {
        if d == "BF16" {
            2
        } else {
            es
        }
    } else {
        1
    }
}

/// Reconstructs the original bytes of a blob, validating every plane's length.
pub(crate) fn decode_blob(b: &Blob<'_>) -> Result<Vec<u8>> {
    let len = usize::try_from(b.raw_len).map_err(|_| Error::Corrupt("blob length"))?;
    if b.planes.iter().any(|p| p.kind == KIND_CTX_BF16) {
        return decode_ctx_blob(b, len);
    }
    let exp_split = b.planes.iter().any(|p| p.kind & KIND_EXP_SPLIT != 0);
    if exp_split {
        let f32_ok = b.dtype.as_deref() == Some("F32") && len > 0 && len.is_multiple_of(4);
        if !f32_ok || b.planes.iter().any(|p| p.kind & KIND_EXP_SPLIT == 0) {
            return Err(Error::Corrupt("plane shape"));
        }
    }
    let want = if exp_split {
        4
    } else {
        b.dtype.as_deref().map_or(1, |d| plane_count(d, len))
    };
    if b.planes.len() != want {
        return Err(Error::Corrupt("plane shape"));
    }
    let plane_len = len / want;
    let mut ps: Vec<Vec<u8>> = b
        .planes
        .par_iter()
        .map(|p| -> Result<Vec<u8>> {
            let v = if p.kind & KIND_RANS != 0 {
                rans::decode_bounded(&p.bytes, plane_len as u64)?
            } else {
                p.bytes.to_vec()
            };
            if v.len() != plane_len {
                return Err(Error::Corrupt("plane shape"));
            }
            Ok(v)
        })
        .collect::<Result<_>>()?;
    if exp_split {
        return Ok(planes::join_f32_exp(&ps, len));
    }
    Ok(match &b.dtype {
        Some(d) => planes::join(d, &ps, len),
        None => ps.pop().ok_or(Error::Corrupt("missing plane"))?,
    })
}

/// Decodes a blob made of one context-coded BF16 plane.
fn decode_ctx_blob(b: &Blob<'_>, len: usize) -> Result<Vec<u8>> {
    let ok = b.dtype.as_deref() == Some("BF16") && b.planes.len() == 1 && len > 0;
    if !ok || !len.is_multiple_of(2) {
        return Err(Error::Corrupt("plane shape"));
    }
    let mut r = Reader::new(&b.planes[0].bytes);
    let cols = usize::try_from(r.u64()?).map_err(|_| Error::Corrupt("ctx shape"))?;
    ctx::decode_bf16(r.rest(), len, cols)
}

/// Strict 0/1 flag byte.
fn flag(v: u8) -> Result<bool> {
    match v {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::Corrupt("flag byte")),
    }
}

/// Reads the blob fields that follow the optional magic and version.
fn read_body<'a>(r: &mut Reader<'a>) -> Result<Blob<'a>> {
    let typed = flag(r.u8()?)?;
    let dl = r.u8()? as usize;
    let d = String::from_utf8(r.take(dl)?.to_vec()).map_err(|_| Error::Corrupt("dtype"))?;
    let raw_len = r.u64()?;
    let count = r.u8()?;
    let mut planes = Vec::new();
    for _ in 0..count {
        let k = kind(r.u8()?)?;
        let n = usize::try_from(r.u64()?).map_err(|_| Error::Corrupt("plane length"))?;
        planes.push(Plane {
            kind: k,
            bytes: Cow::Borrowed(r.take(n)?),
        });
    }
    if !typed {
        let ok = planes.len() == 1
            && planes[0].kind <= KIND_RANS
            && (planes[0].kind == KIND_RANS || planes[0].bytes.len() as u64 == raw_len);
        if !d.is_empty() || !ok {
            return Err(Error::Corrupt("untyped blob shape"));
        }
    }
    Ok(Blob {
        dtype: typed.then_some(d),
        raw_len,
        planes,
    })
}

fn read_exact_vec(f: &mut impl Read, n: usize) -> Result<Vec<u8>> {
    let mut v = vec![0u8; n];
    f.read_exact(&mut v)?;
    Ok(v)
}

fn read_u64(f: &mut impl Read) -> Result<u64> {
    Ok(u64::from_le_bytes(
        read_exact_vec(f, 8)?.try_into().unwrap(),
    ))
}

/// Reads only the headers of the blob file `f` and returns `(raw_len, total_len)`,
/// where `total_len` is the file size its plane table implies, including the checksum
/// of a current-format blob.
pub(crate) fn stored_layout(f: &mut (impl Read + Seek)) -> Result<(u64, u64)> {
    let head = read_exact_vec(f, 4)?;
    let v2 = head == MAGIC;
    if v2 {
        if read_exact_vec(f, 1)?[0] != VERSION {
            return Err(Error::Corrupt("blob version"));
        }
    } else {
        f.seek(SeekFrom::Start(0))?;
    }
    flag(read_exact_vec(f, 1)?[0])?;
    let dl = read_exact_vec(f, 1)?[0] as i64;
    f.seek(SeekFrom::Current(dl))?;
    let raw_len = read_u64(f)?;
    let count = read_exact_vec(f, 1)?[0];
    let mut pos = f.stream_position()?;
    for _ in 0..count {
        kind(read_exact_vec(f, 1)?[0])?;
        let n = read_u64(f)?;
        pos = pos
            .checked_add(9)
            .and_then(|p| p.checked_add(n))
            .ok_or(Error::Corrupt("plane length"))?;
        f.seek(SeekFrom::Start(pos))?;
    }
    let tail = if v2 { CHECKSUM_LEN as u64 } else { 0 };
    Ok((
        raw_len,
        pos.checked_add(tail)
            .ok_or(Error::Corrupt("plane length"))?,
    ))
}

impl<'a> Blob<'a> {
    /// Detaches the blob from the buffer it was parsed from.
    pub fn into_owned(self) -> Blob<'static> {
        Blob {
            dtype: self.dtype,
            raw_len: self.raw_len,
            planes: self
                .planes
                .into_iter()
                .map(|p| Plane {
                    kind: p.kind,
                    bytes: Cow::Owned(p.bytes.into_owned()),
                })
                .collect(),
        }
    }

    /// Encoded size of all planes in bytes.
    pub fn encoded_len(&self) -> u64 {
        self.planes.iter().map(|p| p.bytes.len() as u64).sum()
    }

    /// Serializes in the current format: magic, version, header, planes, then a blake3 of
    /// every preceding byte. Fails if the dtype or plane count does not fit its field.
    pub fn serialize(&self) -> Result<Vec<u8>> {
        let d = self.dtype.as_deref().unwrap_or("");
        let dl = u8::try_from(d.len())
            .map_err(|_| Error::Invalid("dtype name longer than 255 bytes"))?;
        let count =
            u8::try_from(self.planes.len()).map_err(|_| Error::Invalid("more than 255 planes"))?;
        let mut o = Vec::with_capacity(self.encoded_len() as usize + 64);
        o.extend_from_slice(MAGIC);
        o.push(VERSION);
        o.push(self.dtype.is_some() as u8);
        o.push(dl);
        o.extend_from_slice(d.as_bytes());
        o.extend_from_slice(&self.raw_len.to_le_bytes());
        o.push(count);
        for p in &self.planes {
            o.push(p.kind);
            o.extend_from_slice(&(p.bytes.len() as u64).to_le_bytes());
            o.extend_from_slice(&p.bytes);
        }
        let sum = blake3::hash(&o);
        o.extend_from_slice(sum.as_bytes());
        Ok(o)
    }

    /// Parses one blob at the reader's position, borrowing its plane bytes from the reader's
    /// buffer. Current-format blobs must pass their checksum, hashed in parallel over the
    /// parsed span; blobs without the magic are read as the earlier unchecked layout.
    pub fn read(r: &mut Reader<'a>) -> Result<Blob<'a>> {
        if r.peek(4) != Some(&MAGIC[..]) {
            return read_body(r);
        }
        let start = r.pos();
        r.take(4)?;
        if r.u8()? != VERSION {
            return Err(Error::Corrupt("blob version"));
        }
        let blob = read_body(r)?;
        let end = r.pos();
        let sum = r.take(CHECKSUM_LEN)?;
        let mut h = blake3::Hasher::new();
        h.update_rayon(r.span(start, end));
        if h.finalize().as_bytes()[..] != *sum {
            return Err(Error::Corrupt("blob checksum"));
        }
        Ok(blob)
    }
}
