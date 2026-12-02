"""vLLM model loader that streams safetensors shards out of a COW store."""

import copy
import os
import subprocess
import time

import torch
from vllm.model_executor.model_loader import register_model_loader
from vllm.model_executor.model_loader.base_loader import BaseModelLoader
from vllm.model_executor.model_loader.default_loader import DefaultModelLoader

from .stream import iter_safetensors_stream
from .tree import derive_tree, validate_tree

LOAD_FORMAT = "cow"


def list_tree(cowctl, store, tree):
    """Return [(relpath, length)] for every file entry of a stored tree."""
    out = subprocess.run(
        [cowctl, store, "tree-ls", tree],
        stdout=subprocess.PIPE,
        check=False,
    )
    if out.returncode != 0:
        raise RuntimeError(f"cowctl tree-ls {tree!r} exited with {out.returncode}")
    files = []
    for line in out.stdout.decode("utf-8").splitlines():
        parts = line.split("\t")
        if len(parts) < 2:
            continue
        files.append((parts[1], int(parts[0])))
    return files


def _snapshot_of(relpath):
    parts = relpath.split("/")
    for i, part in enumerate(parts[:-1]):
        if part == "snapshots" and i + 1 < len(parts) - 1:
            return "/".join(parts[: i + 2])
    return None


def select_shards(files, model, revision):
    """Return the sorted safetensors relpaths of the snapshot serving the model."""
    shards = {}
    for relpath, _ in files:
        if not relpath.endswith(".safetensors"):
            continue
        snap = _snapshot_of(relpath)
        if snap is not None:
            shards.setdefault(snap, []).append(relpath)
    if not shards:
        raise RuntimeError("tree holds no safetensors shards under a snapshot")
    chosen = None
    if len(shards) == 1:
        chosen = next(iter(shards))
    else:
        hints = [h for h in (revision, model) if h]
        for hint in hints:
            matches = [s for s in shards if f"snapshots/{hint}" in s or s in str(hint)]
            if len(matches) == 1:
                chosen = matches[0]
                break
        if chosen is None:
            raise RuntimeError(
                f"ambiguous snapshots {sorted(shards)}; set the model revision"
            )
    return sorted(shards[chosen])


def _host_alloc(nbytes):
    """Return the uint8 host staging buffer: pageable by default, pinned when COW_VLLM_PIN=1."""
    return torch.empty(nbytes, dtype=torch.uint8, pin_memory=os.environ.get("COW_VLLM_PIN") == "1")


def _device_copy(host):
    device = torch.device("cuda", torch.cuda.current_device())
    out = host.to(device, non_blocking=True)
    torch.cuda.current_stream(device).synchronize()
    return out


def stream_shard(cowctl, store, tree, relpath, should_skip=None):
    """Yield (name, gpu_tensor) for one shard, omitting tensors should_skip flags.

    Raises if the stream fails.
    """
    proc = subprocess.Popen(
        [cowctl, store, "tree-cat", tree, relpath],
        stdout=subprocess.PIPE,
        bufsize=0,
    )
    try:
        try:
            yield from iter_safetensors_stream(
                proc.stdout, _device_copy, _host_alloc, should_skip
            )
        except Exception as err:
            proc.kill()
            code = proc.wait()
            raise RuntimeError(
                f"shard {relpath!r} failed (cowctl exit {code}): {err}"
            ) from err
        code = proc.wait()
        if code != 0:
            raise RuntimeError(f"shard {relpath!r}: cowctl exited with {code}")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        proc.stdout.close()


@register_model_loader(LOAD_FORMAT)
class CowModelLoader(DefaultModelLoader):
    """Loads safetensors weights directly from a COW store tree into the GPU."""

    def __init__(self, load_config):
        extra = dict(load_config.model_loader_extra_config or {})
        stripped = copy.copy(load_config)
        stripped.model_loader_extra_config = {}
        super().__init__(stripped)
        self.load_config = load_config
        self.cow_store = extra.get("store")
        self.cow_tree = validate_tree(extra["tree"]) if extra.get("tree") else None
        self.cow_ctl = extra.get("cowctl", "cowctl")
        if not self.cow_store:
            raise ValueError("cow loader requires 'store' in model_loader_extra_config")

    def download_model(self, model_config):
        return None

    def get_all_weights(self, model_config, model):
        if self.counter_before_loading_weights == 0.0:
            self.counter_before_loading_weights = time.perf_counter()
        tree = self.cow_tree or derive_tree(model_config.model)
        should_skip = getattr(model, "is_unused_checkpoint_weight", None)
        if not callable(should_skip):
            should_skip = None
        files = list_tree(self.cow_ctl, self.cow_store, tree)
        shards = select_shards(files, model_config.model, model_config.revision)
        for relpath in shards:
            yield from stream_shard(
                self.cow_ctl, self.cow_store, tree, relpath, should_skip
            )
        secondary = getattr(model, "secondary_weights", None) or []
        for source in secondary:
            yield from self._get_weights_iterator(source)


__all__ = ["CowModelLoader", "BaseModelLoader"]
