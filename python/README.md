# cow-vllm

vLLM plugin adding the `cow` load format. Safetensors shards stream from a COW
store (`cowctl <store> tree-cat`) through a reusable host staging buffer
straight into GPU memory, with no extracted shard files on disk.

## Install

    pip install ./python

This registers the `vllm.general_plugins` entry point `cow = cow_vllm:register`,
so every vLLM process loads the plugin automatically.

### Without pip

Generate the package metadata that vLLM's entry-point discovery reads, then put
the package directory on `PYTHONPATH`:

    python3 python/tools/make_dist_info.py python/

    # e.g. in a container, without rebuilding the image
    -v $PWD/python:/opt/cow-vllm:ro -e PYTHONPATH=/opt/cow-vllm

`make_dist_info.py <out_dir>` writes `cow_vllm-<version>.dist-info/` (METADATA,
entry_points.txt, RECORD) into `<out_dir>`; the version comes from
`pyproject.toml`. `importlib.metadata` finds the entry point once `<out_dir>`
is on `sys.path`.

## Run

    vllm serve <model-path> --load-format cow \
      --model-loader-extra-config '{"store": "/path/to/store", "tree": "hub/models--org--name", "cowctl": "/path/to/cowctl"}'

Extra-config keys:

- `store` (required): path of the COW store.
- `tree` (optional): tree name inside the store. When absent it is derived from
  the model reference of each model the engine builds: a repo id `org/name`
  maps to `hub/models--org--name` (`name` alone to `hub/models--name`), and a
  local path containing a `models--<x>` component maps to `hub/models--<x>`.
  Any other model reference aborts the load. Derivation lets one extra config
  serve multi-model engines such as speculative decoding, whose draft model is
  loaded through the same loader. An explicit `tree` overrides derivation. A
  tree name must match `[A-Za-z0-9._/-]+`.
- `cowctl` (optional): path of the `cowctl` binary; defaults to the one on
  `PATH`. Build it with `cargo build --release -p cow --bin cowctl`.

`config.json` and tokenizer files must exist as real files at the model path;
only the `*.safetensors` shards stream from the store. The store, tree and
`cowctl` binary must be reachable from the process running vLLM.

## Environment

- `COW_VLLM_PIN=1` pins the host staging buffer; the default is pageable
  memory.

## Fail-closed behavior

A shard whose stream fails, is truncated, has trailing bytes, or whose final
hash check fails aborts the load; nothing partial is accepted. An unresolvable
tree or an invalid tree name also aborts.

## Compatibility

Tested against vLLM 0.27.1 and 0.33.0. On 0.33.0 a model's
`is_unused_checkpoint_weight(name)` is honored: flagged tensors are read from
the stream and validated with the rest of the shard, but never copied to the
GPU or yielded to the model.

## Tests

    python3 -I -m unittest discover -s python/tests

The CPU tests use synthetic safetensors data only; tests that need `torch` are
skipped when it is not installed.
