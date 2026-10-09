#!/usr/bin/env python3
"""Move v4 account declarations under their agent entity.

This is a deliberately mechanical source porter. It preserves the declaration
body and source order within each agent; missing agent declarations are added
at the end of the file. Review the diff after running it, especially for
accounts whose ownership should be expressed differently. The old implicit
place-kind default becomes an explicit `: asset` for one-word positions.
"""

from __future__ import annotations

import argparse
import re
from pathlib import Path

ACCOUNT = re.compile(r"^(?P<indent> *)account\s+(?P<name>[^\s:#]+)(?:\s*:\s*(?P<kind>[^\s#]+))?(?:\s+at\s+(?P<agent>[^\s#]+))?\s*(?P<tail>(?:#|//).*)?$")
OWNER = re.compile(r"^\s+owner\s+(?P<name>[^\s#]+)")
ENTITY = re.compile(r"^entity\s+(?P<names>[^\s:#,]+(?:\s*,\s*[^\s:#,]+)*)")


def convert(text: str) -> str:
    lines = text.splitlines(keepends=True)
    newline = "\r\n" if "\r\n" in text else "\n"
    entity_ranges: dict[str, tuple[int, int]] = {}
    for i, line in enumerate(lines):
        match = ENTITY.match(line.rstrip("\r\n"))
        if not match:
            continue
        end = i + 1
        while end < len(lines) and (not lines[end].strip() or lines[end][0].isspace()):
            end += 1
        for name in match.group("names").split(","):
            entity_ranges[name.strip()] = (i, end)

    additions: dict[str, list[str]] = {}
    removed: set[int] = set()
    for i, line in enumerate(lines):
        raw = line.rstrip("\r\n")
        match = ACCOUNT.match(raw)
        if not match or match.group("indent"):
            continue
        # The account body ends at the next top-level source line.
        end = i + 1
        while end < len(lines) and (not lines[end].strip() or lines[end][0].isspace()):
            end += 1
        body = lines[i + 1:end]
        agent = match.group("agent")
        if not agent:
            owner = next((OWNER.match(child.rstrip("\r\n")) for child in body if OWNER.match(child.rstrip("\r\n"))), None)
            agent = owner.group("name") if owner else "me"
        name = match.group("name")
        if name.startswith(agent + "/"):
            name = name[len(agent) + 1:]
        # Old account declarations defaulted to the root asset place kind.
        # A nested one-word header needs an explicit kind to be distinguishable
        # from a property, so preserve that default as `: asset`.
        kind = f" : {match.group('kind') or 'asset'}"
        tail = f" {match.group('tail')}" if match.group("tail") else ""
        block = [f"  {name}{kind}{tail}{newline}"]
        block.extend(("  " + child if child.strip() else child) for child in body)
        additions.setdefault(agent, []).extend(block)
        removed.update(range(i, end))

    # Insert children at the end of existing entity blocks, backwards so all
    # earlier offsets remain valid. Then add declarations for missing agents.
    inserts: list[tuple[int, list[str]]] = []
    for agent, block in additions.items():
        if agent in entity_ranges:
            _, end = entity_ranges[agent]
            inserts.append((end, block))
        elif agent not in {"me", "market", "opening", "?"}:
            inserts.append((len(lines), [f"entity {agent}{newline}", *block]))
        else:
            # Built-ins still need an explicit source entity to own positions.
            inserts.append((len(lines), [f"entity {agent}{newline}", *block]))
    for at, block in sorted(inserts, reverse=True):
        lines[at:at] = block
        removed = {i + len(block) if i >= at else i for i in removed}
    result = "".join(line for i, line in enumerate(lines) if i not in removed)
    return result if not text or text.endswith(("\n", "\r")) else result.rstrip("\r\n")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("paths", nargs="+", type=Path)
    args = parser.parse_args()
    for path in args.paths:
        with path.open(newline="") as source:
            before = source.read()
        after = convert(before)
        if after != before:
            with path.open("w", newline="") as target:
                target.write(after)


if __name__ == "__main__":
    main()
