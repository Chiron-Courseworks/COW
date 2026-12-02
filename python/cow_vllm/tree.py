"""Store-tree name derivation and validation; imports no vllm or torch."""

import re

_TREE_RE = re.compile(r"^[A-Za-z0-9._/-]+$")
_REPO_RE = re.compile(r"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)?$")
_CACHE_PREFIX = "models--"


def validate_tree(tree):
    """Return tree unchanged when it is a safe relative store path, else raise."""
    if (
        not isinstance(tree, str)
        or not _TREE_RE.match(tree)
        or tree.startswith("/")
        or any(part in ("", ".", "..") for part in tree.split("/"))
    ):
        raise RuntimeError(f"invalid cow tree name {tree!r}")
    return tree


def derive_tree(model):
    """Return the store tree name holding the weights of a model reference.

    A HF repo id `org/name` maps to `hub/models--org--name` and `name` to
    `hub/models--name`. A path with a `models--<x>` component maps to
    `hub/models--<x>` using the first such component. Anything else raises
    RuntimeError.
    """
    if not isinstance(model, str) or not model:
        raise RuntimeError(f"cannot derive a cow tree from model {model!r}")
    parts = model.split("/")
    pathlike = model.startswith(("/", ".", "~")) or len(parts) > 2
    if pathlike:
        for part in parts:
            if part.startswith(_CACHE_PREFIX) and len(part) > len(_CACHE_PREFIX):
                return validate_tree(f"hub/{part}")
        raise RuntimeError(
            f"cannot derive a cow tree from model path {model!r}; set 'tree'"
        )
    if not _REPO_RE.match(model) or any(p in (".", "..") for p in parts):
        raise RuntimeError(f"cannot derive a cow tree from model {model!r}")
    return validate_tree(f"hub/{_CACHE_PREFIX}{'--'.join(parts)}")
