import io
import json
import os
import struct
import sys
import unittest

try:
    import torch
    from safetensors.torch import load as st_load, save as st_save
except ImportError:
    torch = None

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

if torch is not None:
    from cow_vllm.stream import StreamError, iter_safetensors_stream
from cow_vllm.tree import derive_tree, validate_tree


def clone(host):
    return host.clone()


def run(data, should_skip=None):
    return dict(iter_safetensors_stream(io.BytesIO(data), clone, None, should_skip))


def build(entries, payload):
    header = json.dumps(entries).encode()
    return struct.pack("<Q", len(header)) + header + payload


@unittest.skipIf(torch is None, "torch/safetensors unavailable")
class StreamTests(unittest.TestCase):
    def test_round_trip_all_dtypes(self):
        g = torch.Generator().manual_seed(0)
        raw = torch.randint(0, 255, (4, 6), dtype=torch.uint8, generator=g)
        tensors = {
            "f64": torch.randn(3, 2, dtype=torch.float64, generator=g),
            "f32": torch.randn(5, generator=g),
            "f16": torch.randn(4, 3, generator=g).half(),
            "bf16": torch.randn(2, 2, generator=g).bfloat16(),
            "i64": torch.randint(-9, 9, (3,), dtype=torch.int64, generator=g),
            "i32": torch.randint(-9, 9, (3, 3), dtype=torch.int32, generator=g),
            "i16": torch.randint(-9, 9, (7,), dtype=torch.int16, generator=g),
            "i8": torch.randint(-9, 9, (5,), dtype=torch.int8, generator=g),
            "u8": raw,
            "bool": raw > 100,
            "e4m3": raw.to(torch.float32).div(64).to(torch.float8_e4m3fn),
            "e5m2": raw.to(torch.float32).div(64).to(torch.float8_e5m2),
        }
        data = st_save(tensors)
        got = run(data)
        want = st_load(data)
        self.assertEqual(set(got), set(want))
        for name, tensor in want.items():
            self.assertEqual(got[name].dtype, tensor.dtype, name)
            self.assertEqual(got[name].shape, tensor.shape, name)
            self.assertTrue(
                torch.equal(got[name].view(torch.uint8), tensor.view(torch.uint8)), name
            )

    def test_offset_order(self):
        data = st_save({"b": torch.ones(3), "a": torch.zeros(2)})
        names = [n for n, _ in iter_safetensors_stream(io.BytesIO(data), clone)]
        self.assertEqual(sorted(names), ["a", "b"])

    def test_offset_gap(self):
        entries = {"x": {"dtype": "U8", "shape": [2], "data_offsets": [1, 3]}}
        with self.assertRaises(StreamError):
            run(build(entries, b"\0\0\0"))

    def test_offset_overlap(self):
        entries = {
            "x": {"dtype": "U8", "shape": [3], "data_offsets": [0, 3]},
            "y": {"dtype": "U8", "shape": [3], "data_offsets": [2, 5]},
        }
        with self.assertRaises(StreamError):
            run(build(entries, b"\0" * 5))

    def test_size_disagrees_with_shape(self):
        entries = {"x": {"dtype": "F32", "shape": [2], "data_offsets": [0, 4]}}
        with self.assertRaises(StreamError):
            run(build(entries, b"\0" * 4))

    def test_overrun_header_length(self):
        with self.assertRaises(StreamError):
            run(struct.pack("<Q", 1000) + b"{}")

    def test_unknown_dtype(self):
        entries = {"x": {"dtype": "F4", "shape": [1], "data_offsets": [0, 1]}}
        with self.assertRaises(StreamError):
            run(build(entries, b"\0"))

    def test_truncated(self):
        data = st_save({"a": torch.randn(64), "b": torch.randn(64)})
        for cut in (len(data) - 1, len(data) - 200, 5, 20):
            with self.assertRaises(StreamError, msg=str(cut)):
                run(data[:cut])

    def test_trailing_garbage(self):
        data = st_save({"a": torch.randn(8)})
        with self.assertRaises(StreamError):
            run(data + b"x")

    def test_zero_length_tensor(self):
        data = st_save({"e": torch.empty(0, 4), "a": torch.arange(3.0)})
        got = run(data)
        self.assertEqual(tuple(got["e"].shape), (0, 4))
        self.assertTrue(torch.equal(got["a"], torch.arange(3.0)))

    def test_only_zero_length(self):
        got = run(st_save({"e": torch.empty(0)}))
        self.assertEqual(got["e"].numel(), 0)

    def test_many_small_tensors(self):
        tensors = {f"t{i}": torch.full((i % 5 + 1,), float(i)) for i in range(500)}
        got = run(st_save(tensors))
        self.assertEqual(len(got), 500)
        for name, tensor in tensors.items():
            self.assertTrue(torch.equal(got[name], tensor))

    def test_buffer_reuse_is_isolated(self):
        data = st_save({"a": torch.ones(4), "b": torch.zeros(4)})
        got = run(data)
        self.assertTrue(torch.equal(got["a"], torch.ones(4)))

    def test_should_skip_omits_and_keeps_later_tensors(self):
        tensors = {
            "a": torch.arange(4.0),
            "drop": torch.randn(300),
            "z": torch.arange(5.0) + 1,
            "drop_empty": torch.empty(0),
        }
        data = st_save(tensors)
        got = run(data, lambda n: n.startswith("drop"))
        self.assertEqual(set(got), {"a", "z"})
        self.assertTrue(torch.equal(got["a"], tensors["a"]))
        self.assertTrue(torch.equal(got["z"], tensors["z"]))

    def test_should_skip_none_unchanged(self):
        tensors = {"a": torch.ones(3), "b": torch.zeros(2)}
        self.assertEqual(set(run(st_save(tensors), None)), {"a", "b"})

    def test_should_skip_everything(self):
        got = run(st_save({"a": torch.ones(3)}), lambda n: True)
        self.assertEqual(got, {})

    def test_skipped_truncation_still_detected(self):
        data = st_save({"drop": torch.randn(64), "a": torch.randn(4)})
        with self.assertRaises(StreamError):
            run(data[:-1], lambda n: n == "drop")
        big = st_save({"drop": torch.randn(64)})
        with self.assertRaises(StreamError):
            run(big[:-8], lambda n: True)

    def test_skip_trailing_garbage_detected(self):
        data = st_save({"drop": torch.randn(8)})
        with self.assertRaises(StreamError):
            run(data + b"x", lambda n: True)


class DeriveTreeTests(unittest.TestCase):
    def test_repo_with_org(self):
        self.assertEqual(
            derive_tree("example-org/example-model-assistant"),
            "hub/models--example-org--example-model-assistant",
        )

    def test_repo_without_org(self):
        self.assertEqual(derive_tree("gpt2"), "hub/models--gpt2")

    def test_local_snapshot_path(self):
        path = "/x/hub/models--org--name/snapshots/abc123"
        self.assertEqual(derive_tree(path), "hub/models--org--name")

    def test_first_cache_component_wins(self):
        self.assertEqual(
            derive_tree("/a/models--one/b/models--two/snapshots/s"), "hub/models--one"
        )

    def test_bad_inputs(self):
        for bad in ("", None, 5, "/plain/local/dir", "a/b/c", "org/na me", "../x",
                    "org/..", "/x/models--/snapshots/s", "org//name"):
            with self.assertRaises(RuntimeError, msg=repr(bad)):
                derive_tree(bad)

    def test_validate_tree(self):
        self.assertEqual(validate_tree("hub/models--a--b"), "hub/models--a--b")
        for bad in ("", "/abs", "a/../b", "a b", "a;b", "a//b", "a\nb"):
            with self.assertRaises(RuntimeError, msg=repr(bad)):
                validate_tree(bad)


if __name__ == "__main__":
    unittest.main()
