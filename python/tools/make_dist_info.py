#!/usr/bin/env python3
"""Writes a `cow_vllm-<version>.dist-info` directory without pip.

Usage: make_dist_info.py <out_dir>

The directory holds METADATA, entry_points.txt and RECORD so that
`importlib.metadata` discovers the `vllm.general_plugins` entry point when
`<out_dir>` is on `sys.path`. The version is read from `python/pyproject.toml`.
"""
import base64
import hashlib
import sys
import tomllib
from pathlib import Path

PYPROJECT = Path(__file__).resolve().parent.parent / "pyproject.toml"


def load_project(pyproject=PYPROJECT):
    """Returns the `[project]` table of the given pyproject.toml."""
    with open(pyproject, "rb") as f:
        return tomllib.load(f)["project"]


def render_metadata(project):
    """Returns the METADATA text for a project table."""
    authors = ", ".join(a["name"] for a in project.get("authors", []))
    lines = [
        "Metadata-Version: 2.1",
        f"Name: {project['name']}",
        f"Version: {project['version']}",
        f"Summary: {project.get('description', '')}",
    ]
    if authors:
        lines.append(f"Author: {authors}")
    if "license" in project:
        lines.append(f"License-Expression: {project['license']}")
    if "requires-python" in project:
        lines.append(f"Requires-Python: {project['requires-python']}")
    for classifier in project.get("classifiers", []):
        lines.append(f"Classifier: {classifier}")
    return "\n".join(lines) + "\n"


def render_entry_points(project):
    """Returns the entry_points.txt text for a project table."""
    out = []
    for group, entries in project.get("entry-points", {}).items():
        out.append(f"[{group}]")
        out.extend(f"{name} = {target}" for name, target in entries.items())
        out.append("")
    return "\n".join(out)


def record_line(relpath, data):
    """Returns one RECORD row: path, sha256 digest and size."""
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=")
    return f"{relpath},sha256={digest.decode()},{len(data)}"


def write_dist_info(out_dir, pyproject=PYPROJECT):
    """Writes the dist-info directory under out_dir and returns its path."""
    project = load_project(pyproject)
    name = project["name"].replace("-", "_")
    info = Path(out_dir) / f"{name}-{project['version']}.dist-info"
    info.mkdir(parents=True, exist_ok=True)
    files = {
        "METADATA": render_metadata(project).encode(),
        "entry_points.txt": render_entry_points(project).encode(),
    }
    rows = []
    for fname, data in files.items():
        (info / fname).write_bytes(data)
        rows.append(record_line(f"{info.name}/{fname}", data))
    rows.append(f"{info.name}/RECORD,,")
    (info / "RECORD").write_text("\n".join(rows) + "\n")
    return info


def main(argv):
    if len(argv) != 2:
        print("usage: make_dist_info.py <out_dir>", file=sys.stderr)
        return 2
    print(write_dist_info(argv[1]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
