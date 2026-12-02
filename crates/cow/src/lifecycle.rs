//! Extract / repack / release lifecycle of stored files inside a working directory.
//!
//! `extract` restores a stored file into a directory and records it in `.cow-extract.json`;
//! `repack` stores any edits back (unchanged files cost one hash and write nothing);
//! `release` deletes extracted files that are safely represented in the store.

use crate::blob::{decode_blob, Blob, Reader};
use crate::error::{Error, Result};
use crate::store::{blob_name, hex, sync_dir, tmp_path, write_atomic, Store};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::os::unix::fs::FileExt;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

/// Name of the record file kept in an extraction directory.
pub const RECORD_NAME: &str = ".cow-extract.json";

const RECORD_FORMAT: u64 = 1;
const HASH_CHUNK: usize = 64 << 20;
const DEFAULT_BUDGET: u64 = 4 << 30;

/// Options for [`Store::extract`].
#[derive(Debug, Clone)]
pub struct ExtractOpts {
    /// Upper bound on raw segment bytes decoded concurrently (a single larger segment is
    /// still decoded whole).
    pub memory_budget_bytes: u64,
    /// Ask the kernel to drop the extracted file's pages from the page cache once the file is
    /// durable, so a freshly extracted file does not stay resident.
    pub drop_cache: bool,
    /// Tree extraction skips every file or symlink whose path ends with one of these suffixes
    /// (and files reachable only through skipped symlinks); the extracted tree is then partial.
    /// Empty suffixes are ignored. Single-file extraction ignores this field.
    pub exclude_suffixes: Vec<String>,
}

impl Default for ExtractOpts {
    fn default() -> Self {
        ExtractOpts {
            memory_budget_bytes: DEFAULT_BUDGET,
            drop_cache: true,
            exclude_suffixes: Vec::new(),
        }
    }
}

/// Result of a successful extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReceipt {
    pub name: String,
    pub path: PathBuf,
    pub len: u64,
    pub blake3: String,
}

/// Relation of an extracted file to the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// Identical to the stored file as extracted.
    Clean,
    /// Differs from the stored file and has not been repacked.
    Modified,
    /// Edited and stored back; the store now holds its current bytes.
    Repacked,
}

impl FileState {
    fn as_str(self) -> &'static str {
        match self {
            FileState::Clean => "clean",
            FileState::Modified => "modified",
            FileState::Repacked => "repacked",
        }
    }
    fn parse(s: &str) -> Result<Self> {
        match s {
            "clean" => Ok(FileState::Clean),
            "modified" => Ok(FileState::Modified),
            "repacked" => Ok(FileState::Repacked),
            _ => Err(Error::Corrupt("extract record state")),
        }
    }
}

/// Per-file outcome of [`Store::repack`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepackFile {
    pub name: String,
    /// True when the file differed from the store and was ingested.
    pub changed: bool,
    /// Blob bytes newly written for this file.
    pub added: u64,
}

/// Outcome of [`Store::repack`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RepackReport {
    pub files: Vec<RepackFile>,
    pub bytes_added: u64,
}

struct Entry {
    name: String,
    file: String,
    len: u64,
    blake3: String,
    mtime_ns: u64,
    size: u64,
    state: FileState,
}

impl Entry {
    fn to_json(&self) -> Value {
        json!({"name": self.name, "file": self.file, "len": self.len, "blake3": self.blake3,
               "mtime_ns": self.mtime_ns, "size": self.size, "state": self.state.as_str()})
    }

    fn from_json(v: &Value) -> Result<Entry> {
        let s = |k: &str| {
            v[k].as_str()
                .map(str::to_string)
                .ok_or(Error::Corrupt("extract record"))
        };
        let n = |k: &str| v[k].as_u64().ok_or(Error::Corrupt("extract record"));
        Ok(Entry {
            name: s("name")?,
            file: s("file")?,
            len: n("len")?,
            blake3: s("blake3")?,
            mtime_ns: n("mtime_ns")?,
            size: n("size")?,
            state: FileState::parse(&s("state")?)?,
        })
    }
}

fn load_record(dir: &Path) -> Result<Vec<Entry>> {
    let bytes = match fs::read(dir.join(RECORD_NAME)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt("extract record"))?;
    if v["format"].as_u64() != Some(RECORD_FORMAT) {
        return Err(Error::Corrupt("extract record format"));
    }
    v["files"]
        .as_array()
        .ok_or(Error::Corrupt("extract record"))?
        .iter()
        .map(Entry::from_json)
        .collect()
}

fn save_record(dir: &Path, entries: &[Entry]) -> Result<()> {
    let v = json!({"format": RECORD_FORMAT, "files": entries.iter().map(Entry::to_json).collect::<Vec<_>>()});
    write_atomic(&dir.join(RECORD_NAME), v.to_string().as_bytes())
}

/// File size and modification time in nanoseconds since the Unix epoch.
fn stat(path: &Path) -> Result<(u64, u64)> {
    let m = fs::metadata(path)?;
    let ns = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as u64);
    Ok((m.len(), ns))
}

/// Blake3 and length of the file at `path`, read in bounded chunks and hashed in parallel.
fn hash_file(path: &Path) -> Result<(String, u64)> {
    let mut f = fs::File::open(path)?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; HASH_CHUNK];
    let mut total = 0u64;
    loop {
        let mut filled = 0;
        while filled < buf.len() {
            let n = f.read(&mut buf[filled..])?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        h.update_rayon(&buf[..filled]);
        total += filled as u64;
        if filled < buf.len() {
            break;
        }
    }
    Ok((hex(&h.finalize()), total))
}

/// Blake3 of the first `len` bytes of `f`, read in [`HASH_CHUNK`]-byte pieces into one reused
/// buffer and hashed in parallel.
fn file_hash(f: &fs::File, len: u64) -> Result<String> {
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; HASH_CHUNK.min(len as usize)];
    let mut at = 0u64;
    while at < len {
        let n = buf.len().min((len - at) as usize);
        f.read_exact_at(&mut buf[..n], at)?;
        h.update_rayon(&buf[..n]);
        at += n as u64;
    }
    Ok(hex(&h.finalize()))
}

/// The final path component of a stored name, which must be a usable file name.
fn file_component(name: &str) -> Result<&str> {
    let last = name.rsplit('/').next().unwrap_or("");
    if last.is_empty() || last == "." || last == ".." || last == RECORD_NAME {
        return Err(Error::Invalid("stored name has no usable file name"));
    }
    Ok(last)
}

pub(crate) struct Seg {
    pub(crate) hash: String,
    pub(crate) dtype: Option<String>,
    pub(crate) len: u64,
    pub(crate) offset: u64,
}

pub(crate) fn manifest_segments(m: &Value) -> Result<(Vec<Seg>, u64)> {
    let mut out = Vec::new();
    let mut off = 0u64;
    for s in m["segments"].as_array().ok_or(Error::Corrupt("segments"))? {
        let len = s["len"].as_u64().ok_or(Error::Corrupt("segment length"))?;
        out.push(Seg {
            hash: s["hash"]
                .as_str()
                .ok_or(Error::Corrupt("hash"))?
                .to_string(),
            dtype: s["dtype"].as_str().map(str::to_string),
            len,
            offset: off,
        });
        off = off
            .checked_add(len)
            .ok_or(Error::Corrupt("segment length"))?;
    }
    if m["len"].as_u64() != Some(off) {
        return Err(Error::Corrupt("segment lengths differ from file length"));
    }
    Ok((out, off))
}

/// Advises the kernel that the cached pages of `file` are no longer needed. Dirty pages are
/// not dropped, so the file should be synced first. A refusal by the kernel is ignored.
pub(crate) fn drop_page_cache(file: &fs::File) {
    // SAFETY: `posix_fadvise` only takes a descriptor that stays open for the call (borrowed
    // from `file`) and plain integers; it touches no memory of this process.
    let _ = unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
}

/// Counting gate over raw bytes held by in-flight segments. A segment larger than the whole
/// budget is admitted alone.
pub(crate) struct Budget {
    cap: u64,
    state: Mutex<BudgetState>,
    cv: Condvar,
}

struct BudgetState {
    used: u64,
    stopped: bool,
}

impl Budget {
    pub(crate) fn new(cap: u64) -> Self {
        Budget {
            cap,
            state: Mutex::new(BudgetState {
                used: 0,
                stopped: false,
            }),
            cv: Condvar::new(),
        }
    }

    /// Blocks until `n` bytes fit in the budget and reserves them; returns false, reserving
    /// nothing, once the gate has been stopped.
    pub(crate) fn acquire(&self, n: u64) -> bool {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if g.stopped {
                return false;
            }
            if g.used == 0 || g.used.saturating_add(n) <= self.cap {
                g.used += n;
                return true;
            }
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub(crate) fn release(&self, n: u64) {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.used -= n;
        self.cv.notify_all();
    }

    /// Wakes every waiter and makes all later acquisitions fail.
    pub(crate) fn stop(&self) {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.stopped = true;
        self.cv.notify_all();
    }
}

impl Store {
    /// Decodes one segment, checks it against its manifest hash and writes it at its offset of
    /// `f`; the decoded bytes are dropped before returning.
    fn extract_segment(&self, s: &Seg, f: &fs::File) -> Result<()> {
        let raw = self.verified_segment(s, false)?;
        f.write_all_at(&raw, s.offset)?;
        Ok(())
    }

    /// Decodes one segment and checks its length and blake3 against the manifest. With
    /// `drop_cache` the blob's pages are evicted from the page cache after it is read.
    pub(crate) fn verified_segment(&self, s: &Seg, drop_cache: bool) -> Result<Vec<u8>> {
        let raw = self.decode_segment(s, drop_cache)?;
        let mut h = blake3::Hasher::new();
        h.update_rayon(&raw);
        if hex(&h.finalize()) != s.hash {
            return Err(Error::Corrupt("segment hash"));
        }
        Ok(raw)
    }

    fn decode_segment(&self, s: &Seg, drop_cache: bool) -> Result<Vec<u8>> {
        let mut f = fs::File::open(self.blobs_dir().join(blob_name(&s.hash, &s.dtype)))
            .map_err(|_| Error::Corrupt("missing blob"))?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)
            .map_err(|_| Error::Corrupt("missing blob"))?;
        if drop_cache {
            drop_page_cache(&f);
        }
        let raw = decode_blob(&Blob::read(&mut Reader::new(&bytes))?)?;
        if raw.len() as u64 != s.len {
            return Err(Error::Corrupt("segment length"));
        }
        Ok(raw)
    }

    /// Restores `name` into `dest_dir` under its last name component and records it in the
    /// directory's extract record as clean. Segments are decoded concurrently and written at
    /// their offsets of a pre-sized temporary file; each segment's bytes are checked against its
    /// manifest hash and dropped as soon as they are written. The raw bytes in flight at once
    /// stay within `opts.memory_budget_bytes` (a single larger segment is admitted alone).
    /// The finished file is then read back in bounded chunks and its whole-file blake3 checked
    /// against the manifest before it is fsynced, optionally evicted from the page cache
    /// (`opts.drop_cache`) and renamed into place. On any failure no final file is created or
    /// replaced.
    ///
    /// The budget gate blocks, so it is taken only by plain threads that are not rayon workers:
    /// a blocked rayon worker could not run the inner parallel plane decodes of the segment
    /// that holds the budget, and a worker waiting inside a join could steal a gated task and
    /// deadlock on the budget its own frame holds.
    pub fn extract(
        &self,
        name: &str,
        dest_dir: &Path,
        opts: ExtractOpts,
    ) -> Result<ExtractReceipt> {
        let file = file_component(name)?;
        let m = self.manifest(name)?;
        let want = m["blake3"]
            .as_str()
            .ok_or(Error::Corrupt("blake3"))?
            .to_string();
        let (segs, total) = manifest_segments(&m)?;
        fs::create_dir_all(dest_dir)?;
        let final_path = dest_dir.join(file);
        let tmp = tmp_path(&final_path);
        let budget = Budget::new(opts.memory_budget_bytes.max(1));
        let run = || -> Result<()> {
            let f = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            f.set_len(total)?;
            let next = AtomicUsize::new(0);
            let failure: Mutex<Option<Error>> = Mutex::new(None);
            let workers = rayon::current_num_threads().min(segs.len()).max(1);
            std::thread::scope(|sc| {
                for _ in 0..workers {
                    sc.spawn(|| loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(s) = segs.get(i) else { break };
                        if !budget.acquire(s.len) {
                            break;
                        }
                        let r = self.extract_segment(s, &f);
                        budget.release(s.len);
                        if let Err(e) = r {
                            failure
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .get_or_insert(e);
                            budget.stop();
                            break;
                        }
                    });
                }
            });
            if let Some(e) = failure.into_inner().unwrap_or_else(|p| p.into_inner()) {
                return Err(e);
            }
            if file_hash(&f, total)? != want {
                return Err(Error::Corrupt("restored bytes differ from ingested file"));
            }
            f.sync_all()?;
            if opts.drop_cache {
                drop_page_cache(&f);
            }
            drop(f);
            fs::rename(&tmp, &final_path)?;
            sync_dir(dest_dir)
        };
        if let Err(e) = run() {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        let (size, mtime_ns) = stat(&final_path)?;
        let mut entries = load_record(dest_dir)?;
        entries.retain(|e| e.name != name && e.file != file);
        entries.push(Entry {
            name: name.to_string(),
            file: file.to_string(),
            len: total,
            blake3: want.clone(),
            mtime_ns,
            size,
            state: FileState::Clean,
        });
        save_record(dest_dir, &entries)?;
        Ok(ExtractReceipt {
            name: name.to_string(),
            path: final_path,
            len: total,
            blake3: want,
        })
    }

    /// Stores back every file recorded in `dest_dir`. A file whose bytes hash to the stored
    /// whole-file hash writes nothing; any other file is ingested, reusing unchanged segments, and
    /// recorded as repacked.
    pub fn repack(&self, dest_dir: &Path) -> Result<RepackReport> {
        let mut entries = load_record(dest_dir)?;
        let mut report = RepackReport::default();
        for e in &mut entries {
            let path = dest_dir.join(&e.file);
            let stored = self.manifest(&e.name)?["blake3"]
                .as_str()
                .ok_or(Error::Corrupt("blake3"))?
                .to_string();
            let (h, _) = hash_file(&path)?;
            let (changed, added) = if h == stored {
                if e.state != FileState::Clean {
                    e.state = FileState::Clean;
                }
                (false, 0)
            } else {
                let r = self.ingest(&e.name, &path)?;
                e.state = FileState::Repacked;
                (true, r.added)
            };
            let m = self.manifest(&e.name)?;
            e.blake3 = m["blake3"]
                .as_str()
                .ok_or(Error::Corrupt("blake3"))?
                .to_string();
            e.len = m["len"].as_u64().ok_or(Error::Corrupt("len"))?;
            let (size, mtime_ns) = stat(&path)?;
            e.size = size;
            e.mtime_ns = mtime_ns;
            report.bytes_added += added;
            report.files.push(RepackFile {
                name: e.name.clone(),
                changed,
                added,
            });
        }
        save_record(dest_dir, &entries)?;
        Ok(report)
    }

    /// Current state of every file recorded in `dest_dir`, by hashing each present file against
    /// the store; a clean file whose bytes differ is recorded as modified.
    pub fn extract_status(&self, dest_dir: &Path) -> Result<Vec<(String, FileState)>> {
        let mut entries = load_record(dest_dir)?;
        let mut out = Vec::new();
        for e in &mut entries {
            let path = dest_dir.join(&e.file);
            let stored = self.manifest(&e.name)?["blake3"]
                .as_str()
                .ok_or(Error::Corrupt("blake3"))?
                .to_string();
            let same = hash_file(&path)?.0 == stored;
            e.state = match (same, e.state) {
                (true, FileState::Repacked) => FileState::Repacked,
                (true, _) => FileState::Clean,
                (false, _) => FileState::Modified,
            };
            out.push((e.name.clone(), e.state));
        }
        save_record(dest_dir, &entries)?;
        Ok(out)
    }

    /// Deletes the extracted files recorded in `dest_dir` once each is byte-identical to its
    /// stored file and that stored file verifies. Nothing is removed unless every file passes;
    /// removal moves the files into a trash directory and then deletes it. Files absent from the
    /// record are untouched.
    pub fn release(&self, dest_dir: &Path) -> Result<()> {
        let entries = load_record(dest_dir)?;
        let mut present = Vec::new();
        for e in &entries {
            let path = dest_dir.join(&e.file);
            if !path.exists() {
                continue;
            }
            let stored = self.manifest(&e.name)?["blake3"]
                .as_str()
                .ok_or(Error::Corrupt("blake3"))?
                .to_string();
            let same = hash_file(&path)?.0 == stored;
            if !same {
                return Err(Error::Refused(format!(
                    "{} has changes that are not stored; repack it first",
                    e.file
                )));
            }
            if self.verify(&e.name).is_err() {
                return Err(Error::Refused(format!(
                    "{} cannot be verified in the store",
                    e.file
                )));
            }
            present.push(path);
        }
        let trash = tmp_path(&dest_dir.join(".cow-trash"));
        fs::create_dir(&trash)?;
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        for p in &present {
            let to = trash.join(p.file_name().unwrap_or_default());
            if let Err(e) = fs::rename(p, &to) {
                for (from, back) in moved.iter().rev() {
                    let _ = fs::rename(back, from);
                }
                let _ = fs::remove_dir(&trash);
                return Err(e.into());
            }
            moved.push((p.clone(), to));
        }
        fs::remove_dir_all(&trash)?;
        match fs::remove_file(dest_dir.join(RECORD_NAME)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        sync_dir(dest_dir)
    }
}
