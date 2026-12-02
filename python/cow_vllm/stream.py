"""Incremental safetensors parsing over a forward-only byte stream."""

import json
import math
import struct

import torch

MAX_HEADER_BYTES = 100 * 1024 * 1024
READ_SLICE = 64 * 1024 * 1024

DTYPES = {
    "F64": (torch.float64, 8),
    "F32": (torch.float32, 4),
    "F16": (torch.float16, 2),
    "BF16": (torch.bfloat16, 2),
    "I64": (torch.int64, 8),
    "I32": (torch.int32, 4),
    "I16": (torch.int16, 2),
    "I8": (torch.int8, 1),
    "U8": (torch.uint8, 1),
    "BOOL": (torch.bool, 1),
    "F8_E4M3": (torch.float8_e4m3fn, 1),
    "F8_E5M2": (torch.float8_e5m2, 1),
}


class StreamError(RuntimeError):
    """Raised when a safetensors stream is malformed or ends incorrectly."""


def _read_exact(fileobj, n):
    """Return exactly n bytes from fileobj or raise StreamError."""
    chunks = []
    remaining = n
    while remaining:
        chunk = fileobj.read(remaining)
        if not chunk:
            raise StreamError(f"stream ended {remaining} bytes short of {n}")
        chunks.append(chunk)
        remaining -= len(chunk)
    return b"".join(chunks)


def _read_into(fileobj, view, n):
    """Fill the first n bytes of the writable memoryview from fileobj."""
    got = 0
    while got < n:
        step = min(READ_SLICE, n - got)
        count = fileobj.readinto(view[got:got + step])
        if not count:
            raise StreamError(f"stream ended {n - got} bytes short of a tensor")
        got += count


def parse_header(fileobj):
    """Read the header; return (tensor entries in offset order, data length)."""
    (header_len,) = struct.unpack("<Q", _read_exact(fileobj, 8))
    if header_len > MAX_HEADER_BYTES:
        raise StreamError(f"header length {header_len} exceeds limit")
    try:
        header = json.loads(_read_exact(fileobj, header_len))
    except ValueError as err:
        raise StreamError(f"header is not valid JSON: {err}") from err
    if not isinstance(header, dict):
        raise StreamError("header is not a JSON object")
    entries = []
    for name, info in header.items():
        if name == "__metadata__":
            continue
        try:
            dtype_name = info["dtype"]
            shape = [int(d) for d in info["shape"]]
            begin, end = (int(v) for v in info["data_offsets"])
        except (KeyError, TypeError, ValueError) as err:
            raise StreamError(f"tensor {name!r} has a malformed entry") from err
        if dtype_name not in DTYPES:
            raise StreamError(f"tensor {name!r} has unsupported dtype {dtype_name!r}")
        if any(d < 0 for d in shape):
            raise StreamError(f"tensor {name!r} has a negative dimension")
        dtype, size = DTYPES[dtype_name]
        if begin < 0 or end < begin:
            raise StreamError(f"tensor {name!r} has invalid offsets {begin}..{end}")
        if end - begin != math.prod(shape) * size:
            raise StreamError(f"tensor {name!r} byte length disagrees with its shape")
        entries.append((begin, end, name, dtype, shape))
    entries.sort(key=lambda e: (e[0], e[1], e[2]))
    cursor = 0
    for begin, end, name, _, _ in entries:
        if begin != cursor:
            raise StreamError(
                f"tensor {name!r} starts at {begin}, expected {cursor} (gap or overlap)"
            )
        cursor = end
    return entries, cursor


def _default_alloc(nbytes):
    return torch.empty(nbytes, dtype=torch.uint8)


def _discard(fileobj, n):
    """Consume and drop exactly n bytes from fileobj in bounded slices."""
    remaining = n
    while remaining:
        chunk = fileobj.read(min(READ_SLICE, remaining))
        if not chunk:
            raise StreamError(f"stream ended {remaining} bytes short of a tensor")
        remaining -= len(chunk)


def iter_safetensors_stream(fileobj, device_copy, alloc=None, should_skip=None):
    """Yield (name, tensor) for each tensor in a safetensors stream, in file order.

    device_copy receives a typed, shaped host tensor that aliases a reusable
    buffer and must return an independent tensor, completing any transfer
    before returning. alloc(nbytes) returns the uint8 host buffer. After the
    last tensor the stream must be at end of file, otherwise StreamError is
    raised. When should_skip(name) is true the tensor's bytes are consumed
    and validated as part of the stream but never copied or yielded.
    """
    entries, total = parse_header(fileobj)
    skip = {
        name for _, _, name, _, _ in entries if should_skip is not None and should_skip(name)
    }
    largest = max(
        (end - begin for begin, end, name, _, _ in entries if name not in skip),
        default=0,
    )
    buf = (alloc or _default_alloc)(largest) if largest else None
    view = memoryview(buf.numpy()) if buf is not None else None
    for begin, end, name, dtype, shape in entries:
        nbytes = end - begin
        if name in skip:
            _discard(fileobj, nbytes)
            continue
        if nbytes == 0:
            yield name, device_copy(torch.empty(shape, dtype=dtype))
            continue
        _read_into(fileobj, view, nbytes)
        host = buf[:nbytes].view(dtype).reshape(shape)
        yield name, device_copy(host)
    if fileobj.read(1):
        raise StreamError(f"trailing bytes after {total} bytes of tensor data")
