# Benchmarks

COW is lossless, so the only quantity worth reporting is how many bytes the store
needs. Everything here is **space saved** (`1 - stored / original`), measured on real
weight files, never on synthetic data presented as real. Results depend on content;
treat the numbers as indications by dtype, not guarantees.

## Method

- Every file was ingested, then restored (or streamed) and compared **byte for byte**
  with the original. A number is reported only for runs where all files matched.
- "Stored" is the total size of the files under `blobs/` in the store after the run
  (`Store::stats().stored`), so it includes deduplication across all ingested files.
  Manifests are not counted.
- "Original" is the sum of the sizes of the ingested files.
- Hardware and model identities are deliberately left out. Ratios are properties of the
  data, not of the machine; speeds are not reported here.

## Results by dtype

| Content | Space saved | Notes |
|---|---|---|
| BF16 weights | about 34% | the remaining ~66% is close to the entropy floor of this format: the exponent bytes compress well, the sign and mantissa bits are close to random |
| FP8 (E4M3) weights | about 17-18% | one byte per element, so there are no separate planes to split; the saving comes from the skew in the byte values |
| F32 checkpoints | about 19% | exponent bytes compress; when the low mantissa bits are full entropy they do not, which bounds the saving |
| Packed FP4 and GGUF-quantized files | about 3-5% | already dense; there is little redundancy left to remove |
| Identical tensors across files | the whole tensor | exact deduplication stores a shared tensor once |

### What drives the numbers

- **Dtype structure.** The coder splits multi-byte elements into byte planes and codes
  each plane with its own statistics. Fields that are skewed (exponents, scales) shrink;
  fields that are uniform noise (low mantissa bits) do not. Formats that are already
  quantized and packed have little skew.
- **Shared tensors.** Fine-tunes and variants that start from the same base often leave
  most tensors untouched. Those tensors have identical bytes and are stored once, so a
  family of near relatives costs much less than the sum of its members. Tensors that
  were changed, even slightly, no longer match exactly and are coded on their own.
- **Chunking.** Large tensors are cut into row-aligned chunks (16 MiB by default), so
  a partial overlap between two tensors can still deduplicate at chunk level when whole
  chunks are identical.
- **File types.** Non-tensor files (config, tokenizer, text) are small and compress
  like ordinary data; a GGUF file is stored as a single segment.

### A mixed collection

In one measured case, a collection of several hundred GB of mixed models and
precisions, in which many models share tensors, was stored in about 29% less space
overall than the originals. That figure combines the per-dtype coding gains above with
exact deduplication of shared tensors. A collection with few shared tensors will land
nearer the per-dtype numbers; one with many near-identical checkpoints will save more.

## Reproducing

The `cow` crate ships examples. Build them in release mode and run them on your own
files; none of them modifies its inputs.

Ingest every `.safetensors` under a directory into a store, verifying each file decodes
bit-exact right after it is stored, and print the totals:

```bash
cargo run --release -p cow --example compress_models -- /path/to/models /path/to/store
# ... ok <name> original=<bytes> added=<bytes>
# files <n> original <GB> stored <GB> saved <pct>%
```

Print the size ledger of specific files (original, after dedup, after coding) and
verify each restores exactly, using the in-memory archive and no store:

```bash
cargo run --release -p cow --example ledger -- /path/to/a.safetensors /path/to/b.safetensors
```

Measure ingest, extract and unchanged-repack throughput of one file:

```bash
cargo run --release -p cow --example bench_lifecycle -- /path/to/file.safetensors /path/to/store /path/to/outdir
```

Measure the entropy coder alone on a built-in synthetic stream (no arguments):

```bash
cargo run --release -p cow --example bench_rans
```

To measure with `cowctl` instead, ingest a tree and compare sizes:

```bash
cowctl /path/to/store tree-ingest models /path/to/models   # prints bytes added
du -sb /path/to/models /path/to/store/blobs
```

Then check a file end to end:

```bash
cowctl /path/to/store tree-cat models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors
```

Keep the store on the same kind of disk you will use in production if you also want to
look at timing, and run timing measurements with nothing else compiling or writing to
the disk.
