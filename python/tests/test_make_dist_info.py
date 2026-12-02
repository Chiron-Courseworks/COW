import importlib.util
import os
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parent.parent / "tools" / "make_dist_info.py"
spec = importlib.util.spec_from_file_location("make_dist_info", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


class MakeDistInfoTests(unittest.TestCase):
    def test_writes_dist_info(self):
        version = tool.load_project()["version"]
        with tempfile.TemporaryDirectory() as out:
            info = tool.write_dist_info(out)
            self.assertEqual(info.name, f"cow_vllm-{version}.dist-info")
            self.assertEqual(
                sorted(os.listdir(info)), ["METADATA", "RECORD", "entry_points.txt"]
            )
            metadata = (info / "METADATA").read_text()
            self.assertIn("Name: cow-vllm", metadata)
            self.assertIn(f"Version: {version}", metadata)
            entry_points = (info / "entry_points.txt").read_text()
            self.assertIn("[vllm.general_plugins]", entry_points)
            self.assertIn("cow = cow_vllm:register", entry_points)
            record = (info / "RECORD").read_text().splitlines()
            self.assertEqual(len(record), 3)
            self.assertTrue(record[-1].endswith("RECORD,,"))

    def test_record_digest_matches_content(self):
        with tempfile.TemporaryDirectory() as out:
            info = tool.write_dist_info(out)
            row = next(
                r
                for r in (info / "RECORD").read_text().splitlines()
                if r.startswith(f"{info.name}/METADATA,")
            )
            data = (info / "METADATA").read_bytes()
            self.assertEqual(row, tool.record_line(f"{info.name}/METADATA", data))

    def test_usage_error(self):
        self.assertEqual(tool.main(["make_dist_info.py"]), 2)


if __name__ == "__main__":
    unittest.main()
