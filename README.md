<div align="center">
<pre>
 ██████╗ ██████╗ ██╗    ██╗
██╔════╝██╔═══██╗██║    ██║
██║     ██║   ██║██║ █╗ ██║
██║     ██║   ██║██║███╗██║
╚██████╗╚██████╔╝╚███╔███╔╝
 ╚═════╝ ╚═════╝  ╚══╝╚══╝ 
</pre>
</div>

<div align="center">

*Compressed Open Weights: store model weights losslessly, restore the exact bytes, or stream them straight to the GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Quick start](#quick-start)** • **[Install](#install)** • **[CLI](#command-line)** • **[Library](#library)** • **[Direct to GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Contributing](#contributing)** • **[License](#license)**

**English** • [简体中文](docs/i18n/README.zh-CN.md) • [हिन्दी](docs/i18n/README.hi.md) • [العربية](docs/i18n/README.ar.md) • [বাংলা](docs/i18n/README.bn.md) • [日本語](docs/i18n/README.ja.md) • [한국어](docs/i18n/README.ko.md) • [Español (España)](docs/i18n/README.es.md) • [Español (Latinoamérica)](docs/i18n/README.es-419.md) • [Português (Brasil)](docs/i18n/README.pt-BR.md) • [Português (Portugal)](docs/i18n/README.pt-PT.md) • [Français](docs/i18n/README.fr.md) • [Deutsch](docs/i18n/README.de.md) • [Italiano](docs/i18n/README.it.md) • [Nederlands](docs/i18n/README.nl.md) • [Polski](docs/i18n/README.pl.md) • [Български](docs/i18n/README.bg.md) • [Hrvatski](docs/i18n/README.hr.md) • [Čeština](docs/i18n/README.cs.md) • [Dansk](docs/i18n/README.da.md) • [Eesti](docs/i18n/README.et.md) • [Suomi](docs/i18n/README.fi.md) • [Ελληνικά](docs/i18n/README.el.md) • [Magyar](docs/i18n/README.hu.md) • [Gaeilge](docs/i18n/README.ga.md) • [Latviešu](docs/i18n/README.lv.md) • [Lietuvių](docs/i18n/README.lt.md) • [Malti](docs/i18n/README.mt.md) • [Română](docs/i18n/README.ro.md) • [Slovenčina](docs/i18n/README.sk.md) • [Slovenščina](docs/i18n/README.sl.md) • [Svenska](docs/i18n/README.sv.md) • [Русский](docs/i18n/README.ru.md) • [Українська](docs/i18n/README.uk.md) • [Norsk bokmål](docs/i18n/README.nb.md) • [Српски](docs/i18n/README.sr.md) • [Català](docs/i18n/README.ca.md) • [Türkçe](docs/i18n/README.tr.md)

[All languages](docs/languages.md)

</div>

## Introduction

Model weight files are large, and a machine that keeps several checkpoints, fine-tunes
and quantized variants spends most of its disk on bytes that repeat or that carry
little information. COW (Compressed Open Weights) is a Rust library and a command-line
tool, `cowctl`, that stores those files in a compact content-addressed store and gives
them back **byte for byte**.

- **Lossless.** Every file restored from the store is identical to the file that went
  in. The whole-file BLAKE3 hash is recorded at ingest and checked on every restore and
  every stream.
- **Local only.** A store is a directory of plain files. COW opens no network
  connections and downloads nothing.
- **Fail closed.** A missing blob, a corrupt segment, a bad checksum or a hash mismatch is
  an error, never a silent substitution. A restore writes into a temporary file or
  directory and renames it into place only after verification.
- **No extracted copy required.** The same verified bytes can be streamed to a consumer
  (`cowctl tree-cat`, or the Rust streaming API) so an inference engine can load weights
  directly into GPU memory without first writing a decompressed copy to disk.

## Highlights

- Exact deduplication of identical tensors across files, checkpoints and models.
- Dtype-aware byte-plane splitting and entropy coding (rANS) for BF16, F16, F32 and
  other multi-byte dtypes; context-modelled coding for BF16 matrices.
- Works on any file: safetensors files are split per tensor, everything else (GGUF,
  JSON, tokenizers, text) is stored as a single segment.
- Whole directory trees, including symlinks and permissions, such as a Hugging Face
  cache layout.
- Parallel ingest and restore with a configurable memory budget.
- Extract, edit, repack and release workflow for working copies.
- Streaming API that verifies every segment before its bytes are emitted.
- A vLLM load-format plugin (`--load-format cow`) built on the streaming path.

## Quick start

```bash
# 1. Build
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingest a directory tree (a model folder, a Hugging Face cache, anything)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Inspect what is stored
cowctl "$STORE" tree-ls my-models

# 4. Stream one stored file and compare it with the original
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extract the whole tree (every file is verified before the rename into place)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Ingest only reads the source; it never modifies or removes it. Delete the originals
yourself once you are satisfied with the store, or use `tree-release` on an extracted
copy to remove it again after it has been checked against the store.

## Install

Requires a stable Rust toolchain.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

To use COW from another Rust project, depend on the `cow` crate in `crates/cow`.

The vLLM plugin is plain Python:

```bash
pip install ./python
```

See [Direct to GPU](docs/direct-to-gpu.md) for installing the plugin without pip.

## Command line

`cowctl <store-dir> <command> <args...>`

| Command | Purpose |
|---|---|
| `tree-ingest <name> <dir>` | store a directory tree |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | rebuild a tree, optionally partial |
| `tree-cat <name> <relpath>` | stream one stored file to stdout |
| `tree-ls <name>` | list files and symlinks |
| `tree-has <name>` | exit 0 when the tree is stored, 4 otherwise |
| `tree-status <dest>` | clean / modified / repacked state of an extracted tree |
| `tree-repack <dest>` | store edits made to an extracted tree |
| `tree-release <dest>` | delete an extracted tree that is safely stored |
| `file-ingest <name> <path>` | store one file |
| `file-extract <name> <dest-dir>` | restore one file |

Exit codes: 0 success, 1 error, 3 refused, 4 not stored. Full reference:
[docs/cli.md](docs/cli.md).

## Library

```rust
use cow::{ExtractOpts, Store};
use std::path::Path;

fn main() -> cow::Result<()> {
    let store = Store::open("/path/to/store")?;
    store.ingest_tree("my-models", Path::new("/path/to/models"))?;
    store.extract_tree("my-models", Path::new("/path/to/restored"), ExtractOpts::default())?;
    Ok(())
}
```

The crate also exposes single-file ingest, extract, repack and release, whole-tree
equivalents, verified streaming (`stream_tree_file`, `stream_safetensors`) and
header-only discovery (`safetensors_header`). See [docs/library.md](docs/library.md).

## Direct to GPU

An inference engine normally reads weight files from disk, which means the compressed
store has to be unpacked into a second full copy first. COW can instead stream the
verified bytes of each file in file order, one tensor at a time, into whatever uploads
them to the device. Nothing is extracted, the disk is not used twice, and cold boot
does not wait for an unpack step.

The repository ships a vLLM plugin that does this:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

The step-by-step recipe, the Rust recipe for other engines and a troubleshooting table
are in [docs/direct-to-gpu.md](docs/direct-to-gpu.md).

## How it works

1. **Segmenting.** A safetensors file is split into its header, each tensor, and any
   padding or trailing bytes. Tensors larger than 16 MiB are cut into chunks on row
   boundaries. A file that is not safetensors is one untyped segment.
2. **Exact dedup.** Each segment is hashed with BLAKE3. A segment already in the store
   (same bytes, same dtype) is not written again, across files and across trees.
3. **Plane splitting.** Multi-byte dtypes are split into byte planes so that
   low-entropy fields (BF16 and F32 exponents) are separated from noisy mantissa bits.
4. **Entropy coding.** Planes are coded with a four-lane static-table rANS coder or
   kept as stored bytes. BF16 matrices use a context model: the exponent plane is
   coded per row-scale bin and the sign and mantissa plane per exponent value.
5. **Verification.** Blobs carry a checksum, manifests carry a checksum, every decoded
   segment is compared with its recorded hash and every restored or streamed file is
   compared with its whole-file BLAKE3 hash. Details: [docs/format.md](docs/format.md).

## Benchmarks

Savings depend on the content. Typical lossless results by dtype: BF16 weights save
about 34%, FP8 (E4M3) about 17-18%, F32 checkpoints about 19%, packed FP4 and
GGUF-quantized files about 3-5%, and tensors shared between checkpoints are stored
once. A mixed collection of several hundred GB in which many models share tensors saved
about 29% overall. Method, caveats and reproduction commands:
[docs/benchmarks.md](docs/benchmarks.md).

## Safety model

- Sources are opened read-only during ingest.
- Every write to the store or to a destination goes through a temporary file that is
  fsynced and renamed into place; on failure nothing is left behind.
- Extraction refuses to write into a non-empty destination.
- Release and repack refuse to act when they cannot prove the store holds the bytes
  concerned, and say which file stopped them.
- Tree paths and symlink targets are validated; links must be relative and stay inside
  the tree, and device nodes, sockets and fifos are rejected.
- Streams are valid only if the call returns success. A consumer must discard
  everything it received when the stream reports an error.
- There is no network access and no automatic download of anything.

## Documentation

| Document | Contents |
|---|---|
| [docs/format.md](docs/format.md) | store layout, manifests, tree records, versioning |
| [docs/cli.md](docs/cli.md) | `cowctl` reference |
| [docs/library.md](docs/library.md) | Rust API |
| [docs/direct-to-gpu.md](docs/direct-to-gpu.md) | building direct-to-GPU launches |
| [docs/benchmarks.md](docs/benchmarks.md) | results and reproduction |
| [docs/languages.md](docs/languages.md) | translations |

## Contributing

Issues and pull requests are welcome. Keep changes small and focused, add tests that use
synthetic data only, and make sure `cargo fmt`, `cargo clippy` and the test suite pass.
Do not include real model weights or private data in tests, issues or pull requests.

## License

Dual-licensed under AGPL-3.0-only or a commercial license (see
[LICENSE](LICENSE) and [COMMERCIAL-LICENSE.md](COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Commercial licenses are issued through
Chiron Courseworks (https://chironcourseworks.com).
