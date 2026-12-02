# Building direct-to-GPU launches

This guide shows how to start an inference engine so that model weights go from the COW
store straight into GPU memory, with no extracted copy of the weight files on disk.
It covers the vLLM plugin shipped in this repository (`python/cow_vllm`), the Rust
streaming API for building your own loader, and how to check the result.

Contents: [Why](#1-why) - [How it works](#2-how-it-works) - [vLLM recipe](#3-vllm-recipe) -
[Rust engine recipe](#4-rust-engine-recipe) - [Writing a loader for another runtime](#5-writing-a-loader-for-another-runtime) -
[Verifying a setup](#6-verifying-a-direct-load-setup) - [Troubleshooting](#7-troubleshooting)

## 1. Why

- **No extracted copy.** The weights exist on disk once, compressed, in the store. You
  do not need room for a second, full-size copy, and you do not spend time writing it.
- **No double load.** The usual path is store to disk, then disk to host memory, then
  to the device. Streaming goes from the decoder to a small host staging buffer to the
  device.
- **Faster cold boot.** There is no unpack step to wait for before the engine starts
  reading weights. Decoding overlaps with the upload.
- **Disk freed.** Once the store holds a model you can keep only the small metadata
  files extracted (configuration, tokenizer) and release everything else.

## 2. How it works

`cowctl <store> tree-cat <tree> <relpath>` (and the library functions
`Store::stream_tree_file` and `Store::stream_safetensors`) decode a stored file and
emit its **original bytes in file order**.

- Segments are decoded in small parallel groups (about 16 MiB of decoded data at a
  time) and emitted in order.
- **Each segment's hash is checked before any of its bytes are emitted.**
- **The whole-file BLAKE3 hash is checked after the last byte.** `cowctl` then exits 0;
  on any failure it exits non-zero (1 error, 3 refused, 4 not stored) and the bytes
  already written must be considered invalid.
- Only one tensor is staged at a time. The consumer reads a tensor into a reusable host
  buffer, copies it to the device, and moves on. The buffer is as large as the largest
  tensor in the shard, not as large as the shard.

> **The consumer's obligation.** Because the final check happens after the bytes, a
> consumer cannot know a shard is good until the stream ends successfully. Treat any
> error, early end of stream, trailing byte or non-zero exit as an invalid shard: abort
> the boot, free what was uploaded, and do not serve from it.

The vLLM plugin does this for every shard and aborts the engine load on any failure.

## 3. vLLM recipe

Supported vLLM versions: **0.27.1** and **0.33.0**. On 0.33.0 the plugin also honors a
model's `is_unused_checkpoint_weight(name)`: tensors the model flags are read from the
stream and checked along with the rest of the shard, but never copied to the GPU or
handed to the model, so weights the model does not use cost no device memory.

### Step 1: build or install `cowctl`

```bash
cargo build --release                # target/release/cowctl
# or
cargo install --path crates/cow --bin cowctl
```

`cowctl` is invoked inside the engine's environment, so it must run there. If the
engine runs in a container whose C library or CPU architecture differs from the host,
build `cowctl` for that environment (for example inside the same image, or with a
matching target) and mount that binary.

### Step 2: ingest a model tree

The plugin looks for safetensors shards under a `snapshots/<revision>/` directory of the
stored tree, which is the layout of a Hugging Face cache entry (`blobs/`, `refs/`,
`snapshots/<revision>/`, where snapshot files are usually symlinks to blobs). Ingest the
`models--<org>--<name>` directory and name the tree the way the plugin derives it:

```bash
export STORE=/path/to/store
cowctl $STORE tree-ingest hub/models--org--model /path/to/hub/models--org--model
cowctl $STORE tree-has    hub/models--org--model        # exit 0 when stored
```

Naming scheme (from `python/cow_vllm/tree.py`, `derive_tree`):

| Model reference given to the engine | Derived tree name |
|---|---|
| `org/name` | `hub/models--org--name` |
| `name` | `hub/models--name` |
| a path with a `models--<x>` component | `hub/models--<x>` (first such component) |
| anything else | no derivation; the load aborts unless you pass `tree` explicitly |

A tree name must match `[A-Za-z0-9._/-]+` and cannot be absolute or contain `.` or `..`
components. Symlinks inside the tree are stored as symlinks and followed lexically when a
shard is read. If the tree holds several snapshots, the plugin picks the one that matches
the model's revision or reference and aborts as ambiguous otherwise; set the model
revision in that case.

### Step 3: extract metadata only

vLLM still reads `config.json`, tokenizer files and the like as ordinary files. Extract
everything except the weight shards:

```bash
cowctl $STORE tree-extract hub/models--org--model /path/to/hub/models--org--model \
  --exclude-suffix .safetensors
```

`--exclude-suffix .safetensors` skips the shard symlinks and the blob files they point
to, and keeps the directory structure, so `snapshots/<revision>/config.json` and friends
exist as real files while the shards stay in the store. The destination must be absent
or an empty directory. If you also have sharded-index files (`*.safetensors.index.json`)
they end in `.json` and are extracted. The extraction is marked partial: it can be
released but not repacked.

### Step 4: install the plugin

With pip:

```bash
pip install ./python
```

Without pip (for example to avoid rebuilding an image), copy the package and generate
the metadata that lets `importlib.metadata` discover the plugin's entry point:

```bash
mkdir -p /opt/cow-vllm
cp -r python/cow_vllm /opt/cow-vllm/
python3 python/tools/make_dist_info.py /opt/cow-vllm   # writes cow_vllm-<version>.dist-info
```

The tool needs Python 3.11 or newer (it reads `pyproject.toml` with `tomllib`); the
plugin itself requires Python 3.10 or newer. Put `/opt/cow-vllm` on `PYTHONPATH` in the
engine's environment. The entry point is `vllm.general_plugins`, name `cow`, registering
the `cow` load format in every vLLM process.

### Step 5: containers

Mount three things read-only and set `PYTHONPATH`:

```bash
docker run --gpus all \
  -v /opt/cow-vllm:/opt/cow-vllm:ro -e PYTHONPATH=/opt/cow-vllm \
  -v /path/to/cow-bin:/opt/cow-bin:ro \
  -v /path/to/store:/store:ro \
  -v /path/to/hub:/models:ro \
  <vllm-image> \
  vllm serve /models/models--org--model/snapshots/<revision> \
    --load-format cow \
    --model-loader-extra-config '{"store": "/store", "cowctl": "/opt/cow-bin/cowctl"}'
```

- The store must already exist (it has `blobs/` and `manifests/`) because it is mounted
  read-only. Streaming never writes to it.
- The metadata directory (`/models` above) is the extracted tree from step 3.
- The store, the tree and `cowctl` must all be reachable at the paths you give inside the
  container.
- `COW_THREADS` set in the container environment is inherited by `cowctl`.

### Step 6: engine flags

```bash
vllm serve <model-path> --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "tree": "hub/models--org--model", "cowctl": "/path/to/cowctl"}'
```

| Key | Required | Meaning |
|---|---|---|
| `store` | yes | the COW store directory; the load fails without it |
| `tree` | no | stored tree name; when absent it is derived from the model reference (table above) |
| `cowctl` | no | path to the binary; defaults to `cowctl` on `PATH` |

The loader runs `cowctl <store> tree-ls <tree>` to find the shards of the snapshot, then
streams each shard with `cowctl <store> tree-cat <tree> <shard>`, one after another,
in sorted order.

### Derived tree per model (speculative decoding and other multi-model engines)

An engine that builds more than one model (for example a draft model for speculative
decoding) loads each through the same loader. If you omit `tree`, each model's tree is
derived from its own reference, so one extra config serves them all as long as every
model's tree is stored under its derived name. Give an explicit `tree` only when every
model should read the same tree; an explicit value overrides derivation for all of them.
Extract metadata for each model's tree (step 3) as well.

### LoRA adapters and other files

The plugin replaces how the base model's safetensors weights are read. Anything the
engine reads as ordinary files, such as LoRA adapters, must exist on disk as real files:
extract those trees fully (no `--exclude-suffix`), or extract the adapter directory from
the store with `tree-extract` or `file-extract`. Weights the model declares as secondary
sources are read by the engine's default loader, not by the plugin.

### Multiple engines

Each engine process starts its own `cowctl` subprocesses and holds no lock on the store,
so several engines can read the same store (mounted read-only) at once. Size
`COW_THREADS` so concurrent decoders do not oversubscribe the CPU.

### The host staging buffer on shared-memory devices

The host buffer that each tensor is staged in is **pageable by default**. Pinned
(page-locked) staging memory counted against the engine's GPU memory budget on devices
where the CPU and GPU share one memory pool, so the engine had less memory for its cache
than expected. Set `COW_VLLM_PIN=1` in the engine's environment to pin the staging
buffer instead, and measure the effect on your own setup. See
[section 6](#6-verifying-a-direct-load-setup) to compare budgets.

### Failure behavior

The plugin fails closed. A shard whose stream ends early, has bytes after the last
tensor, has a malformed header (oversize, bad JSON, unsupported dtype, a gap or overlap
between tensors, a byte length that disagrees with the shape), or whose `cowctl` exits
non-zero stops the engine's load with an error that names the shard and the `cowctl`
exit code. Nothing falls back to reading files from disk. Supported tensor dtypes in the
plugin's reader are F64, F32, F16, BF16, I64, I32, I16, I8, U8, BOOL, F8_E4M3 and
F8_E5M2.

## 4. Rust engine recipe

Use `Store::stream_safetensors` with a callback that uploads each tensor. Tensors
arrive in **file offset order**, each exactly once, as a slice valid only during the
call.

```rust
use cow::{Error, SafetensorsTensorMeta, Store};

fn load_shard(store: &Store, tree: &str, shard: &str, dev: &mut Device) -> cow::Result<()> {
    // Optional: read names, dtypes, shapes and sizes without decoding the data,
    // for example to allocate device buffers up front.
    let table = store.safetensors_header(tree, shard)?;
    dev.reserve(table.iter().map(|t| t.len).sum());

    let mut uploaded = Vec::new();
    let total = store.stream_safetensors(tree, shard, &mut |m: &SafetensorsTensorMeta, bytes: &[u8]| {
        // m.name, m.dtype, m.shape, m.offset_in_file, m.len; bytes.len() == m.len
        let handle = gpu_upload(dev, &m.dtype, &m.shape, bytes)
            .map_err(|_| Error::Invalid("device upload failed"))?;
        uploaded.push((m.name.clone(), handle));
        Ok(())
    });

    match total {
        Ok(_) => {
            dev.publish(uploaded);   // only now are these tensors known to be correct
            Ok(())
        }
        Err(e) => {
            dev.free(uploaded);      // discard everything: the shard is invalid
            Err(e)                   // and abort the boot
        }
    }
}
```

`gpu_upload` is a placeholder for whatever your runtime uses to copy a host slice into
device memory (a staging copy, a device-side `memcpy`, a framework call). Complete the
copy, or take your own copy of the bytes, before the callback returns.

Points to design around:

- **Offset order.** The data is decoded and verified sequentially, so tensors come in
  the order they sit in the file, not by name. If your engine wants tensors in a
  different order, either keep a name-to-handle map as you go (the usual case, since
  uploads are independent), or buffer what you need. If it needs genuine random access
  to a whole shard, extract that shard with `extract_tree` and map the file instead.
- **Callbacks run before the whole-file check.** Treat uploaded data as provisional
  until `stream_safetensors` returns `Ok`, then publish it. On `Err`, free everything
  from that shard.
- **Zero-length tensors** are delivered with an empty slice at their position; make sure
  your uploader handles a zero-byte tensor.
- **Header-only discovery.** `safetensors_header` decodes only as far as the end of the
  header and returns the table in offset order; use it to plan allocations, to map
  tensor names to shards, or to skip shards. Its segments are verified but the
  whole-file hash is not.
- **Skipping unused tensors.** Return `Ok(())` without uploading. The bytes are still
  decoded and covered by the final check, as in the vLLM plugin.
- **Header validation is done for you.** A header larger than 100 MiB, invalid JSON, a
  gap or overlap between tensors, or a shard that ends before its last tensor produce
  `Error::Corrupt`.
- **Threads.** Decoding uses the global rayon pool; size it at startup if the engine
  shares the CPU.

## 5. Writing a loader for another runtime

A loader that reads `cowctl tree-cat` from a subprocess, or links the `cow` crate, must
honor this contract:

1. **Discover shards** with `cowctl <store> tree-ls <tree>` (lines of `<len>\t<path>`
   with an optional `\t-> <target>`), or `Store::tree_file_list`. Check the tree exists
   with `tree-has` (exit 4 if not).
2. **Read the stream forward only.** Do not seek. The first 8 bytes are the safetensors
   header length (little-endian `u64`), followed by that many bytes of JSON, then tensor
   data in offset order.
3. **Bound and validate the header.** Reject a header over 100 MiB, tensors whose byte
   length disagrees with dtype and shape, and any gap or overlap in offsets.
4. **Stage at most one tensor at a time**, sized to the largest tensor (of those you
   will keep). Read in bounded slices; do not load a whole shard into memory.
5. **Require end of stream** exactly after the last tensor: any extra byte is an error.
6. **Check the exit status** (or the library's `Ok`) after the stream ends. Non-zero, or
   a signal, invalidates the whole shard. Do not retry silently.
7. **On any error**, kill the subprocess, free every tensor from the shard, and abort the
   boot. Never serve partial weights and never fall back to unverified bytes.
8. **Treat exit codes distinctly in logs**: 4 means the tree or path is not stored,
   3 means the command refused, 1 covers corruption and I/O errors.
9. **Do not write the shard to disk.** If you must have a file (for a runtime that only
   accepts paths), use `tree-extract`, which verifies before it renames into place, and
   release it afterwards with `tree-release`.

## 6. Verifying a direct-load setup

**Byte equality.** Compare the stream to the original file:

```bash
cowctl $STORE tree-cat hub/models--org--model snapshots/<revision>/model-00001-of-00002.safetensors | b3sum
b3sum /path/to/original/model-00001-of-00002.safetensors
```

The two hashes must be identical, and the `cowctl` exit status must be 0
(`set -o pipefail` in scripts). Do this for every shard once after ingest, or run
`tree-extract` into an empty directory and compare the files.

**Same outputs.** Serve once from an extracted copy with the default loader and once from
the store with `--load-format cow`, same flags and same seed, and compare the engine's
outputs (for example greedy generations, or logits on a fixed prompt set). The weights
are bit-identical, so any difference should be at the level of floating-point
non-determinism in the engine, not of weight changes. A systematic difference is a bug;
report it.

**Memory budget.** Start the engine each way and compare the device memory it reports
available for its cache and the free memory afterwards. With the default pageable staging
buffer the direct path should leave the engine the same budget as the extracted path.
With `COW_VLLM_PIN=1` on a shared-memory device, compare again, because pinned staging
memory can reduce what the engine reports available.

**Boot time.** Measure from process start to the engine accepting requests, for each
path, with the page cache cold for both (drop caches, or use files not read recently).
Include, for the extracted path, the time to extract. Repeat a few times and compare
medians. Keep other builds and disk-heavy jobs off the machine while measuring.

## 7. Troubleshooting

| Symptom | Likely cause and fix |
|---|---|
| Engine says the load format `cow` is unknown | The plugin was not discovered. Check `PYTHONPATH` contains the plugin directory and that a `cow_vllm-*.dist-info` with `entry_points.txt` sits next to the `cow_vllm` package (run `make_dist_info.py` on that directory), or that `pip install ./python` succeeded in the engine's environment. Confirm with `python -c "import importlib.metadata as m; print(m.entry_points(group='vllm.general_plugins'))"`. |
| Plugin directory not readable in the container | Mounted files must be readable by the engine's user. Check ownership and modes; a read-only mount is fine. |
| `cow loader requires 'store' in model_loader_extra_config` | The extra config lacks `store`, or the JSON is malformed. |
| `cannot derive a cow tree from model ...; set 'tree'` | The model reference is a plain local path with no `models--<x>` component. Pass `"tree"` explicitly, or use a path or repo id that fits the naming scheme. |
| `invalid cow tree name` | The tree contains characters outside `[A-Za-z0-9._/-]` or is absolute or has `.`/`..` components. |
| `cowctl tree-ls ... exited with 4` | The tree is not stored under that name. Check with `cowctl $STORE tree-has <tree>` and the naming table in section 3. |
| `tree holds no safetensors shards under a snapshot` | The stored tree has no `snapshots/<revision>/` directory with `.safetensors` files. Ingest the cache-style `models--<org>--<name>` directory, not a bare folder of files. |
| `ambiguous snapshots ...; set the model revision` | The tree stores several snapshots and the model reference does not select one. Set the model revision. |
| `cowctl` fails to start in the container (`not found`, `GLIBC_...`, `Exec format error`) | The binary was built for a different C library or CPU architecture than the container. Build it inside the same image or for a matching target, and mount that binary. |
| `shard ... failed (cowctl exit N)` | The stream was invalid. Exit 1: corruption or I/O (the store was damaged or truncated; re-ingest the file and run `tree-cat` into `b3sum`). Exit 4: path not stored. Never ignore it. |
| `tree-repack` or `tree-release` complains about a partial extraction | Metadata-only extractions are partial. They can be released (`tree-release`) but not repacked (exit 3). Edit and re-ingest the files, or extract fully. |
| Engine fails during device initialization on first boot, before any weights are read | Check free device memory and, on a shared-memory device, whether `COW_VLLM_PIN=1` is set; unset it so the staging buffer is pageable. Then compare the memory budget as in section 6. |
| Engine cannot find `config.json` or tokenizer files | The metadata extraction (step 3) was skipped or went to a different directory than the model path. |
| Slow boot | Raise `COW_THREADS` if CPUs are idle; check that the store is on fast storage and not being read by a heavy concurrent job. |
