//! Content-addressed archive of model files with per-segment plane coding.

use crate::blob::{decode_blob, encode_blob, Blob, Reader, MAX_DTYPE_LEN};
use crate::error::{Error, Result};
use crate::safetensors;
use rayon::prelude::*;
use std::collections::HashMap;

const MAGIC: &[u8; 4] = b"COW1";

/// Size accounting for an archive, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Total size of every file added.
    pub original: u64,
    /// Total size of the unique segments after deduplication.
    pub unique: u64,
    /// Total size of the encoded unique segments.
    pub encoded: u64,
}

impl Stats {
    /// Fraction of the original size saved, in `0.0..=1.0` (negative if the archive grew).
    pub fn saved(&self) -> f64 {
        if self.original == 0 {
            0.0
        } else {
            1.0 - self.encoded as f64 / self.original as f64
        }
    }
}

/// A set of named files stored losslessly with cross-file segment deduplication.
#[derive(Default)]
pub struct Archive {
    blobs: Vec<Blob<'static>>,
    index: HashMap<([u8; 32], Option<String>), usize>,
    files: Vec<(String, Vec<usize>)>,
    original: u64,
}

impl Archive {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `data` under `name`, storing only segments not already present. A tensor
    /// whose dtype name exceeds 255 bytes is stored as an untyped segment.
    pub fn add(&mut self, name: &str, data: &[u8]) {
        let mut segs = safetensors::segments(data);
        for s in &mut segs {
            if s.dtype.as_ref().is_some_and(|d| d.len() > MAX_DTYPE_LEN) {
                s.dtype = None;
            }
        }
        let hashed: Vec<_> = segs
            .par_iter()
            .map(|s| (*blake3::hash(&data[s.start..s.end]).as_bytes(), s))
            .collect();
        let mut new: Vec<([u8; 32], &safetensors::Segment)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (h, s) in &hashed {
            let key = (*h, s.dtype.clone());
            if !self.index.contains_key(&key) && seen.insert(key) {
                new.push((*h, s));
            }
        }
        let built: Vec<Blob<'static>> = new
            .par_iter()
            .map(|(_, s)| encode_blob(&s.dtype, &data[s.start..s.end]))
            .collect();
        for ((h, s), blob) in new.iter().zip(built) {
            self.index.insert((*h, s.dtype.clone()), self.blobs.len());
            self.blobs.push(blob);
        }
        let refs = hashed
            .iter()
            .map(|(h, s)| self.index[&(*h, s.dtype.clone())])
            .collect();
        self.files.push((name.to_string(), refs));
        self.original += data.len() as u64;
    }

    /// Reads and adds the file at `path` (memory-mapped) under `name`.
    pub fn add_path(&mut self, name: &str, path: &std::path::Path) -> Result<()> {
        let f = std::fs::File::open(path)?;
        let map = unsafe { memmap2::Mmap::map(&f)? };
        self.add(name, &map);
        Ok(())
    }

    /// Names of the stored files in insertion order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(n, _)| n.as_str())
    }

    /// Size accounting for the current contents.
    pub fn stats(&self) -> Stats {
        Stats {
            original: self.original,
            unique: self.blobs.iter().map(|b| b.raw_len).sum(),
            encoded: self
                .blobs
                .iter()
                .flat_map(|b| &b.planes)
                .map(|p| p.bytes.len() as u64)
                .sum(),
        }
    }

    /// Reconstructs the exact bytes of the file stored as `name`.
    pub fn restore(&self, name: &str) -> Result<Vec<u8>> {
        let (_, refs) = self
            .files
            .iter()
            .find(|(n, _)| n == name)
            .ok_or_else(|| Error::NotFound(name.into()))?;
        let mut out = Vec::new();
        let mut cache: HashMap<usize, Vec<u8>> = HashMap::new();
        for &r in refs {
            if let Some(c) = cache.get(&r) {
                out.extend_from_slice(c);
            } else {
                let d = decode_blob(self.blobs.get(r).ok_or(Error::Corrupt("blob index"))?)?;
                out.extend_from_slice(&d);
                cache.insert(r, d);
            }
        }
        Ok(out)
    }

    /// Serializes the archive.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.try_to_bytes()
            .expect("archive blobs satisfy the format limits")
    }

    /// Serializes the archive, failing if a blob exceeds a format limit.
    pub fn try_to_bytes(&self) -> Result<Vec<u8>> {
        let mut o = Vec::new();
        o.extend_from_slice(MAGIC);
        o.extend_from_slice(&(self.blobs.len() as u64).to_le_bytes());
        for b in &self.blobs {
            o.extend_from_slice(&b.serialize()?);
        }
        o.extend_from_slice(&(self.files.len() as u64).to_le_bytes());
        for (n, refs) in &self.files {
            o.extend_from_slice(&(n.len() as u32).to_le_bytes());
            o.extend_from_slice(n.as_bytes());
            o.extend_from_slice(&(refs.len() as u64).to_le_bytes());
            for r in refs {
                o.extend_from_slice(&(*r as u64).to_le_bytes());
            }
        }
        Ok(o)
    }

    /// Parses an archive produced by [`Archive::to_bytes`].
    pub fn from_bytes(buf: &[u8]) -> Result<Self> {
        let mut r = Reader::new(buf);
        if r.take(4)? != MAGIC {
            return Err(Error::Corrupt("magic"));
        }
        let mut a = Archive::new();
        for _ in 0..r.u64()? {
            a.blobs.push(Blob::read(&mut r)?.into_owned());
        }
        for _ in 0..r.u64()? {
            let nl = r.u32()? as usize;
            let name =
                String::from_utf8(r.take(nl)?.to_vec()).map_err(|_| Error::Corrupt("name"))?;
            let mut refs = Vec::new();
            for _ in 0..r.u64()? {
                let i = r.u64()? as usize;
                if i >= a.blobs.len() {
                    return Err(Error::Corrupt("blob ref"));
                }
                refs.push(i);
            }
            a.files.push((name, refs));
        }
        a.original = a
            .files
            .iter()
            .map(|(_, refs)| refs.iter().map(|&i| a.blobs[i].raw_len).sum::<u64>())
            .sum();
        Ok(a)
    }
}
