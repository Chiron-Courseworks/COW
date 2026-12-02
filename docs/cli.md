# `cowctl` reference

```
cowctl <store-dir> <command> <args...>
```

`<store-dir>` is the store directory (`$STORE` below). It is created, with its `blobs/`
and `manifests/` subdirectories, if it does not exist. Run `cowctl` with fewer than two
arguments to print a usage summary (exit code 1).

Build it with `cargo build --release` (binary at `target/release/cowctl`) or install it
with `cargo install --path crates/cow --bin cowctl`.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | error: bad or missing argument, unknown command, I/O failure, corrupt store, hash mismatch |
| 3 | refused: the command declined to proceed to protect data; the message names the file (`refused: ...` on stderr) |
| 4 | not stored: the named tree, file or extraction record does not exist (`not stored: ...` on stderr); also the "no" answer of `tree-has` |

Messages go to stderr as `error: ...`, `refused: ...` or `not stored: ...`. Summaries
of successful commands go to stdout, except `tree-cat`, whose stdout is the file.

## Environment

| Variable | Default | Effect |
|---|---|---|
| `COW_THREADS` | `12` | size of the worker thread pool used for hashing, coding and decoding (minimum 1) |
| `COW_MEMORY_BUDGET_MIB` | built-in 4096 MiB | upper bound on raw bytes decoded concurrently during `tree-extract` and `file-extract`; one segment or file larger than the budget is still processed alone |

Values that are not whole numbers are ignored.

## Tree commands

A *tree name* identifies a directory tree in the store. Any non-empty string works;
names are plain strings (for example `my-models` or `hub/models--org--model`).

### `tree-ingest <name> <dir>`

Stores every regular file under `<dir>` through the segment pipeline, plus the
directories, symlinks and permission bits. Reads the source only. Ingesting again
writes only segments not already present.

Symlinks must be relative and stay inside the tree. Sockets, devices and fifos, names
that are not UTF-8, and a top-level file called `.cow-tree.json` are rejected (exit 1).

```
$ cowctl $STORE tree-ingest hub/models--org--model /path/to/model_dir
ingested tree hub/models--org--model: 12 files, 3 symlinks, 4 dirs, 8123456789 bytes, 5421000000 added
```

### `tree-extract <name> <dest> [--exclude-suffix <suf>]...`

Rebuilds the tree at `<dest>`, which must not exist or must be an empty directory
(otherwise exit 3). The tree is written into a temporary sibling directory, every file
is checked against its recorded BLAKE3 hash, and the directory is renamed into place at
the end; on any failure nothing is left behind. A `.cow-tree.json` record is written
inside it.

`--exclude-suffix <suf>` may be repeated. Any file or symlink whose path ends with a
suffix is not written, and neither is a regular file that is reachable only through
skipped symlinks. This makes a **partial** extraction: all directories still exist,
and the record is marked partial. An unknown option is an error (exit 1).

```
$ cowctl $STORE tree-extract hub/models--org--model /path/to/dest --exclude-suffix .safetensors
extracted tree hub/models--org--model to /path/to/dest: 7 files, 1 symlinks, 4 dirs, 41000 bytes
```

The common use is to materialize configuration and tokenizer files while leaving
weight shards in the store to be streamed. See [direct-to-gpu.md](direct-to-gpu.md).

### `tree-cat <name> <relpath>`

Writes the exact bytes of one stored file to stdout, in order, without creating any
file. Symlinks inside the tree are followed lexically. An unknown tree or path exits 4;
a directory or other non-file exits 1.

**The output is valid only if the exit code is 0.** Every segment is verified before
its bytes are written, but the whole-file hash is checked after the last byte has been
sent. A consumer must therefore buffer or otherwise be able to discard what it
received and must check the exit status before trusting it.

```
$ cowctl $STORE tree-cat hub/models--org--model snapshots/abc123/model.safetensors > /dev/null; echo $?
0
```

### `tree-ls <name>`

Prints one line per file or symlink in manifest order: `<len>\t<path>`, and for a
symlink `<len>\t<path>\t-> <target>`, where `<len>` is the size of the file the link
resolves to (0 if it does not resolve to a regular file). Directories are not listed.

### `tree-has <name>`

Prints `tree <name> stored` and exits 0, or prints `tree <name> not stored` and exits 4.
Useful in scripts.

### `tree-status <dest>`

Compares an extracted tree with its record and prints
`status <dest>: <n> clean, <n> modified, <n> repacked`. Every modified file is listed on
stderr as `modified: <path>`. A file that is missing counts as modified. Exits 4 if
`<dest>` has no `.cow-tree.json`. Exit code 0 does not mean "clean"; read the counts.

### `tree-repack <dest>`

Stores edits made to an extracted tree back into the tree it came from: changed and
new files are ingested (unchanged segments are reused), deletions and new directories
and symlinks are recorded, and a new tree manifest is written only if the tree changed.
Prints
`repacked <dest>: <n> changed, <n> added, <n> deleted, <n> hashed, <bytes> bytes added`.

Refuses (exit 3, message names the destination) when the extraction is **partial**:
files that were never written would otherwise look like deletions. Exits 4 if `<dest>`
has no record.

### `tree-release <dest>`

Deletes the files, symlinks and directories that an extraction recorded under `<dest>`,
then the record. The directory `<dest>` itself is never removed. It removes nothing
unless every recorded file still present:

- is unchanged since the record, or matches the stored copy (otherwise exit 3 with
  `... has changes that are not stored; repack it first`);
- has an intact stored copy in the store: manifest and every blob present and of the
  recorded size (otherwise exit 3, `... cannot be verified in the store`);
- is covered by the stored tree manifest (otherwise exit 3, `... is not covered by the
  stored tree ...`).

Files that are already gone are skipped. Paths that are not in the record (files you
added) stay, keep their directories, and are listed on stderr as `kept: <path>`.
Prints `released <dest>: <n> unrecorded paths kept`, or `nothing to release at <dest>`
when there is no record (exit 0).

Releasing a partial extraction is allowed; it removes only what was written.

## Single-file commands

### `file-ingest <name> <path>`

Stores one file under `<name>`. Prints `ingested <name>: <bytes> bytes, <bytes> added`.

### `file-extract <name> <dest-dir>`

Restores the file stored as `<name>` into `<dest-dir>` (created if needed), using the
last `/`-separated component of `<name>` as the file name. The bytes are written to a
temporary file, hashed against the stored whole-file hash, fsynced and renamed into
place, and the file is recorded in `<dest-dir>/.cow-extract.json`. Prints
`extracted <name> to <path>: <bytes> bytes`. Unknown name: exit 4.

Single-file repack, status and release exist in the library (`Store::repack`,
`extract_status`, `release`) but not as `cowctl` commands.

## Recipes

Ingest, verify against the source, extract:

```bash
cowctl $STORE tree-ingest models /path/to/models
cowctl $STORE tree-cat models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors
cowctl $STORE tree-extract models /path/to/work
```

Edit and store back:

```bash
$EDITOR /path/to/work/config.json
cowctl $STORE tree-status  /path/to/work
cowctl $STORE tree-repack  /path/to/work
cowctl $STORE tree-release /path/to/work      # frees the disk once the store has it
```

Free the extracted copy only when it is safely stored (exit 3 tells you it is not):

```bash
cowctl $STORE tree-release /path/to/work || echo "not released: $?"
```

Limit memory and threads on a shared machine:

```bash
COW_THREADS=4 COW_MEMORY_BUDGET_MIB=2048 cowctl $STORE tree-extract models /path/to/restored
```

Metadata only, weights stay in the store:

```bash
cowctl $STORE tree-extract hub/models--org--model /path/to/model_dir --exclude-suffix .safetensors
```

## Release and repack semantics

- **Repack** adds the new version of changed files to the store, reusing every segment
  that did not change. Unchanged files cost one hash and write nothing. A changed file
  is then marked `repacked` and the store holds its current bytes.
- **Release** is the only command that deletes working files, and only when the store
  provably holds identical bytes. If you edited a file and did not repack it, release
  refuses and names it.
- Both refuse on a partial extraction (repack) or on any file they cannot prove (release),
  with exit code 3, and change nothing.
