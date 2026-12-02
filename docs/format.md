# Store format

This document describes what a COW store contains on disk and what each piece
guarantees. It describes the format written by the current release; the Rust API
and `cowctl` are the supported way to read and write it.

## Layout

A store is a directory with two subdirectories, created on first open:

```
$STORE/
  blobs/       one file per distinct coded segment
  manifests/   one JSON file per stored file or tree
```

### Blobs

`blobs/<segment-hash>-<dtype>` holds one coded byte range.

- `<segment-hash>` is the lowercase hex BLAKE3 hash of the **raw** (uncompressed)
  bytes of the segment.
- `<dtype>` is the segment's tensor dtype as written in the safetensors header
  (`BF16`, `F32`, `F8_E4M3`, ...), with any character other than ASCII letters, digits
  and `_` replaced by `_`, or `raw` for segments that are not a tensor (headers,
  padding, non-safetensors files).

Because the dtype is part of the name, identical bytes stored under two dtypes are two
blobs. Identical bytes under the same dtype are one blob, no matter how many files or
trees refer to them. That is the deduplication.

A blob is self-describing and checksummed:

- magic `COWB` and a format version byte (currently 2);
- whether the segment is typed, the dtype name, and the raw length;
- a table of planes, each with a kind and a length;
- the plane bytes;
- a trailing 32-byte BLAKE3 checksum over the blob contents.

Plane kinds are: stored (the plane's bytes as they are), rANS-coded, and a
context-coded BF16 stream (one stream for the whole tensor, prefixed with the row
length). A flag on stored and rANS planes marks the F32 exponent split. Blobs written
by older releases without the magic header remain readable. A blob with an unknown
version, an unknown plane kind, a malformed flag byte, a truncated body or a wrong
checksum is rejected as corrupt.

How planes are produced:

| Dtype | Planes |
|---|---|
| BF16 | exponent plane, and sign plus mantissa plane; with a known row length, one context-coded stream |
| F16, I16, U16 | one plane per byte position |
| F32, I32, U32 | one plane per byte position, or the exponent split for F32 (exponent, sign plus top mantissa bits, middle mantissa byte, low mantissa byte) |
| F64, I64, U64 | one plane per byte position |
| single-byte dtypes (FP8, packed FP4, U8, ...) and untyped data | one plane |

Data whose length is not a multiple of the element width is stored as one plane.

### Manifests

`manifests/<name-hash>.json`, where `<name-hash>` is the BLAKE3 hash of the stored
name. Two kinds exist.

**File manifest.** Records one stored file:

```json
{
  "format": 2,
  "name": "my-models/model.safetensors",
  "len": 123456789,
  "blake3": "<whole-file hash>",
  "segments": [
    {"hash": "<segment hash>", "dtype": null, "len": 1234},
    {"hash": "<segment hash>", "dtype": "BF16", "len": 16777216}
  ],
  "manifest_blake3": "<hash of this document without this field>"
}
```

`segments` lists consecutive byte ranges that cover the file exactly once, in file
order; `dtype` is `null` for untyped ranges. Restoring a file means decoding each
segment's blob in order, checking the decoded bytes against the segment hash, and
checking the concatenation against `len` and `blake3`.

**Tree manifest.** Records a directory tree stored with `tree-ingest`. It is stored
under the key `tree:<tree name>` and has `"kind": "tree"` and an `entries` list. Each
entry has:

| Field | Meaning |
|---|---|
| `path` | path relative to the tree root; no empty, `.` or `..` components, never absolute |
| `kind` | `file`, `symlink` or `dir` |
| `mode` | permission bits (at most `0o7777`) |
| `len` | size in bytes (files) |
| `blake3` | whole-file hash (files) |
| `target` | verbatim link target (symlinks) |

Each regular file in the tree is also stored as an ordinary file manifest under the
name `<tree name>/<relative path>`. Entries are validated when a tree is loaded: paths
must be unique, every entry's parent must be a listed directory, symlink targets must
be relative and stay inside the tree, and file hashes must be well formed. A tree
cannot contain a top-level file named `.cow-tree.json`.

Symlinks are stored, not followed. Reading a path (`tree-cat`, `stream_tree_file`)
resolves symlinks lexically inside the tree, so a Hugging Face style cache whose
snapshot files are links to hash-named blob files works without special handling.

### Manifest integrity

A format 2 manifest carries `manifest_blake3`, the hash of its own JSON body without
that field. A mismatch is reported as a corrupt manifest checksum. A manifest with a
`format` value other than 2 is rejected; a manifest with no `format` field (the
original layout) is still read.

## Chunking

A tensor larger than the chunk size is split into consecutive segments so that no
single blob needs more than the chunk size of working memory to encode or decode.

- The default chunk size is 16 MiB (`cow::CHUNK_BYTES`); `IngestOpts::chunk_bytes`
  changes it for one ingest.
- Boundaries fall on element boundaries and, for tensors of rank two or more, on row
  boundaries (a chunk holds at least one row). Untyped data is cut anywhere.
- Every chunk keeps the tensor's dtype, so identical chunks of different tensors
  deduplicate.
- The chunk size is not part of the format: manifests list whatever segments were
  written, so stores written with different chunk sizes read identically.

## Hashes

- All hashes are BLAKE3, written as 64 lowercase hex characters.
- **Segment hash**: raw bytes of the segment. Names the blob and is checked after decode.
- **Whole-file hash**: the entire file. Checked after every extract and at the end of
  every stream.
- **Manifest hash**: the manifest body, see above.
- **Blob checksum**: the trailing 32 bytes of each blob.

## Extraction records

Extracting writes a record next to the files it created, so later commands can tell
what changed.

### `.cow-tree.json` (trees)

Written at the top of a tree extracted with `tree-extract` / `Store::extract_tree`.

```json
{
  "format": 1,
  "name": "my-models",
  "recorded_ns": 1700000000000000000,
  "partial": true,
  "entries": [
    {"path": "...", "kind": "file", "mode": 420, "len": 0, "blake3": "...",
     "mtime_ns": 0, "size": 0, "state": "clean"}
  ]
}
```

- `entries` has the tree manifest's fields plus `mtime_ns`, `size` and `state`
  (`clean`, `modified` or `repacked`) per entry.
- `partial` is present and `true` when the extraction skipped files with
  `--exclude-suffix` / `ExtractOpts::exclude_suffixes`. The directories of the whole
  tree are still created, and the record lists only what was written. A partial tree
  can be released (only the recorded paths are removed) and read, but it **cannot be
  repacked**, because the missing files would look like deletions.
- A file whose size and modification time match the record, and whose modification
  time is not within two seconds of the record time, is trusted as unchanged without
  hashing; otherwise its content is hashed. `tree-repack` has a paranoid mode in the
  library (`repack_tree_with(dest, true)`) that always hashes.
- A record with a `format` other than 1 is rejected.

### `.cow-extract.json` (single files)

Written in the destination directory by `Store::extract` / `cowctl file-extract`. It
lists each extracted file with its stored name, length, hash, size, modification time
and `state`. It is used by `repack`, `extract_status` and `release` for single files.

## Atomicity

- Blobs and manifests are written to a unique temporary file in the same directory,
  fsynced, renamed into place, and the directory is fsynced. Temporary files end in
  `.tmp` and are ignored by readers and by `stats`.
- Re-ingesting repairs a blob that is missing or whose size does not match what its
  header implies.
- Tree and file extraction build into a temporary sibling and rename it into place
  after every file hash matches.

## Versioning and compatibility

What the code guarantees today:

- Every versioned structure carries its version: blobs (`COWB` plus a version byte),
  manifests (`format`), tree records and file records (`format`).
- Readers are strict. An unknown blob version, manifest format or record format is an
  error; nothing is guessed.
- The current release reads the layouts it has written before: blobs without the magic
  header and manifests without a `format` field.
- Writers always produce the current version (blob version 2, manifest format 2, record
  format 1).

There is no stronger promise than this. A future release may add new versions; it
will read the ones listed above, and a store written by a newer release may be
rejected by an older one rather than misread. Treat the store directory as opaque and
use `cowctl` or the library, not the JSON files, to read it. Keep the original files
until a store has been verified and you have a backup you trust.
