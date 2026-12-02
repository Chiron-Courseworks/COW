//! Disk-backed content-addressed store that lives beside the files it compresses.
//!
//! Layout under the store root: `blobs/<hash>-<dtype>` holds one coded segment and
//! `manifests/<hash of name>.json` lists a file's segments in order. Ingest only reads the
//! source file; it never modifies or removes it.

use crate::blob::{decode_blob, encode_blob_with_shape, stored_layout, Blob, Reader};
use crate::error::{Error, Result};
use crate::safetensors;
use rayon::prelude::*;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Manifest format version written by this crate.
pub(crate) const MANIFEST_FORMAT: u64 = 2;

/// Suffix of in-flight temporary files; they are never counted or read.
const TMP_SUFFIX: &str = ".tmp";

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Raw bytes encoded per parallel batch while ingesting.
const BATCH_BYTES: usize = 2 << 30;

/// Default largest raw size of one stored segment; larger tensors are split into chunks.
pub const CHUNK_BYTES: usize = 16 << 20;

/// Raw bytes decoded per parallel group while streaming a stored file.
const STREAM_BYTES: u64 = 1 << 30;

/// Options for [`Store::ingest_with`].
#[derive(Debug, Clone, Copy)]
pub struct IngestOpts {
    /// Largest raw size of one stored segment; a larger tensor is split into consecutive
    /// chunks aligned to whole rows (or elements when no row length is known).
    pub chunk_bytes: usize,
}

impl Default for IngestOpts {
    fn default() -> Self {
        IngestOpts {
            chunk_bytes: CHUNK_BYTES,
        }
    }
}

/// Outcome of ingesting one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IngestReport {
    /// Size of the source file.
    pub original: u64,
    /// Bytes newly written to the store for this file.
    pub added: u64,
}

/// Totals over everything in the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreStats {
    pub files: u64,
    /// Sum of the sizes of all stored files before compression.
    pub original: u64,
    /// Bytes occupied by blob files.
    pub stored: u64,
}

/// A COW store rooted at a directory.
pub struct Store {
    root: PathBuf,
}

pub(crate) fn hex(h: &blake3::Hash) -> String {
    h.to_hex().to_string()
}

pub(crate) fn blob_name(hash: &str, dtype: &Option<String>) -> String {
    let tag: String = dtype
        .as_deref()
        .unwrap_or("raw")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{hash}-{tag}")
}

/// A temporary sibling path of `path` unique to this process, call and instant.
pub(crate) fn tmp_path(path: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(
        ".{name}.{}.{n}.{nanos}{TMP_SUFFIX}",
        std::process::id()
    ))
}

/// Flushes the directory entry changes of `dir` to disk.
pub(crate) fn sync_dir(dir: &Path) -> Result<()> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

/// Creates `path` with `fill` writing its contents: the data is written to a unique
/// temporary file, fsynced, renamed into place, and the parent directory is fsynced.
/// On any failure the temporary file is removed and `path` is left untouched.
fn publish(path: &Path, fill: impl FnOnce(&mut fs::File) -> Result<()>) -> Result<()> {
    let tmp = tmp_path(path);
    let run = || -> Result<()> {
        let mut f = fs::File::create(&tmp)?;
        fill(&mut f)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_dir(path.parent().unwrap_or(Path::new("")))
    };
    let r = run();
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    publish(path, |f| Ok(f.write_all(bytes)?))
}

fn is_tmp(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().ends_with(TMP_SUFFIX))
}

/// Hash of a manifest's canonical body: its JSON without the `manifest_blake3` field.
pub(crate) fn body_hash(v: &Value) -> String {
    let mut body = v.clone();
    if let Some(o) = body.as_object_mut() {
        o.remove("manifest_blake3");
    }
    hex(&blake3::hash(body.to_string().as_bytes()))
}

/// Parses manifest bytes, verifying the format version and, for format 2, the body hash.
pub(crate) fn parse_manifest(bytes: &[u8]) -> Result<Value> {
    let v: Value = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt("manifest"))?;
    match v.get("format").map(Value::as_u64) {
        None => Ok(v),
        Some(Some(MANIFEST_FORMAT))
            if v["manifest_blake3"].as_str() == Some(body_hash(&v).as_str()) =>
        {
            Ok(v)
        }
        Some(Some(MANIFEST_FORMAT)) => Err(Error::Corrupt("manifest checksum")),
        Some(_) => Err(Error::Corrupt("manifest format")),
    }
}

impl Store {
    /// Opens the store at `root`, creating its directories if needed.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(root.join("blobs"))?;
        fs::create_dir_all(root.join("manifests"))?;
        Ok(Store { root })
    }

    /// Directory holding the coded blobs.
    pub(crate) fn blobs_dir(&self) -> PathBuf {
        self.root.join("blobs")
    }

    pub(crate) fn manifest_path(&self, name: &str) -> PathBuf {
        self.root
            .join("manifests")
            .join(format!("{}.json", hex(&blake3::hash(name.as_bytes()))))
    }

    pub(crate) fn manifest(&self, name: &str) -> Result<Value> {
        let p = self.manifest_path(name);
        let bytes = fs::read(&p).map_err(|_| Error::NotFound(name.to_string()))?;
        parse_manifest(&bytes)
    }

    /// True when the blob file at `p` exists, is a well-formed blob of `len` raw bytes and has
    /// exactly the size its plane table implies.
    pub(crate) fn blob_present(p: &Path, len: u64) -> bool {
        let Ok(mut f) = fs::File::open(p) else {
            return false;
        };
        let Ok(size) = f.metadata().map(|m| m.len()) else {
            return false;
        };
        matches!(stored_layout(&mut f), Ok((raw, total)) if raw == len && total == size)
    }

    /// Stores the file at `path` under `name`, writing only segments not already present.
    pub fn ingest(&self, name: &str, path: &Path) -> Result<IngestReport> {
        self.ingest_with(name, path, IngestOpts::default())
    }

    /// Like [`Store::ingest`], splitting tensors larger than `opts.chunk_bytes` into chunks.
    pub fn ingest_with(&self, name: &str, path: &Path, opts: IngestOpts) -> Result<IngestReport> {
        let f = fs::File::open(path)?;
        let map = unsafe { memmap2::Mmap::map(&f)? };
        let data: &[u8] = &map;
        let segs = safetensors::chunked(safetensors::segments(data), opts.chunk_bytes);
        let hashed: Vec<(String, &safetensors::Segment)> = segs
            .par_iter()
            .map(|s| (hex(&blake3::hash(&data[s.start..s.end])), s))
            .collect();
        let mut whole = blake3::Hasher::new();
        whole.update_rayon(data);
        let mut added = 0u64;
        let mut pending: Vec<(&str, &safetensors::Segment)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (h, s) in &hashed {
            let p = self.root.join("blobs").join(blob_name(h, &s.dtype));
            if !Self::blob_present(&p, (s.end - s.start) as u64)
                && seen.insert(blob_name(h, &s.dtype))
            {
                pending.push((h, s));
            }
        }
        let mut i = 0;
        while i < pending.len() {
            let mut j = i;
            let mut bytes = 0;
            while j < pending.len()
                && (j == i || bytes + (pending[j].1.end - pending[j].1.start) <= BATCH_BYTES)
            {
                bytes += pending[j].1.end - pending[j].1.start;
                j += 1;
            }
            let blobs: Vec<Vec<u8>> = pending[i..j]
                .par_iter()
                .map(|(_, s)| {
                    encode_blob_with_shape(&s.dtype, &data[s.start..s.end], s.cols()).serialize()
                })
                .collect::<Result<_>>()?;
            for ((h, s), b) in pending[i..j].iter().zip(blobs) {
                write_atomic(&self.root.join("blobs").join(blob_name(h, &s.dtype)), &b)?;
                added += b.len() as u64;
            }
            i = j;
        }
        let segments: Vec<Value> = hashed
            .iter()
            .map(|(h, s)| json!({"hash": h, "dtype": s.dtype, "len": s.end - s.start}))
            .collect();
        let mut manifest = json!({"format": MANIFEST_FORMAT, "name": name, "len": data.len(), "blake3": hex(&whole.finalize()), "segments": segments});
        manifest["manifest_blake3"] = Value::String(body_hash(&manifest));
        write_atomic(&self.manifest_path(name), manifest.to_string().as_bytes())?;
        Ok(IngestReport {
            original: data.len() as u64,
            added,
        })
    }

    /// Streams the stored file `name` to `sink`, returning the blake3 of the bytes written.
    /// Segments are decoded in parallel in groups and written in manifest order.
    fn stream(&self, name: &str, sink: &mut dyn Write) -> Result<(blake3::Hash, u64)> {
        let m = self.manifest(name)?;
        let mut h = blake3::Hasher::new();
        let mut n = 0u64;
        let segs = m["segments"].as_array().ok_or(Error::Corrupt("segments"))?;
        let mut i = 0;
        while i < segs.len() {
            let mut j = i;
            let mut bytes = 0u64;
            while j < segs.len()
                && (j == i
                    || (j - i < 256
                        && bytes + segs[j]["len"].as_u64().unwrap_or(STREAM_BYTES) <= STREAM_BYTES))
            {
                bytes += segs[j]["len"].as_u64().unwrap_or(STREAM_BYTES);
                j += 1;
            }
            let raws: Vec<Vec<u8>> = segs[i..j]
                .par_iter()
                .map(|seg| -> Result<Vec<u8>> {
                    let hash = seg["hash"].as_str().ok_or(Error::Corrupt("hash"))?;
                    let dtype = seg["dtype"].as_str().map(str::to_string);
                    let bytes = fs::read(self.root.join("blobs").join(blob_name(hash, &dtype)))
                        .map_err(|_| Error::Corrupt("missing blob"))?;
                    let blob = Blob::read(&mut Reader::new(&bytes))?;
                    decode_blob(&blob)
                })
                .collect::<Result<_>>()?;
            for raw in &raws {
                h.update_rayon(raw);
                sink.write_all(raw)?;
                n += raw.len() as u64;
            }
            i = j;
        }
        Ok((h.finalize(), n))
    }

    /// Reconstructs `name` at `out` through a temporary file in the destination directory, which
    /// is fsynced and renamed into place only after the bytes match those ingested; on any
    /// failure nothing is left at `out` or beside it.
    pub fn restore_to(&self, name: &str, out: &Path) -> Result<()> {
        let m = self.manifest(name)?;
        publish(out, |f| {
            let (h, n) = self.stream(name, f)?;
            if hex(&h) != m["blake3"].as_str().unwrap_or("")
                || n != m["len"].as_u64().unwrap_or(u64::MAX)
            {
                return Err(Error::Corrupt("restored bytes differ from ingested file"));
            }
            Ok(())
        })
    }

    /// Decodes `name` without writing it and checks it against the hash recorded at ingest.
    pub fn verify(&self, name: &str) -> Result<()> {
        let m = self.manifest(name)?;
        let (h, n) = self.stream(name, &mut std::io::sink())?;
        if hex(&h) != m["blake3"].as_str().unwrap_or("")
            || n != m["len"].as_u64().unwrap_or(u64::MAX)
        {
            return Err(Error::Corrupt("decoded bytes differ from ingested file"));
        }
        Ok(())
    }

    /// Totals over every manifest and blob in the store.
    pub fn stats(&self) -> Result<StoreStats> {
        let mut s = StoreStats::default();
        for e in fs::read_dir(self.root.join("manifests"))? {
            let path = e?.path();
            if is_tmp(&path) {
                continue;
            }
            let v = parse_manifest(&fs::read(path)?)?;
            s.files += 1;
            s.original += v["len"].as_u64().unwrap_or(0);
        }
        for e in fs::read_dir(self.root.join("blobs"))? {
            let e = e?;
            if !is_tmp(&e.path()) {
                s.stored += e.metadata()?.len();
            }
        }
        Ok(s)
    }
}
