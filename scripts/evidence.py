#!/usr/bin/env python3
"""List, verify, or export immutable research evidence from local Git history."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "docs/evidence.json"
CHUNK = 1024 * 1024


def manifest():
    entries = json.loads(MANIFEST.read_text())
    for name, row in entries.items():
        if Path(name).name != name or name in ("", ".", ".."):
            raise ValueError(f"invalid archive filename: {name!r}")
        for field, length in (("blob", 40), ("commit", 40), ("sha256", 64)):
            if not re.fullmatch(f"[0-9a-f]{{{length}}}", row[field]):
                raise ValueError(f"invalid {field} for {name}")
        if type(row["bytes"]) is not int or row["bytes"] < 0:
            raise ValueError(f"invalid byte count for {name}")
    return entries


def checksum(stream, output=None):
    digest, size = hashlib.sha256(), 0
    while chunk := stream.read(CHUNK):
        digest.update(chunk)
        size += len(chunk)
        if output is not None:
            output.write(chunk)
    return size, digest.hexdigest()


def check(row, actual):
    if actual != (row["bytes"], row["sha256"]):
        raise ValueError(f"size or SHA-256 mismatch: {row['path']}")


def verify_blob(repo, row, output=None):
    # Never fetch on the reader's behalf, including in a partial clone.
    process = subprocess.Popen(
        ["git", "--no-lazy-fetch", "--no-replace-objects", "-C", str(repo),
         "cat-file", "blob", row["blob"]],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    )
    try:
        actual = checksum(process.stdout, output)
    finally:
        process.stdout.close()
        process.wait()
    if process.returncode:
        raise ValueError(
            f"Git blob {row['blob']} is unavailable; obtain history containing "
            f"commit {row['commit']} manually, then retry. "
            "For a shallow clone, fetch the missing history from its trusted remote. "
            "Git must support --no-lazy-fetch."
        )
    check(row, actual)


def export(repo, name, row, destination):
    destination.mkdir(parents=True, exist_ok=True)
    target = destination / name
    # Atomic create-if-absent: even an existing symlink is never replaced.
    with tempfile.TemporaryDirectory(dir=destination) as directory:
        temporary = Path(directory) / name
        with temporary.open("wb") as output:
            verify_blob(repo, row, output)
            output.flush()
            os.fsync(output.fileno())
        os.link(temporary, target)
    return target


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=ROOT, help="local Git repository")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("list", help="list original filenames and byte counts")
    verify = commands.add_parser("verify", help="verify Git objects or exported files")
    verify.add_argument("names", nargs="*", help="filenames; default: all")
    verify.add_argument("--dest", type=Path, help="verify files in this directory")
    extract = commands.add_parser("export", help="export one verified archive")
    extract.add_argument("name")
    extract.add_argument("--dest", type=Path, required=True, help="output directory")
    args = parser.parse_args()
    try:
        entries = manifest()
        if args.command == "list":
            for name, row in entries.items():
                print(f"{name}\t{row['bytes']}")
        elif args.command == "export":
            print(export(args.repo, args.name, entries[args.name], args.dest))
        else:
            for name in args.names or entries:
                row = entries[name]
                if args.dest is None:
                    verify_blob(args.repo, row)
                else:
                    with (args.dest / name).open("rb") as source:
                        check(row, checksum(source))
                print(f"verified {name}")
    except (OSError, ValueError, KeyError) as error:
        parser.exit(1, f"evidence: {error}\n")


if __name__ == "__main__":
    main()
