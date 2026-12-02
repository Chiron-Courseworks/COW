//! Whole directory trees in the store.
//!
//! `ingest_tree` stores every regular file of a directory through the file pipeline under the
//! name `<tree>/<relative path>` and writes a tree manifest listing files, symlinks and
//! directories. `extract_tree` rebuilds the tree in a temporary sibling directory and renames it
//! into place after every file verifies; it leaves a `.cow-tree.json` record of what it wrote.
//! `repack_tree` stores edits back, `release_tree` deletes exactly the recorded paths.

use crate::blob::{decode_blob, Blob, Reader};
use crate::error::{Error, Result};
use crate::lifecycle::{manifest_segments, Budget, ExtractOpts, FileState};
use crate::store::{
    blob_name, body_hash, hex, sync_dir, write_atomic, Store, CHUNK_BYTES, MANIFEST_FORMAT,
};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};

/// Name of the record kept at the top of an extracted tree.
pub const TREE_RECORD_NAME: &str = ".cow-tree.json";

const RECORD_FORMAT: u64 = 1;

/// A file whose modification time is within this many nanoseconds of the record time is hashed
/// even when its size and time match the record.
const RACY_NS: u64 = 2_000_000_000;

const HASH_BUF: usize = 8 << 20;

static TREE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Outcome of [`Store::ingest_tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeIngestReport {
    pub files: u64,
    pub symlinks: u64,
    pub dirs: u64,
    /// Total size of the regular files.
    pub original: u64,
    /// Blob bytes newly written.
    pub added: u64,
}

/// Result of a successful [`Store::extract_tree`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeExtractReceipt {
    pub name: String,
    pub path: PathBuf,
    pub files: u64,
    pub symlinks: u64,
    pub dirs: u64,
    /// Total size of the extracted regular files.
    pub bytes: u64,
}

/// Outcome of [`Store::repack_tree`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeRepackReport {
    /// Recorded files whose content changed and were stored again.
    pub changed: Vec<String>,
    /// Files not in the record that were stored.
    pub added: Vec<String>,
    /// Recorded files that no longer exist.
    pub deleted: Vec<String>,
    /// Files whose bytes were read to decide whether they changed.
    pub hashed: u64,
    /// Blob bytes newly written.
    pub bytes_added: u64,
    /// True when a new tree manifest was written.
    pub committed: bool,
}

/// Outcome of [`Store::release_tree_report`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeReleaseReport {
    /// True when a record existed and its paths were removed.
    pub released: bool,
    /// Paths left in place because the record does not list them.
    pub unrecorded: Vec<String>,
}

/// One file or symlink of a stored tree, as listed by [`Store::tree_file_list`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFileInfo {
    /// Path relative to the tree root.
    pub path: String,
    /// Size in bytes of the file; for a symlink, the size of the file it resolves to (0 when it
    /// does not resolve to a regular file).
    pub len: u64,
    pub is_symlink: bool,
    /// The verbatim link target of a symlink.
    pub link_target: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Symlink,
    Dir,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Symlink => "symlink",
            Kind::Dir => "dir",
        }
    }
    fn parse(s: &str) -> Result<Kind> {
        match s {
            "file" => Ok(Kind::File),
            "symlink" => Ok(Kind::Symlink),
            "dir" => Ok(Kind::Dir),
            _ => Err(Error::Corrupt("tree entry kind")),
        }
    }
}

/// One entry of a stored tree.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Node {
    path: String,
    kind: Kind,
    mode: u32,
    target: Option<String>,
    len: u64,
    blake3: String,
}

impl Node {
    fn to_json(&self) -> Value {
        let mut v = json!({"path": self.path, "kind": self.kind.as_str(), "mode": self.mode,
                           "len": self.len, "blake3": self.blake3});
        if let Some(t) = &self.target {
            v["target"] = Value::String(t.clone());
        }
        v
    }

    fn from_json(v: &Value) -> Result<Node> {
        let bad = Error::Corrupt("tree entry");
        let kind = Kind::parse(v["kind"].as_str().ok_or(Error::Corrupt("tree entry"))?)?;
        let mode = v["mode"].as_u64().ok_or(Error::Corrupt("tree entry"))?;
        if mode > 0o7777 {
            return Err(bad);
        }
        let target = match (kind, v["target"].as_str()) {
            (Kind::Symlink, Some(t)) => Some(t.to_string()),
            (Kind::Symlink, None) => return Err(Error::Corrupt("tree entry")),
            _ => None,
        };
        Ok(Node {
            path: v["path"]
                .as_str()
                .ok_or(Error::Corrupt("tree entry"))?
                .to_string(),
            kind,
            mode: mode as u32,
            target,
            len: v["len"].as_u64().ok_or(Error::Corrupt("tree entry"))?,
            blake3: v["blake3"]
                .as_str()
                .ok_or(Error::Corrupt("tree entry"))?
                .to_string(),
        })
    }
}

/// A recorded entry of an extracted tree.
#[derive(Debug, Clone)]
struct RecNode {
    node: Node,
    mtime_ns: u64,
    size: u64,
    state: FileState,
}

struct Record {
    name: String,
    recorded_ns: u64,
    nodes: Vec<RecNode>,
    /// True when the extraction skipped part of the stored tree.
    partial: bool,
}

fn state_str(s: FileState) -> &'static str {
    match s {
        FileState::Clean => "clean",
        FileState::Modified => "modified",
        FileState::Repacked => "repacked",
    }
}

fn parse_state(s: &str) -> Result<FileState> {
    match s {
        "clean" => Ok(FileState::Clean),
        "modified" => Ok(FileState::Modified),
        "repacked" => Ok(FileState::Repacked),
        _ => Err(Error::Corrupt("tree record state")),
    }
}

fn tree_key(name: &str) -> String {
    format!("tree:{name}")
}

fn file_key(name: &str, rel: &str) -> String {
    format!("{name}/{rel}")
}

fn now_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

fn mtime_ns(m: &fs::Metadata) -> u64 {
    if m.mtime() < 0 {
        0
    } else {
        m.mtime() as u64 * 1_000_000_000 + m.mtime_nsec() as u64
    }
}

fn empty_hash() -> String {
    hex(&blake3::hash(b""))
}

/// Checks a tree-relative path: non-empty, relative, and made only of ordinary components.
fn safe_rel(path: &str) -> Result<()> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\0')
        || path
            .split('/')
            .any(|c| c.is_empty() || c == "." || c == "..")
    {
        return Err(Error::Corrupt("unsafe tree path"));
    }
    Ok(())
}

/// Checks that the symlink at `rel` with `target` is relative and, resolved lexically, stays
/// inside the tree.
fn check_link(rel: &str, target: &str) -> Result<()> {
    const BAD: Error = Error::Invalid("symlink target is absolute or escapes the tree");
    if target.is_empty() || target.contains('\0') {
        return Err(BAD);
    }
    let mut depth = rel.split('/').count() - 1;
    for c in Path::new(target).components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return Err(BAD);
                }
                depth -= 1;
            }
            _ => return Err(BAD),
        }
    }
    Ok(())
}

/// Validates a whole entry list: safe unique paths, parents that are listed directories,
/// confined symlink targets and well-formed hashes.
fn validate_nodes<'a>(nodes: impl Iterator<Item = &'a Node>) -> Result<()> {
    let mut dirs: HashSet<&str> = HashSet::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for n in nodes {
        safe_rel(&n.path)?;
        if n.path == TREE_RECORD_NAME {
            return Err(Error::Corrupt("unsafe tree path"));
        }
        if let Some(i) = n.path.rfind('/') {
            if !dirs.contains(&n.path[..i]) {
                return Err(Error::Corrupt("tree entry has no parent directory"));
            }
        }
        if !seen.insert(&n.path) {
            return Err(Error::Corrupt("duplicate tree entry"));
        }
        match n.kind {
            Kind::Dir => {
                dirs.insert(&n.path);
            }
            Kind::Symlink => check_link(&n.path, n.target.as_deref().unwrap_or(""))?,
            Kind::File => {
                if n.blake3.len() != 64 {
                    return Err(Error::Corrupt("tree entry hash"));
                }
            }
        }
    }
    Ok(())
}

/// Joins symlink `target` onto the directory of `from_rel` and normalizes the result lexically;
/// `None` when it is absolute, empty or climbs above the tree root.
fn lexical_join(from_rel: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from_rel.split('/').collect();
    parts.pop();
    for c in Path::new(target).components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str()?),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

const MAX_LINK_HOPS: usize = 40;

/// Looks up `rel` in `index`, following final-component symlinks lexically inside the tree.
/// Returns the entry the path ends at: a regular file or a directory.
fn find_node<'a>(index: &HashMap<&str, &'a Node>, rel: &str) -> Result<&'a Node> {
    let missing = || Error::NotFound(rel.to_string());
    let mut cur = lexical_join("_", rel).ok_or_else(missing)?;
    for _ in 0..MAX_LINK_HOPS {
        let n = *index.get(cur.as_str()).ok_or_else(missing)?;
        if n.kind != Kind::Symlink {
            return Ok(n);
        }
        cur = lexical_join(&n.path, n.target.as_deref().unwrap_or("")).ok_or_else(missing)?;
    }
    Err(Error::Invalid("symlink chain too long"))
}

fn node_index(nodes: &[Node]) -> HashMap<&str, &Node> {
    nodes.iter().map(|n| (n.path.as_str(), n)).collect()
}

/// Paths an extraction with `suffixes` skips: files and symlinks whose path ends with a
/// suffix, plus regular files that only skipped symlinks resolve to.
fn excluded_paths(nodes: &[Node], suffixes: &[String]) -> HashSet<String> {
    let suffixes: Vec<&str> = suffixes
        .iter()
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .collect();
    let mut skip: HashSet<String> = HashSet::new();
    if suffixes.is_empty() {
        return skip;
    }
    let by_suffix = |n: &Node| n.kind != Kind::Dir && suffixes.iter().any(|x| n.path.ends_with(x));
    skip.extend(
        nodes
            .iter()
            .filter(|n| by_suffix(n))
            .map(|n| n.path.clone()),
    );
    let index = node_index(nodes);
    let mut skipped_targets: HashSet<&str> = HashSet::new();
    let mut kept_targets: HashSet<&str> = HashSet::new();
    for n in nodes.iter().filter(|n| n.kind == Kind::Symlink) {
        let Ok(t) = find_node(&index, &n.path) else {
            continue;
        };
        if t.kind != Kind::File {
            continue;
        }
        if skip.contains(&n.path) {
            skipped_targets.insert(t.path.as_str());
        } else {
            kept_targets.insert(t.path.as_str());
        }
    }
    for t in skipped_targets.difference(&kept_targets) {
        skip.insert((*t).to_string());
    }
    skip
}

/// One tensor of a safetensors file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetensorsTensorMeta {
    pub name: String,
    /// The dtype name exactly as written in the header.
    pub dtype: String,
    pub shape: Vec<u64>,
    /// Absolute byte offset of the tensor's data within the file.
    pub offset_in_file: u64,
    /// Size of the tensor's data in bytes.
    pub len: u64,
}

/// Largest safetensors header accepted.
const MAX_ST_HEADER: u64 = 100 << 20;

/// Parses a safetensors JSON header whose data region starts at `data_start`. Tensors are
/// returned in offset order; they must tile the data region from offset 0 without gap or overlap.
fn parse_st_header(json: &[u8], data_start: u64) -> Result<Vec<SafetensorsTensorMeta>> {
    const BAD: Error = Error::Corrupt("safetensors header");
    let v: Value = serde_json::from_slice(json).map_err(|_| BAD)?;
    let obj = v.as_object().ok_or(BAD)?;
    let mut ts: Vec<(u64, u64, &str, &str, Vec<u64>)> = Vec::new();
    for (k, t) in obj {
        if k == "__metadata__" {
            continue;
        }
        let dtype = t.get("dtype").and_then(Value::as_str).ok_or(BAD)?;
        if dtype.is_empty()
            || dtype.len() > 24
            || !dtype
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(BAD);
        }
        let shape = t
            .get("shape")
            .and_then(Value::as_array)
            .ok_or(BAD)?
            .iter()
            .map(|d| d.as_u64().ok_or(BAD))
            .collect::<Result<Vec<u64>>>()?;
        let off = t.get("data_offsets").and_then(Value::as_array).ok_or(BAD)?;
        if off.len() != 2 {
            return Err(BAD);
        }
        let a = off[0].as_u64().ok_or(BAD)?;
        let b = off[1].as_u64().ok_or(BAD)?;
        if a > b {
            return Err(BAD);
        }
        ts.push((a, b, k.as_str(), dtype, shape));
    }
    ts.sort();
    let mut cur = 0u64;
    let mut out = Vec::with_capacity(ts.len());
    for (a, b, name, dtype, shape) in ts {
        if a != cur {
            return Err(Error::Corrupt("safetensors tensors overlap or leave a gap"));
        }
        out.push(SafetensorsTensorMeta {
            name: name.to_string(),
            dtype: dtype.to_string(),
            shape,
            offset_in_file: data_start.checked_add(a).ok_or(BAD)?,
            len: b - a,
        });
        cur = b;
    }
    Ok(out)
}

/// Per-tensor callback receiving a tensor's metadata and exact bytes.
type TensorSink<'a> = &'a mut dyn FnMut(&SafetensorsTensorMeta, &[u8]) -> Result<()>;

/// Incremental safetensors reader fed with consecutive blocks of a file.
struct StFeed<'a> {
    head: Vec<u8>,
    hlen: Option<usize>,
    parsed: bool,
    metas: Vec<SafetensorsTensorMeta>,
    idx: usize,
    tbuf: Vec<u8>,
    on_tensor: Option<TensorSink<'a>>,
}

impl<'a> StFeed<'a> {
    fn new(on_tensor: Option<TensorSink<'a>>) -> Self {
        StFeed {
            head: Vec::new(),
            hlen: None,
            parsed: false,
            metas: Vec::new(),
            idx: 0,
            tbuf: Vec::new(),
            on_tensor,
        }
    }

    /// Consumes `block`; returns false once nothing more is needed (header-only mode, after the
    /// header).
    fn feed(&mut self, mut block: &[u8]) -> Result<bool> {
        if !self.parsed {
            if self.hlen.is_none() {
                let take = (8 - self.head.len()).min(block.len());
                self.head.extend_from_slice(&block[..take]);
                block = &block[take..];
                if self.head.len() < 8 {
                    return Ok(true);
                }
                let mut le = [0u8; 8];
                le.copy_from_slice(&self.head);
                let hl = u64::from_le_bytes(le);
                if hl > MAX_ST_HEADER {
                    return Err(Error::Corrupt("safetensors header too large"));
                }
                self.hlen = Some(hl as usize);
                self.head.clear();
            }
            let hl = self.hlen.unwrap_or(0);
            let take = (hl - self.head.len()).min(block.len());
            self.head.extend_from_slice(&block[..take]);
            block = &block[take..];
            if self.head.len() < hl {
                return Ok(true);
            }
            self.metas = parse_st_header(&self.head, 8 + hl as u64)?;
            self.head = Vec::new();
            self.parsed = true;
            if self.on_tensor.is_none() {
                return Ok(false);
            }
        }
        let Some(cb) = self.on_tensor.as_mut() else {
            return Ok(false);
        };
        loop {
            while self.idx < self.metas.len() && self.metas[self.idx].len == 0 {
                cb(&self.metas[self.idx], &[])?;
                self.idx += 1;
            }
            if block.is_empty() {
                return Ok(true);
            }
            if self.idx == self.metas.len() {
                return Err(Error::Corrupt("safetensors trailing bytes"));
            }
            let meta = &self.metas[self.idx];
            let len = usize::try_from(meta.len).map_err(|_| Error::Corrupt("tensor size"))?;
            let need = len - self.tbuf.len();
            if self.tbuf.is_empty() && block.len() >= need {
                cb(meta, &block[..need])?;
                block = &block[need..];
                self.idx += 1;
                continue;
            }
            let take = need.min(block.len());
            self.tbuf.extend_from_slice(&block[..take]);
            block = &block[take..];
            if self.tbuf.len() == len {
                cb(meta, &self.tbuf)?;
                self.tbuf.clear();
                self.idx += 1;
            }
        }
    }

    /// Fails unless the header was read and, when tensors are delivered, all of them were.
    fn finish(&self) -> Result<()> {
        if !self.parsed || (self.on_tensor.is_some() && self.idx != self.metas.len()) {
            return Err(Error::Corrupt("safetensors file is truncated"));
        }
        Ok(())
    }
}

/// A rebuilt record entry, whether its file was hashed, and for a stored file whether it is new
/// and how many blob bytes it added.
type Rebuilt = (RecNode, bool, Option<(bool, u64)>);

/// A directory entry found by [`scan`].
struct Scan {
    rel: String,
    kind: Kind,
    mode: u32,
    target: Option<String>,
    size: u64,
    mtime_ns: u64,
}

/// Lists everything under `root` in sorted preorder without following symlinks. The record file
/// at the top is skipped when `skip_record` is set and an error otherwise; sockets, devices and
/// fifos are errors.
fn scan(root: &Path, skip_record: bool) -> Result<Vec<Scan>> {
    if !fs::symlink_metadata(root)?.is_dir() {
        return Err(Error::Invalid("tree root is not a directory"));
    }
    let mut out = Vec::new();
    walk(root, "", skip_record, &mut out)?;
    Ok(out)
}

fn walk(dir: &Path, rel: &str, skip_record: bool, out: &mut Vec<Scan>) -> Result<()> {
    let mut names = Vec::new();
    for e in fs::read_dir(dir)? {
        let name = e?
            .file_name()
            .into_string()
            .map_err(|_| Error::Invalid("file name is not UTF-8"))?;
        names.push(name);
    }
    names.sort();
    for name in names {
        if rel.is_empty() && name == TREE_RECORD_NAME {
            if skip_record {
                continue;
            }
            return Err(Error::Invalid("tree contains a cow record file"));
        }
        let path = dir.join(&name);
        let m = fs::symlink_metadata(&path)?;
        let r = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let ft = m.file_type();
        let mode = m.mode() & 0o7777;
        if ft.is_symlink() {
            let target = fs::read_link(&path)?
                .into_os_string()
                .into_string()
                .map_err(|_| Error::Invalid("symlink target is not UTF-8"))?;
            check_link(&r, &target)?;
            out.push(Scan {
                rel: r,
                kind: Kind::Symlink,
                mode,
                target: Some(target),
                size: 0,
                mtime_ns: 0,
            });
        } else if ft.is_dir() {
            out.push(Scan {
                rel: r.clone(),
                kind: Kind::Dir,
                mode,
                target: None,
                size: 0,
                mtime_ns: 0,
            });
            walk(&path, &r, skip_record, out)?;
        } else if ft.is_file() {
            out.push(Scan {
                rel: r,
                kind: Kind::File,
                mode,
                target: None,
                size: m.len(),
                mtime_ns: mtime_ns(&m),
            });
        } else {
            return Err(Error::Invalid("unsupported special file in tree"));
        }
    }
    Ok(())
}

/// Blake3 and length of the file at `path`, read in bounded chunks.
fn hash_path(path: &Path) -> Result<(String, u64)> {
    let mut f = fs::File::open(path)?;
    let size = f.metadata()?.len() as usize;
    let mut buf = vec![0u8; size.clamp(1, HASH_BUF)];
    let mut h = blake3::Hasher::new();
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

fn load_record(dest: &Path) -> Result<Option<Record>> {
    let bytes = match fs::read(dest.join(TREE_RECORD_NAME)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let bad = || Error::Corrupt("tree record");
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    if v["format"].as_u64() != Some(RECORD_FORMAT) {
        return Err(Error::Corrupt("tree record format"));
    }
    let mut nodes = Vec::new();
    for e in v["entries"].as_array().ok_or_else(bad)? {
        nodes.push(RecNode {
            node: Node::from_json(e)?,
            mtime_ns: e["mtime_ns"].as_u64().ok_or_else(bad)?,
            size: e["size"].as_u64().ok_or_else(bad)?,
            state: parse_state(e["state"].as_str().ok_or_else(bad)?)?,
        });
    }
    validate_nodes(nodes.iter().map(|r| &r.node))?;
    Ok(Some(Record {
        name: v["name"].as_str().ok_or_else(bad)?.to_string(),
        recorded_ns: v["recorded_ns"].as_u64().ok_or_else(bad)?,
        nodes,
        partial: v["partial"].as_bool().unwrap_or(false),
    }))
}

fn write_record(
    dir: &Path,
    name: &str,
    recorded_ns: u64,
    nodes: &[RecNode],
    partial: bool,
) -> Result<()> {
    let entries: Vec<Value> = nodes
        .iter()
        .map(|r| {
            let mut v = r.node.to_json();
            v["mtime_ns"] = json!(r.mtime_ns);
            v["size"] = json!(r.size);
            v["state"] = json!(state_str(r.state));
            v
        })
        .collect();
    let mut v = json!({"format": RECORD_FORMAT, "name": name, "recorded_ns": recorded_ns, "entries": entries});
    if partial {
        v["partial"] = Value::Bool(true);
    }
    write_atomic(&dir.join(TREE_RECORD_NAME), v.to_string().as_bytes())
}

/// True when the recorded size and time still match `m` and are old enough to be trusted.
fn stat_trusted(r: &RecNode, m: &fs::Metadata, recorded_ns: u64) -> bool {
    let t = mtime_ns(m);
    r.size == m.len() && r.mtime_ns == t && t.saturating_add(RACY_NS) < recorded_ns
}

/// Adds owner access to `dir` so its entries can be removed.
fn open_dir_for_write(dir: &Path) {
    if let Ok(m) = fs::symlink_metadata(dir) {
        if m.is_dir() {
            let _ =
                fs::set_permissions(dir, fs::Permissions::from_mode((m.mode() & 0o7777) | 0o700));
        }
    }
}

fn collect_remaining(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let mut names = Vec::new();
    for e in fs::read_dir(dir)? {
        names.push(e?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    for name in names {
        let r = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let p = dir.join(&name);
        if fs::symlink_metadata(&p)?.is_dir() {
            collect_remaining(&p, &r, out)?;
        } else {
            out.push(r);
        }
    }
    Ok(())
}

/// Files at least this large are synced and evicted from the page cache after extraction.
const DROP_CACHE_MIN_BYTES: u64 = 1 << 20;

impl Store {
    /// Stores `rel` of a tree under `<name>/<rel>`, returning its blake3, length and the blob
    /// bytes newly written. An empty file has no stored form.
    fn ingest_tree_file(
        &self,
        name: &str,
        rel: &str,
        path: &Path,
        size: u64,
    ) -> Result<(String, u64, u64)> {
        if size == 0 {
            return Ok((empty_hash(), 0, 0));
        }
        let key = file_key(name, rel);
        let r = self.ingest(&key, path)?;
        let m = self.manifest(&key)?;
        let h = m["blake3"].as_str().ok_or(Error::Corrupt("blake3"))?;
        Ok((h.to_string(), r.original, r.added))
    }

    /// Writes the tree manifest for `name`, returning its checksum.
    fn commit_tree(&self, name: &str, nodes: &[Node]) -> Result<String> {
        let mut m = json!({"format": MANIFEST_FORMAT, "name": name, "kind": "tree",
                           "entries": nodes.iter().map(Node::to_json).collect::<Vec<_>>()});
        let sum = body_hash(&m);
        m["manifest_blake3"] = Value::String(sum.clone());
        write_atomic(
            &self.manifest_path(&tree_key(name)),
            m.to_string().as_bytes(),
        )?;
        Ok(sum)
    }

    /// Reads and validates the tree manifest of `name`.
    fn load_tree(&self, name: &str) -> Result<(Vec<Node>, String)> {
        let m = self.manifest(&tree_key(name)).map_err(|e| match e {
            Error::NotFound(_) => Error::NotFound(name.to_string()),
            e => e,
        })?;
        if m["kind"].as_str() != Some("tree") || m["name"].as_str() != Some(name) {
            return Err(Error::Corrupt("tree manifest"));
        }
        let nodes = m["entries"]
            .as_array()
            .ok_or(Error::Corrupt("tree manifest"))?
            .iter()
            .map(Node::from_json)
            .collect::<Result<Vec<_>>>()?;
        validate_nodes(nodes.iter())?;
        let sum = m["manifest_blake3"].as_str().unwrap_or("").to_string();
        Ok((nodes, sum))
    }

    /// True when a tree named `name` is stored.
    pub fn has_tree(&self, name: &str) -> bool {
        self.load_tree(name).is_ok()
    }

    /// Names of every stored tree, sorted.
    pub fn list_trees(&self) -> Result<Vec<String>> {
        let dir = self.manifest_path("").parent().map(Path::to_path_buf);
        let dir = dir.ok_or(Error::Corrupt("store layout"))?;
        let mut out = Vec::new();
        for e in fs::read_dir(dir)? {
            let p = e?.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let v = crate::store::parse_manifest(&fs::read(&p)?)?;
            if v["kind"].as_str() == Some("tree") {
                if let Some(n) = v["name"].as_str() {
                    out.push(n.to_string());
                }
            }
        }
        out.sort();
        Ok(out)
    }

    /// Stores the directory tree at `root` under `name`: every regular file through the segment
    /// pipeline as `<name>/<relative path>`, plus the directories, symlinks and modes. Symlinks
    /// are stored verbatim and must be relative and stay inside the tree; sockets, devices and
    /// fifos are rejected.
    pub fn ingest_tree(&self, name: &str, root: &Path) -> Result<TreeIngestReport> {
        if name.is_empty() {
            return Err(Error::Invalid("empty tree name"));
        }
        let scanned = scan(root, false)?;
        let hashed: Vec<(String, u64, u64)> = scanned
            .par_iter()
            .map(|s| match s.kind {
                Kind::File => self.ingest_tree_file(name, &s.rel, &root.join(&s.rel), s.size),
                _ => Ok((String::new(), 0, 0)),
            })
            .collect::<Result<_>>()?;
        let mut report = TreeIngestReport {
            files: 0,
            symlinks: 0,
            dirs: 0,
            original: 0,
            added: 0,
        };
        let mut nodes = Vec::with_capacity(scanned.len());
        for (s, (h, len, added)) in scanned.iter().zip(hashed) {
            match s.kind {
                Kind::File => report.files += 1,
                Kind::Symlink => report.symlinks += 1,
                Kind::Dir => report.dirs += 1,
            }
            report.original += len;
            report.added += added;
            nodes.push(Node {
                path: s.rel.clone(),
                kind: s.kind,
                mode: s.mode,
                target: s.target.clone(),
                len,
                blake3: h,
            });
        }
        validate_nodes(nodes.iter())?;
        self.commit_tree(name, &nodes)?;
        Ok(report)
    }

    /// Lists every regular file and symlink of the stored tree `name` in manifest order.
    pub fn tree_file_list(&self, name: &str) -> Result<Vec<TreeFileInfo>> {
        let (nodes, _) = self.load_tree(name)?;
        let index = node_index(&nodes);
        Ok(nodes
            .iter()
            .filter(|n| n.kind != Kind::Dir)
            .map(|n| {
                let len = match n.kind {
                    Kind::Symlink => find_node(&index, &n.path)
                        .ok()
                        .filter(|t| t.kind == Kind::File)
                        .map_or(0, |t| t.len),
                    _ => n.len,
                };
                TreeFileInfo {
                    path: n.path.clone(),
                    len,
                    is_symlink: n.kind == Kind::Symlink,
                    link_target: n.target.clone(),
                }
            })
            .collect())
    }

    /// Writes the exact original bytes of the file `rel_path` of the stored tree `name` to `out`,
    /// strictly in order, and returns their count. Symlinks are followed lexically inside the
    /// tree; an unknown path, a directory or a dangling link is an error. Each segment's hash is
    /// checked before any of its bytes are written and the whole-file blake3 is checked against
    /// the tree manifest before returning `Ok`; on any error the bytes already written are
    /// invalid. At most about [`CHUNK_BYTES`] of decoded data are held at a time, and the pages
    /// of each blob read are evicted from the page cache.
    pub fn stream_tree_file(&self, name: &str, rel_path: &str, out: &mut dyn Write) -> Result<u64> {
        self.stream_tree_file_with_budget(name, rel_path, CHUNK_BYTES as u64, out)
    }

    /// Like [`Store::stream_tree_file`], but decodes ahead in parallel: the decoded bytes held
    /// at once (decoding, finished, or being written to `out`) stay within `budget_bytes`, and
    /// a single segment larger than the budget is admitted alone. Bytes reach `out` strictly in
    /// file order.
    pub fn stream_tree_file_with_budget(
        &self,
        name: &str,
        rel_path: &str,
        budget_bytes: u64,
        out: &mut dyn Write,
    ) -> Result<u64> {
        let done = self.stream_tree_blocks(name, rel_path, budget_bytes, &mut |b| {
            out.write_all(b)?;
            Ok(true)
        })?;
        done.ok_or(Error::Corrupt("stream stopped early"))
    }

    /// Streams the safetensors file `rel_path` of tree `name` tensor by tensor: `on_tensor` is
    /// called once per tensor in file offset order with the tensor's exact bytes (a slice valid
    /// only during the call; a zero-length tensor gets an empty slice). The header is read from
    /// the verified stream and rejected when oversized, malformed, or when its tensors leave a
    /// gap, overlap, or do not end exactly at the end of the file. At most one tensor is
    /// buffered, in a reusable buffer sized to the largest tensor that spans several blocks.
    /// Returns the file's byte count after the whole-file blake3 verifies; callbacks run before
    /// that final check, so on `Err` every tensor delivered so far must be discarded.
    pub fn stream_safetensors(
        &self,
        name: &str,
        rel_path: &str,
        on_tensor: &mut dyn FnMut(&SafetensorsTensorMeta, &[u8]) -> Result<()>,
    ) -> Result<u64> {
        let mut feed = StFeed::new(Some(on_tensor));
        let done =
            self.stream_tree_blocks(name, rel_path, CHUNK_BYTES as u64, &mut |b| feed.feed(b))?;
        feed.finish()?;
        done.ok_or(Error::Corrupt("stream stopped early"))
    }

    /// Reads the tensor table of the safetensors file `rel_path` of tree `name`, in file offset
    /// order, decoding only as far as the end of the header. Every decoded segment is verified
    /// against its manifest hash; the whole-file hash is not checked.
    pub fn safetensors_header(
        &self,
        name: &str,
        rel_path: &str,
    ) -> Result<Vec<SafetensorsTensorMeta>> {
        let mut feed = StFeed::new(None);
        self.stream_tree_blocks(name, rel_path, CHUNK_BYTES as u64, &mut |b| feed.feed(b))?;
        feed.finish()?;
        Ok(std::mem::take(&mut feed.metas))
    }

    /// Decodes the file `rel_path` of tree `name` ahead of the consumer on plain worker threads
    /// and hands each verified segment to `sink` in file order; `sink` returns false to stop.
    /// The decoded bytes held at once, including the segment being sunk, stay within
    /// `budget_bytes` (a single larger segment is admitted alone). Budget is reserved in segment
    /// order, so the oldest unconsumed segment can always make progress. Returns the verified
    /// byte count after the whole-file check, or `None` when the sink stopped the stream. On any
    /// error no later segment is delivered.
    ///
    /// The budget gate blocks, so it is taken only by plain threads that are not rayon workers.
    fn stream_tree_blocks(
        &self,
        name: &str,
        rel_path: &str,
        budget_bytes: u64,
        sink: &mut dyn FnMut(&[u8]) -> Result<bool>,
    ) -> Result<Option<u64>> {
        let (nodes, _) = self.load_tree(name)?;
        let node = find_node(&node_index(&nodes), rel_path)?;
        if node.kind != Kind::File {
            return Err(Error::Invalid("tree path is not a regular file"));
        }
        if node.len == 0 {
            return Ok(Some(0));
        }
        let m = self.manifest(&file_key(name, &node.path))?;
        if m["blake3"].as_str() != Some(node.blake3.as_str()) || m["len"].as_u64() != Some(node.len)
        {
            return Err(Error::Corrupt("tree file differs from tree manifest"));
        }
        let (segs, total) = manifest_segments(&m)?;
        if total != node.len {
            return Err(Error::Corrupt("segment lengths differ from file length"));
        }
        let budget = Budget::new(budget_bytes.max(1));
        let mut txs = Vec::with_capacity(segs.len());
        let mut rxs = Vec::with_capacity(segs.len());
        for _ in &segs {
            let (tx, rx) = mpsc::channel::<Result<Vec<u8>>>();
            txs.push(Mutex::new(Some(tx)));
            rxs.push(rx);
        }
        let next = Mutex::new(0usize);
        let workers = rayon::current_num_threads().min(segs.len()).max(1);
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(|| loop {
                    let i = {
                        let mut n = next.lock().unwrap_or_else(|e| e.into_inner());
                        let Some(s) = segs.get(*n) else { break };
                        if !budget.acquire(s.len) {
                            break;
                        }
                        *n += 1;
                        *n - 1
                    };
                    // The worker owns segment i's sender while it decodes, so a panic drops it
                    // and the consumer's receive fails instead of waiting.
                    let tx = txs[i].lock().unwrap_or_else(|e| e.into_inner()).take();
                    let r = self.verified_segment(&segs[i], true);
                    if let Some(tx) = tx {
                        let _ = tx.send(r);
                    }
                });
            }
            let mut consume = || -> Result<Option<u64>> {
                let mut hasher = blake3::Hasher::new();
                let mut written = 0u64;
                for (i, rx) in rxs.iter().enumerate() {
                    let buf = rx
                        .recv()
                        .map_err(|_| Error::Corrupt("stream worker failed"))??;
                    if !sink(&buf)? {
                        return Ok(None);
                    }
                    hasher.update_rayon(&buf);
                    written += buf.len() as u64;
                    drop(buf);
                    budget.release(segs[i].len);
                }
                if written != node.len || hex(&hasher.finalize()) != node.blake3 {
                    return Err(Error::Corrupt("restored bytes differ from ingested file"));
                }
                Ok(Some(written))
            };
            let _stop = StopOnDrop(&budget);
            consume()
        })
    }

    /// Writes one tree file to `path`, decoding its segments in groups bounded by `budget` and
    /// checking the whole-file blake3 and length against the tree manifest.
    fn write_tree_file(
        &self,
        name: &str,
        path: &Path,
        node: &Node,
        budget: u64,
        drop_cache: bool,
    ) -> Result<()> {
        let f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        if node.len > 0 {
            let m = self.manifest(&file_key(name, &node.path))?;
            if m["blake3"].as_str() != Some(node.blake3.as_str())
                || m["len"].as_u64() != Some(node.len)
            {
                return Err(Error::Corrupt("tree file differs from tree manifest"));
            }
            let mut segs: Vec<(String, Option<String>, u64, u64)> = Vec::new();
            let mut off = 0u64;
            for s in m["segments"].as_array().ok_or(Error::Corrupt("segments"))? {
                let len = s["len"].as_u64().ok_or(Error::Corrupt("segment length"))?;
                let hash = s["hash"].as_str().ok_or(Error::Corrupt("hash"))?;
                segs.push((
                    hash.to_string(),
                    s["dtype"].as_str().map(str::to_string),
                    len,
                    off,
                ));
                off = off
                    .checked_add(len)
                    .ok_or(Error::Corrupt("segment length"))?;
            }
            if off != node.len {
                return Err(Error::Corrupt("segment lengths differ from file length"));
            }
            f.set_len(node.len)?;
            let mut hasher = blake3::Hasher::new();
            let mut i = 0;
            while i < segs.len() {
                let mut j = i;
                let mut bytes = 0u64;
                while j < segs.len() && (j == i || bytes + segs[j].2 <= budget) {
                    bytes += segs[j].2;
                    j += 1;
                }
                let bufs: Vec<Vec<u8>> = segs[i..j]
                    .par_iter()
                    .map(|(hash, dtype, len, offset)| -> Result<Vec<u8>> {
                        let bytes = fs::read(self.blobs_dir().join(blob_name(hash, dtype)))
                            .map_err(|_| Error::Corrupt("missing blob"))?;
                        let raw = decode_blob(&Blob::read(&mut Reader::new(&bytes))?)?;
                        if raw.len() as u64 != *len {
                            return Err(Error::Corrupt("segment length"));
                        }
                        f.write_all_at(&raw, *offset)?;
                        Ok(raw)
                    })
                    .collect::<Result<_>>()?;
                for b in &bufs {
                    hasher.update_rayon(b);
                }
                i = j;
            }
            if hex(&hasher.finalize()) != node.blake3 {
                return Err(Error::Corrupt("restored bytes differ from ingested file"));
            }
        }
        if drop_cache && node.len >= DROP_CACHE_MIN_BYTES {
            f.sync_all()?;
            crate::lifecycle::drop_page_cache(&f);
        }
        drop(f);
        fs::set_permissions(path, fs::Permissions::from_mode(node.mode))?;
        Ok(())
    }

    /// Rebuilds the stored tree `name` at `dest`, which must not exist or must be an empty
    /// directory. Files and symlinks matching `opts.exclude_suffixes` are not written and the
    /// record is marked partial: the directories of the whole tree are created, release removes
    /// only what was written, and repack is refused. Everything is written into a temporary sibling directory, each file verified
    /// against its blake3, and renamed into place at the end; on failure nothing is left behind.
    /// Files are extracted in parallel batches whose total size stays within
    /// `opts.memory_budget_bytes`. `dest/.cow-tree.json` records what was written.
    pub fn extract_tree(
        &self,
        name: &str,
        dest: &Path,
        opts: ExtractOpts,
    ) -> Result<TreeExtractReceipt> {
        let (all_nodes, _) = self.load_tree(name)?;
        let skip = excluded_paths(&all_nodes, &opts.exclude_suffixes);
        let partial = !skip.is_empty();
        let nodes: Vec<Node> = all_nodes
            .into_iter()
            .filter(|n| !skip.contains(&n.path))
            .collect();
        match fs::symlink_metadata(dest) {
            Ok(m) => {
                if !m.is_dir() || fs::read_dir(dest)?.next().is_some() {
                    return Err(Error::Refused(format!(
                        "{} exists and is not an empty directory",
                        dest.display()
                    )));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let base = dest
            .file_name()
            .ok_or(Error::Invalid("destination has no name"))?
            .to_string_lossy()
            .into_owned();
        let parent = match dest.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        fs::create_dir_all(&parent)?;
        let tmp = parent.join(format!(
            ".{base}.cow-tmp-{}-{}-{}",
            std::process::id(),
            now_ns(),
            TREE_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&tmp)?;
        let run = || -> Result<TreeExtractReceipt> {
            let recorded_ns = now_ns();
            let budget = opts.memory_budget_bytes.max(1);
            let mut receipt = TreeExtractReceipt {
                name: name.to_string(),
                path: dest.to_path_buf(),
                files: 0,
                symlinks: 0,
                dirs: 0,
                bytes: 0,
            };
            for n in nodes.iter().filter(|n| n.kind == Kind::Dir) {
                fs::create_dir(tmp.join(&n.path))?;
                receipt.dirs += 1;
            }
            let files: Vec<&Node> = nodes.iter().filter(|n| n.kind == Kind::File).collect();
            let mut i = 0;
            while i < files.len() {
                let mut j = i;
                let mut bytes = 0u64;
                while j < files.len() && (j == i || bytes + files[j].len <= budget) {
                    bytes += files[j].len;
                    j += 1;
                }
                files[i..j].par_iter().try_for_each(|n| {
                    self.write_tree_file(name, &tmp.join(&n.path), n, budget, opts.drop_cache)
                })?;
                i = j;
            }
            receipt.files = files.len() as u64;
            receipt.bytes = files.iter().map(|n| n.len).sum();
            for n in nodes.iter().filter(|n| n.kind == Kind::Symlink) {
                let target = n.target.as_deref().ok_or(Error::Corrupt("tree entry"))?;
                std::os::unix::fs::symlink(target, tmp.join(&n.path))?;
                receipt.symlinks += 1;
            }
            let mut recs = Vec::with_capacity(nodes.len());
            for n in &nodes {
                let (size, mt) = match n.kind {
                    Kind::File => {
                        let m = fs::symlink_metadata(tmp.join(&n.path))?;
                        (m.len(), mtime_ns(&m))
                    }
                    _ => (0, 0),
                };
                recs.push(RecNode {
                    node: n.clone(),
                    mtime_ns: mt,
                    size,
                    state: FileState::Clean,
                });
            }
            write_record(&tmp, name, recorded_ns, &recs, partial)?;
            for n in nodes.iter().rev().filter(|n| n.kind == Kind::Dir) {
                fs::set_permissions(tmp.join(&n.path), fs::Permissions::from_mode(n.mode))?;
            }
            sync_dir(&tmp)?;
            fs::rename(&tmp, dest)?;
            sync_dir(&parent)?;
            Ok(receipt)
        };
        match run() {
            Ok(r) => Ok(r),
            Err(e) => {
                for n in nodes.iter().filter(|n| n.kind == Kind::Dir) {
                    open_dir_for_write(&tmp.join(&n.path));
                }
                let _ = fs::remove_dir_all(&tmp);
                Err(e)
            }
        }
    }

    /// Stores the edits made under `dest` back into the tree it was extracted from; a partial
    /// extraction is refused with `Error::Refused`. A file is
    /// hashed only when its size or modification time differs from the record (or always, with
    /// `paranoid`); changed and new files are ingested, deletions and new directories and symlinks
    /// are recorded, and a new tree manifest is committed only when the tree differs.
    pub fn repack_tree_with(&self, dest: &Path, paranoid: bool) -> Result<TreeRepackReport> {
        let rec = load_record(dest)?.ok_or_else(|| Error::NotFound(dest.display().to_string()))?;
        if rec.partial {
            return Err(Error::Refused(format!(
                "{} is a partial extraction and cannot be repacked",
                dest.display()
            )));
        }
        let recorded_ns = now_ns();
        let scanned = scan(dest, true)?;
        let old: HashMap<&str, &RecNode> = rec
            .nodes
            .iter()
            .map(|r| (r.node.path.as_str(), r))
            .collect();
        let done: Vec<Rebuilt> = scanned
            .par_iter()
            .map(|s| -> Result<Rebuilt> {
                let prev = old.get(s.rel.as_str()).filter(|r| r.node.kind == s.kind);
                let plain =
                    |len: u64, blake3: String, size: u64, mt: u64, state: FileState| RecNode {
                        node: Node {
                            path: s.rel.clone(),
                            kind: s.kind,
                            mode: s.mode,
                            target: s.target.clone(),
                            len,
                            blake3,
                        },
                        mtime_ns: mt,
                        size,
                        state,
                    };
                if s.kind != Kind::File {
                    return Ok((plain(0, String::new(), 0, 0, FileState::Clean), false, None));
                }
                let path = dest.join(&s.rel);
                if let Some(p) = prev {
                    let trusted = !paranoid
                        && p.size == s.size
                        && p.mtime_ns == s.mtime_ns
                        && s.mtime_ns.saturating_add(RACY_NS) < rec.recorded_ns;
                    if trusted {
                        let n = plain(
                            p.node.len,
                            p.node.blake3.clone(),
                            s.size,
                            s.mtime_ns,
                            p.state,
                        );
                        return Ok((n, false, None));
                    }
                }
                let (h, len) = hash_path(&path)?;
                if let Some(p) = prev {
                    if h == p.node.blake3 && len == p.node.len {
                        let n = plain(len, h, s.size, s.mtime_ns, p.state);
                        return Ok((n, true, None));
                    }
                }
                let (b, l, added) = self.ingest_tree_file(&rec.name, &s.rel, &path, len)?;
                let n = plain(l, b, s.size, s.mtime_ns, FileState::Repacked);
                Ok((n, true, Some((prev.is_none(), added))))
            })
            .collect::<Result<_>>()?;
        let mut report = TreeRepackReport::default();
        let present: HashSet<&str> = scanned
            .iter()
            .filter(|s| s.kind == Kind::File)
            .map(|s| s.rel.as_str())
            .collect();
        for r in &rec.nodes {
            if r.node.kind == Kind::File && !present.contains(r.node.path.as_str()) {
                report.deleted.push(r.node.path.clone());
            }
        }
        let mut recs = Vec::with_capacity(done.len());
        for (r, hashed, ingested) in done {
            report.hashed += hashed as u64;
            if let Some((is_new, added)) = ingested {
                if is_new {
                    report.added.push(r.node.path.clone());
                } else {
                    report.changed.push(r.node.path.clone());
                }
                report.bytes_added += added;
            }
            recs.push(r);
        }
        let nodes: Vec<Node> = recs.iter().map(|r| r.node.clone()).collect();
        let stored = self.load_tree(&rec.name).ok();
        if stored.is_none_or(|(n, _)| n != nodes) {
            self.commit_tree(&rec.name, &nodes)?;
            report.committed = true;
        }
        write_record(dest, &rec.name, recorded_ns, &recs, false)?;
        Ok(report)
    }

    /// [`Store::repack_tree_with`] trusting matching size and time.
    pub fn repack_tree(&self, dest: &Path) -> Result<TreeRepackReport> {
        self.repack_tree_with(dest, false)
    }

    /// State of every file recorded under `dest`; a missing or altered file is `Modified`.
    pub fn tree_status(&self, dest: &Path) -> Result<Vec<(String, FileState)>> {
        let rec = load_record(dest)?.ok_or_else(|| Error::NotFound(dest.display().to_string()))?;
        let mut out = Vec::new();
        for r in rec.nodes.iter().filter(|r| r.node.kind == Kind::File) {
            let state = match fs::symlink_metadata(dest.join(&r.node.path)) {
                Ok(m) if m.is_file() => {
                    let same = stat_trusted(r, &m, rec.recorded_ns)
                        || hash_path(&dest.join(&r.node.path))?.0 == r.node.blake3;
                    match (same, r.state) {
                        (true, FileState::Repacked) => FileState::Repacked,
                        (true, _) => FileState::Clean,
                        (false, _) => FileState::Modified,
                    }
                }
                _ => FileState::Modified,
            };
            out.push((r.node.path.clone(), state));
        }
        Ok(out)
    }

    /// Removes the paths an extraction recorded under `dest`, returning whether anything was
    /// released. See [`Store::release_tree_report`].
    pub fn release_tree(&self, dest: &Path) -> Result<bool> {
        Ok(self.release_tree_report(dest)?.released)
    }

    /// Deletes exactly the files, symlinks and directories recorded under `dest`, then the
    /// record. Nothing is removed unless every recorded file still present matches the record and
    /// the stored tree manifest covers the record with all its blobs intact; otherwise the call
    /// fails with `Error::Refused` naming the path. Files already missing are skipped. Paths the
    /// record does not list stay, keep their directories in place and are reported. The directory
    /// `dest` itself is never removed. A missing record releases nothing.
    pub fn release_tree_report(&self, dest: &Path) -> Result<TreeReleaseReport> {
        let Some(rec) = load_record(dest)? else {
            return Ok(TreeReleaseReport::default());
        };
        let (stored, _) = self.load_tree(&rec.name).map_err(|e| match e {
            Error::NotFound(n) => Error::Refused(format!("store has no tree named {n}")),
            e => e,
        })?;
        let stored: HashMap<&str, &Node> = stored.iter().map(|n| (n.path.as_str(), n)).collect();
        for r in &rec.nodes {
            let covered = stored.get(r.node.path.as_str()).is_some_and(|s| {
                s.kind == r.node.kind
                    && match r.node.kind {
                        Kind::File => s.blake3 == r.node.blake3 && s.len == r.node.len,
                        Kind::Symlink => s.target == r.node.target,
                        Kind::Dir => true,
                    }
            });
            if !covered {
                return Err(Error::Refused(format!(
                    "{} is not covered by the stored tree {}",
                    r.node.path, rec.name
                )));
            }
        }
        rec.nodes.par_iter().try_for_each(|r| -> Result<()> {
            let path = dest.join(&r.node.path);
            let m = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            let changed = |why: &str| Error::Refused(format!("{} {why}", r.node.path));
            match r.node.kind {
                Kind::Dir => {
                    if !m.is_dir() {
                        return Err(changed("changed type; repack it first"));
                    }
                }
                Kind::Symlink => {
                    let same = m.file_type().is_symlink()
                        && fs::read_link(&path)
                            .is_ok_and(|t| t.to_str() == r.node.target.as_deref());
                    if !same {
                        return Err(changed("has changes that are not stored; repack it first"));
                    }
                }
                Kind::File => {
                    if !m.is_file() {
                        return Err(changed("changed type; repack it first"));
                    }
                    if !stat_trusted(r, &m, rec.recorded_ns) && hash_path(&path)?.0 != r.node.blake3
                    {
                        return Err(changed("has changes that are not stored; repack it first"));
                    }
                    if r.node.len > 0 && !self.tree_file_intact(&rec.name, &r.node) {
                        return Err(changed("cannot be verified in the store"));
                    }
                }
            }
            Ok(())
        })?;
        let dirs: Vec<&RecNode> = rec
            .nodes
            .iter()
            .filter(|r| r.node.kind == Kind::Dir)
            .collect();
        for d in &dirs {
            open_dir_for_write(&dest.join(&d.node.path));
        }
        for r in rec.nodes.iter().filter(|r| r.node.kind != Kind::Dir) {
            match fs::remove_file(dest.join(&r.node.path)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        for d in dirs.iter().rev() {
            let p = dest.join(&d.node.path);
            if let Err(e) = fs::remove_dir(&p) {
                let nonempty = fs::read_dir(&p).is_ok_and(|mut r| r.next().is_some());
                if nonempty {
                    let _ = fs::set_permissions(&p, fs::Permissions::from_mode(d.node.mode));
                } else if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(e.into());
                }
            }
        }
        match fs::remove_file(dest.join(TREE_RECORD_NAME)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        sync_dir(dest)?;
        let mut unrecorded = Vec::new();
        collect_remaining(dest, "", &mut unrecorded)?;
        Ok(TreeReleaseReport {
            released: true,
            unrecorded,
        })
    }

    /// True when the stored file behind `node` has a manifest matching it and every blob of it is
    /// present with its recorded size.
    fn tree_file_intact(&self, name: &str, node: &Node) -> bool {
        let Ok(m) = self.manifest(&file_key(name, &node.path)) else {
            return false;
        };
        if m["blake3"].as_str() != Some(node.blake3.as_str()) || m["len"].as_u64() != Some(node.len)
        {
            return false;
        }
        let Some(segs) = m["segments"].as_array() else {
            return false;
        };
        segs.iter().all(|s| {
            let (Some(h), Some(len)) = (s["hash"].as_str(), s["len"].as_u64()) else {
                return false;
            };
            let dtype = s["dtype"].as_str().map(str::to_string);
            let p = self.blobs_dir().join(blob_name(h, &dtype));
            Self::blob_present(&p, len)
        })
    }
}

/// Stops a [`Budget`] when dropped, so blocked producers wake on every exit path of a consumer.
struct StopOnDrop<'a>(&'a Budget);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        self.0.stop();
    }
}

#[cfg(test)]
mod stream_window_tests {
    use super::*;

    fn store_with_segments(dir: &Path, sizes: &[usize]) -> (Store, Vec<u8>) {
        let src = dir.join("src");
        fs::create_dir_all(&src).unwrap();
        let mut hdr = String::from("{");
        let mut off = 0usize;
        for (i, n) in sizes.iter().enumerate() {
            if i > 0 {
                hdr.push(',');
            }
            hdr += &format!(
                "\"t{i}\":{{\"dtype\":\"U8\",\"shape\":[{n}],\"data_offsets\":[{off},{}]}}",
                off + n
            );
            off += n;
        }
        hdr.push('}');
        let mut file = (hdr.len() as u64).to_le_bytes().to_vec();
        file.extend_from_slice(hdr.as_bytes());
        for (i, n) in sizes.iter().enumerate() {
            file.extend((0..*n).map(|k| (k * 31 + i * 7) as u8));
        }
        fs::write(src.join("m.safetensors"), &file).unwrap();
        let store = Store::open(dir.join("store")).unwrap();
        store.ingest_tree("t", &src).unwrap();
        (store, file)
    }

    #[test]
    fn sink_returning_false_stops_with_none() {
        let d = tempfile::tempdir().unwrap();
        let (store, _) = store_with_segments(d.path(), &[4096; 24]);
        for budget in [1u64, 3 * 4096, u64::MAX] {
            let mut calls = 0;
            let r = store
                .stream_tree_blocks("t", "m.safetensors", budget, &mut |_| {
                    calls += 1;
                    Ok(false)
                })
                .unwrap();
            assert_eq!(r, None);
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn sink_error_stops_the_stream() {
        let d = tempfile::tempdir().unwrap();
        let (store, _) = store_with_segments(d.path(), &[4096; 24]);
        let mut calls = 0;
        let r = store.stream_tree_blocks("t", "m.safetensors", 4096, &mut |_| {
            calls += 1;
            Err(Error::Invalid("sink refused"))
        });
        assert!(r.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn windowed_stream_matches_file_for_every_budget() {
        let d = tempfile::tempdir().unwrap();
        let mut sizes = vec![1 << 20];
        sizes.extend([512; 40]);
        sizes.push(300_000);
        let (store, file) = store_with_segments(d.path(), &sizes);
        for budget in [0u64, 1, 4096, 1 << 20, (1 << 20) + 5000, 8 << 20, u64::MAX] {
            let mut out = Vec::new();
            let n = store
                .stream_tree_file_with_budget("t", "m.safetensors", budget, &mut out)
                .unwrap();
            assert_eq!(n, file.len() as u64);
            assert!(out == file, "budget {budget}");
        }
    }
}
