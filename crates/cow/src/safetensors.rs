//! Minimal safetensors layout reader: locates tensor byte ranges and the gaps between them.

/// A contiguous byte range of a file and how to interpret it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub start: usize,
    pub end: usize,
    /// Tensor dtype, or `None` for header, padding and trailing bytes.
    pub dtype: Option<String>,
    /// Tensor shape from the header when present and well formed.
    pub shape: Option<Vec<usize>>,
}

impl Segment {
    /// Row length in elements: the last dimension of a tensor of rank two or more, else 0.
    pub fn cols(&self) -> usize {
        match &self.shape {
            Some(s) if s.len() >= 2 => s[s.len() - 1],
            _ => 0,
        }
    }
}

/// Splits every segment longer than `chunk_bytes` into consecutive chunks covering the same
/// bytes. Chunk boundaries fall on element boundaries and, for tensors with a row length,
/// on row boundaries (a chunk holds at least one row); untyped segments split anywhere.
/// Smaller segments pass through unchanged and every chunk keeps its tensor's dtype and shape.
pub fn chunked(segs: Vec<Segment>, chunk_bytes: usize) -> Vec<Segment> {
    let mut out = Vec::with_capacity(segs.len());
    for s in segs {
        let len = s.end - s.start;
        let es = s.dtype.as_deref().map_or(1, crate::planes::elem_size);
        let unit = s.cols().saturating_mul(es).max(es);
        let size = match (chunk_bytes / unit).checked_mul(unit) {
            Some(v) if v > 0 => v,
            _ => unit,
        };
        if len <= chunk_bytes.max(1) || size >= len {
            out.push(s);
            continue;
        }
        let mut a = s.start;
        while a < s.end {
            let b = a.saturating_add(size).min(s.end);
            out.push(Segment {
                start: a,
                end: b,
                dtype: s.dtype.clone(),
                shape: s.shape.clone(),
            });
            a = b;
        }
    }
    out
}

/// Partitions `file` into consecutive segments covering every byte exactly once.
/// Input that is not a well-formed safetensors file becomes a single untyped segment.
pub fn segments(file: &[u8]) -> Vec<Segment> {
    parse(file).unwrap_or_else(|| {
        vec![Segment {
            start: 0,
            end: file.len(),
            dtype: None,
            shape: None,
        }]
    })
}

fn parse(file: &[u8]) -> Option<Vec<Segment>> {
    if file.len() < 8 {
        return None;
    }
    let hlen = u64::from_le_bytes(file[..8].try_into().ok()?) as usize;
    let data_start = 8usize.checked_add(hlen)?;
    if data_start > file.len() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&file[8..data_start]).ok()?;
    let obj = json.as_object()?;
    let mut ts: Vec<(usize, usize, String, Option<Vec<usize>>)> = Vec::new();
    for (k, v) in obj {
        if k == "__metadata__" {
            continue;
        }
        let dtype = v.get("dtype")?.as_str()?.to_string();
        if dtype.is_empty()
            || dtype.len() > 24
            || !dtype
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return None;
        }
        let off = v.get("data_offsets")?.as_array()?;
        let a = data_start.checked_add(off.first()?.as_u64()? as usize)?;
        let b = data_start.checked_add(off.get(1)?.as_u64()? as usize)?;
        if a > b || b > file.len() {
            return None;
        }
        let shape = v.get("shape").and_then(|s| s.as_array()).and_then(|s| {
            s.iter()
                .map(|d| d.as_u64().and_then(|d| usize::try_from(d).ok()))
                .collect::<Option<Vec<usize>>>()
        });
        if b > a {
            ts.push((a, b, dtype, shape));
        }
    }
    ts.sort();
    let mut segs = vec![Segment {
        start: 0,
        end: data_start,
        dtype: None,
        shape: None,
    }];
    let mut cur = data_start;
    for (a, b, dtype, shape) in ts {
        if a < cur {
            return None;
        }
        if a > cur {
            segs.push(Segment {
                start: cur,
                end: a,
                dtype: None,
                shape: None,
            });
        }
        segs.push(Segment {
            start: a,
            end: b,
            dtype: Some(dtype),
            shape,
        });
        cur = b;
    }
    if cur < file.len() {
        segs.push(Segment {
            start: cur,
            end: file.len(),
            dtype: None,
            shape: None,
        });
    }
    Some(segs)
}
