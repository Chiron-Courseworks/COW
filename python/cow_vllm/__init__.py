"""vLLM plugin providing the "cow" load format."""

_registered = False


def register():
    """Import the loader module, which registers the "cow" load format once."""
    global _registered
    if _registered:
        return
    from . import loader  # noqa: F401

    _registered = True
