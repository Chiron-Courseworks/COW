# Rust library

The `cow` crate (`crates/cow`) is the engine behind `cowctl`. Add it as a path or git
dependency:

```toml
[dependencies]
cow = { path = "../cow/crates/cow" }
```

Everything below is re-exported at the crate root unless a module path is shown.
Operations return `cow::Result<T>`, whose error type is:

```rust
pub enum Error {
    Io(std::io::Error),   // file system trouble
    Corrupt(&'static str),// the store or a stream failed verification
    NotFound(String),     // no such tree, file, or extraction record
    Invalid(&'static str),// input that cannot be represented or is malformed
    Refused(String),      // the operation declined to proceed; the text names the file
}
```

`cowctl` maps these to exit codes 1, 1, 4, 1 and 3 respectively (`Io`, `Corrupt` and
`Invalid` are all 1).

## Opening a store

```rust
use cow::Store;

let store = Store::open("/path/to/store")?;   // creates blobs/ and manifests/ if absent
let totals = store.stats()?;                  // StoreStats { files, original, stored }
println!("{} files, {} -> {} bytes", totals.files, totals.original, totals.stored);
# Ok::<(), cow::Error>(())
```

A `Store` is a handle to a directory. Every blob and manifest is published atomically
(temporary file, fsync, rename), but the library does not otherwise coordinate
concurrent writers.

Worker threads come from the global rayon pool. Call
`rayon::ThreadPoolBuilder::new().num_threads(n).build_global()` early to size it
(`cowctl` does this from `COW_THREADS`).

## Single files

```rust
use cow::{ExtractOpts, IngestOpts, Store};
use std::path::Path;

let store = Store::open("/path/to/store")?;

// Store a file. Only segments not already present are written.
let rep = store.ingest("org/model/model-00001.safetensors", Path::new("/path/to/model-00001.safetensors"))?;
println!("{} bytes in, {} bytes added", rep.original, rep.added);

// Same, with a smaller chunk size for large tensors (default cow::CHUNK_BYTES = 16 MiB).
store.ingest_with("name", Path::new("/path/to/file"), IngestOpts { chunk_bytes: 4 << 20 })?;

// Decode without writing and compare with the hash recorded at ingest.
store.verify("org/model/model-00001.safetensors")?;

// Write the exact bytes to a path (temp file, fsync, rename; nothing left on failure).
store.restore_to("org/model/model-00001.safetensors", Path::new("/path/to/out.safetensors"))?;

// Extract into a working directory and track it in .cow-extract.json.
let receipt = store.extract("org/model/model-00001.safetensors", Path::new("/path/to/work"), ExtractOpts::default())?;
println!("{} {} {}", receipt.path.display(), receipt.len, receipt.blake3);

// ... edit /path/to/work/model-00001.safetensors ...
let status = store.extract_status(Path::new("/path/to/work"))?; // Vec<(name, FileState)>
let report = store.repack(Path::new("/path/to/work"))?;        // RepackReport { files, bytes_added }
store.release(Path::new("/path/to/work"))?;                    // delete the extracted files if safely stored
# Ok::<(), cow::Error>(())
```

- `ingest` never modifies or deletes the source.
- `extract` names the file after the last `/`-separated component of the stored name.
  The restored bytes are hashed against the stored whole-file hash before the rename.
- `repack` hashes each recorded file; unchanged files write nothing, changed files are
  ingested (reusing unchanged segments) and marked `FileState::Repacked`.
- `release` returns `Error::Refused` unless every recorded file that is still present
  matches the store and the stored copy verifies. It removes nothing in that case.
- `FileState` is `Clean`, `Modified` or `Repacked`.

## Directory trees

```rust
use cow::{ExtractOpts, Store};
use std::path::Path;

let store = Store::open("/path/to/store")?;

let r = store.ingest_tree("hub/models--org--model", Path::new("/path/to/model_dir"))?;
println!("{} files, {} symlinks, {} dirs, {} bytes, {} added", r.files, r.symlinks, r.dirs, r.original, r.added);

assert!(store.has_tree("hub/models--org--model"));
let all: Vec<String> = store.list_trees()?;

for f in store.tree_file_list("hub/models--org--model")? {
    // TreeFileInfo { path, len, is_symlink, link_target }
    println!("{}\t{}", f.len, f.path);
}

// Full extraction.
store.extract_tree("hub/models--org--model", Path::new("/path/to/dest"), ExtractOpts::default())?;

// Partial extraction: leave the safetensors shards in the store.
let opts = ExtractOpts {
    exclude_suffixes: vec![".safetensors".to_string()],
    ..ExtractOpts::default()
};
store.extract_tree("hub/models--org--model", Path::new("/path/to/meta_only"), opts)?;

// Working-copy lifecycle.
let states = store.tree_status(Path::new("/path/to/dest"))?;       // Vec<(path, FileState)>
let rep = store.repack_tree(Path::new("/path/to/dest"))?;          // TreeRepackReport
let rep = store.repack_tree_with(Path::new("/path/to/dest"), true)?; // paranoid: hash every file
let rel = store.release_tree_report(Path::new("/path/to/dest"))?;  // TreeReleaseReport { released, unrecorded }
let released: bool = store.release_tree(Path::new("/path/to/dest"))?;
# Ok::<(), cow::Error>(())
```

`ExtractOpts` fields:

| Field | Default | Meaning |
|---|---|---|
| `memory_budget_bytes` | 4 GiB | upper bound on raw segment bytes (single files) or file bytes (trees) processed concurrently; one item larger than the budget is processed alone |
| `drop_cache` | `true` | ask the kernel to evict the extracted file's pages from the page cache once it is durable |
| `exclude_suffixes` | empty | tree extraction skips files and symlinks whose path ends with one of these suffixes, and regular files only reachable through skipped links; the result is partial. Empty strings are ignored. Ignored by single-file `extract` |

Behavior to rely on:

- `extract_tree` requires `dest` to be absent or an empty directory, else
  `Error::Refused`. Output is built in a temporary sibling and renamed into place.
- A partial extraction cannot be repacked: `repack_tree` returns `Error::Refused`.
  `release_tree` on it removes only what was written.
- `repack_tree` and `tree_status` on a directory without `.cow-tree.json` return
  `Error::NotFound`; `release_tree` on such a directory returns `Ok(false)`.
- `release_tree_report` leaves paths the record does not list in place and returns
  them in `unrecorded`; it never removes `dest` itself.
- `TreeRepackReport` has `changed`, `added`, `deleted`, `hashed`, `bytes_added` and
  `committed`.

## Streaming

Streaming reads a stored file and hands the verified bytes to your code in file order,
without writing an extracted copy. It is the basis of the vLLM plugin.

### Verification semantics

For `stream_tree_file`, `stream_safetensors` and `safetensors_header`:

1. Each segment is decoded and compared with its recorded hash **before** any of its
   bytes are passed on.
2. The whole-file BLAKE3 hash and length are compared with the tree manifest **after the
   last byte has been delivered**.
3. Only a returned `Ok(_)` means the file was complete and correct.

Your callback or writer therefore may already have received bytes when an error is
returned (a later segment failed, or the final hash did not match). On `Err`, **discard
everything received and treat the load as failed.** Do not publish, mmap, or execute
data from a stream that has not returned `Ok`.

At most about `CHUNK_BYTES` (16 MiB) of decoded data is held at a time, plus the largest
tensor that spans more than one block when you use `stream_safetensors`.

### Bytes to a writer

```rust
use std::io::Write;

fn copy_out(store: &cow::Store, out: &mut dyn Write) -> cow::Result<u64> {
    // Symlinks inside the tree are followed lexically.
    store.stream_tree_file("hub/models--org--model", "snapshots/rev/config.json", out)
}
```

Returns the byte count. An unknown path or a dangling link is `Error::NotFound`; a
directory is `Error::Invalid`.

### Tensor by tensor

```rust
use cow::{Error, SafetensorsTensorMeta, Store};

fn load(store: &Store) -> cow::Result<u64> {
    let tree = "hub/models--org--model";
    let shard = "snapshots/rev/model-00001-of-00002.safetensors";

    let mut staged: Vec<(String, GpuTensor)> = Vec::new();
    let total = store.stream_safetensors(tree, shard, &mut |meta: &SafetensorsTensorMeta, bytes: &[u8]| {
        // meta.name, meta.dtype ("BF16", ...), meta.shape (Vec<u64>),
        // meta.offset_in_file, meta.len == bytes.len()
        let t = gpu_upload(&meta.dtype, &meta.shape, bytes)
            .map_err(|_| Error::Invalid("device upload failed"))?;
        staged.push((meta.name.clone(), t));
        Ok(())
    })?;
    // Only now is the shard known to be complete and correct.
    commit(staged);
    Ok(total)
}
# struct GpuTensor;
# fn gpu_upload(_: &str, _: &[u64], _: &[u8]) -> Result<GpuTensor, ()> { Ok(GpuTensor) }
# fn commit(_: Vec<(String, GpuTensor)>) {}
```

`gpu_upload` stands for whatever copies a host slice to device memory in your runtime.
The slice is valid **only during the callback**; copy it, or complete the transfer,
before returning. Returning `Err` from the callback stops the stream and is returned to
the caller.

Rules of `stream_safetensors`:

- `on_tensor` is called once per tensor, in **file offset order** (not header or name
  order).
- Zero-length tensors are delivered with an empty slice, at their position in order.
- The header is read from the verified stream. It must be at most 100 MiB, valid JSON,
  and its tensors must tile the data region from offset 0 with no gap or overlap and end
  exactly at the end of the file; otherwise the call fails with `Error::Corrupt`.
- A stream that ends before all tensors were delivered, or has trailing bytes, is
  `Error::Corrupt`.
- Dtype names are passed through exactly as written in the header.

If your runtime needs random access to tensors, keep the data you need from the
callback (it is a copy you own once you copy the slice), or extract the shard to disk
with `extract_tree` and map it.

### Header only

```rust
let tensors = store.safetensors_header("hub/models--org--model", "snapshots/rev/model.safetensors")?;
for t in &tensors {
    println!("{} {} {:?} @{} +{}", t.name, t.dtype, t.shape, t.offset_in_file, t.len);
}
# Ok::<(), cow::Error>(())
```

Decodes only as far as the end of the header (every segment decoded is verified against
its manifest hash; the whole-file hash is not checked) and returns the tensor table in
file offset order. Use it to discover names, dtypes and sizes, to plan allocations or to
decide which shards hold which tensors.

## In-memory archive

`cow::Archive` is a self-contained in-memory container with the same segment pipeline
and no directory: `add`, `add_path`, `names`, `stats` (original, unique, encoded sizes),
`restore`, `to_bytes` / `try_to_bytes`, `from_bytes`. It is used by the `ledger` example
to compute size accounting without a store.

## Lower-level modules

- `cow::planes`: reversible byte-plane transforms (`split`, `join`, `split_f32_exp`).
- `cow::rans`: the four-lane static-table rANS coder (`encode`, `decode`).
- `cow::ctx`: context-modelled BF16 coding.
- `cow::safetensors`: segmenting (`segments`, `chunked`).
- `cow::derive`: primitives for predicting one quantized tensor from a higher-precision
  parent and recording only the differences. A building block; the store does not apply
  it automatically.

These are public for tooling and tests. Applications should use `Store`.
