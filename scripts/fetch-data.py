#!/usr/bin/env python3
"""Download the pinned paper catalogue, masks and both SW cubes (requires gh)."""

import argparse
import base64
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess


def github(endpoint):
    return subprocess.check_output(["gh", "api", endpoint])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", nargs="?", type=Path, default=Path("data"))
    args = parser.parse_args()
    config = Path(__file__).resolve().parent.parent / ".data-source.json"
    source = json.loads(config.read_text())
    repo, revision = source["repository"], source["revision"]
    tree = json.loads(github(f"repos/{repo}/git/trees/{revision}?recursive=1"))
    if tree["truncated"]:
        raise ValueError("GitHub returned an incomplete file list")
    files = [
        item for item in tree["tree"]
        if item["type"] == "blob" and (
            item["path"] in ("catalog/clumps.csv", "catalog/galaxies.csv", "catalog/ReadMe")
            or item["path"].startswith("datacubes/")
            or item["path"].startswith("masks/")
        )
    ]

    def digest(content):
        header = f"blob {len(content)}\0".encode()
        return hashlib.sha1(header + content).hexdigest()

    def fetch(item):
        relative = PurePosixPath(item["path"])
        if relative.is_absolute() or ".." in relative.parts:
            raise ValueError(f"Invalid source path: {relative}")
        target = args.output / relative
        if target.is_file() and digest(target.read_bytes()) == item["sha"]:
            return
        target.parent.mkdir(parents=True, exist_ok=True)
        # Base64 blobs preserve FITS bytes without text/charset transformations.
        blob = json.loads(github(f"repos/{repo}/git/blobs/{item['sha']}"))
        if blob["encoding"] != "base64":
            raise ValueError(f"Unsupported blob encoding: {relative}")
        content = base64.b64decode(blob["content"])
        if digest(content) != item["sha"]:
            raise ValueError(f"Download failed integrity check: {relative}")
        temporary = target.with_name(target.name + ".part")
        temporary.write_bytes(content)
        temporary.replace(target)

    with ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(fetch, files))
    (args.output / "source.json").write_text(json.dumps(source, indent=2) + "\n")
    print(f"Verified {len(files)} source files at {revision} in {args.output}")


if __name__ == "__main__":
    main()
