#!/usr/bin/env python3
"""Port native-language fixtures embedded in Rust string literals.

Only Rust string tokens whose decoded contents contain a legacy top-level
`account` declaration are passed to `port-l2-positions.py`. Comments,
character literals, identifiers and unrelated strings are copied byte for
byte. Modified literals are emitted as a valid Rust raw string where possible,
or as an escaped ordinary string otherwise.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("port_l2_positions", HERE / "port-l2-positions.py")
assert SPEC and SPEC.loader
PORTER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PORTER)

LEGACY = re.compile(r"(?m)^account\s+[^\n]+$")
ROOT_PARENT = re.compile(r"(?m)^(\s*purpose\s+[^\s:#]+)\s*:\s*(?:income|spending)(\s*(?:#.*|//.*)?)$")


def rust_string_end(source: str, start: int) -> tuple[int, str, str] | None:
    """Return (end, content, kind) for a Rust string beginning at start."""
    raw_start = start
    if source.startswith("br", start):
        raw_start += 1
    if source[raw_start:raw_start + 1] == "r":
        cursor = raw_start + 1
        while cursor < len(source) and source[cursor] == "#":
            cursor += 1
        if cursor >= len(source) or source[cursor] != '"':
            return None
        hashes = source[raw_start + 1:cursor]
        close = '"' + hashes
        end = source.find(close, cursor + 1)
        if end < 0:
            return None
        content = source[cursor + 1:end]
        return end + len(close), content, "raw"
    quote = start
    if source.startswith("b\"", start):
        quote += 1
    if quote >= len(source) or source[quote] != '"':
        return None
    cursor = quote + 1
    while cursor < len(source):
        if source[cursor] == "\\":
            cursor += 2
        elif source[cursor] == '"':
            token = source[start:cursor + 1]
            try:
                content = json.loads(token[1:] if token.startswith("b") else token)
            except (json.JSONDecodeError, TypeError):
                content = rust_unescape(source[quote + 1:cursor])
            return cursor + 1, content, "ordinary"
        else:
            cursor += 1
    return None


def rust_unescape(text: str) -> str:
    out: list[str] = []
    index = 0
    escapes = {"n": "\n", "r": "\r", "t": "\t", "0": "\0", "\\": "\\", '"': '"', "'": "'"}
    while index < len(text):
        if text[index] != "\\":
            out.append(text[index])
            index += 1
            continue
        index += 1
        if index >= len(text):
            break
        char = text[index]
        if char in escapes:
            out.append(escapes[char])
            index += 1
        elif char == "x" and index + 2 < len(text):
            out.append(chr(int(text[index + 1:index + 3], 16)))
            index += 3
        elif char == "u" and index + 1 < len(text) and text[index + 1] == "{":
            end = text.find("}", index + 2)
            if end < 0:
                out.extend(("\\", char))
                index += 1
                continue
            digits = text[index + 2:end].replace("_", "").split()[0]
            out.append(chr(int(digits, 16)))
            index = end + 1
        elif char == "\n":
            index += 1
            while index < len(text) and text[index] in " \t\r\n":
                index += 1
        else:
            out.extend(("\\", char))
            index += 1
    return "".join(out)


def encode_string(value: str, previous: str) -> str:
    hashes = 0
    while '"' + "#" * hashes in value:
        hashes += 1
    raw = "r" + "#" * hashes + '"' + value + '"' + "#" * hashes
    # Keep an ordinary literal ordinary when it was ordinary; raw literals
    # remain readable for multi-line source and need no escape processing.
    if previous.startswith('"') or previous.startswith('b"'):
        return json.dumps(value, ensure_ascii=False)
    return raw


def skip_comment(source: str, index: int) -> int:
    if source.startswith("//", index):
        end = source.find("\n", index + 2)
        return len(source) if end < 0 else end
    if source.startswith("/*", index):
        depth, cursor = 1, index + 2
        while cursor < len(source) and depth:
            if source.startswith("/*", cursor):
                depth += 1
                cursor += 2
            elif source.startswith("*/", cursor):
                depth -= 1
                cursor += 2
            else:
                cursor += 1
        return cursor
    return index


def port(source: str) -> tuple[str, int]:
    result: list[str] = []
    cursor = 0
    changed = 0
    while cursor < len(source):
        comment_end = skip_comment(source, cursor)
        if comment_end != cursor:
            result.append(source[cursor:comment_end])
            cursor = comment_end
            continue
        # Character literals are not strings. Lifetimes (for example 'a) do
        # not have a closing quote and therefore pass through unchanged.
        if source[cursor] == "'":
            end = cursor + 1
            if end < len(source) and source[end] == "\\":
                end += 2
            else:
                end += 1
            if end < len(source) and source[end] == "'":
                result.append(source[cursor:end + 1])
                cursor = end + 1
                continue
        start = cursor
        if source.startswith("br", cursor) and cursor + 2 < len(source) and source[cursor + 2] in '#"':
            start = cursor
        elif source.startswith("r", cursor) and cursor + 1 < len(source) and source[cursor + 1] in '#"':
            start = cursor
        elif source.startswith("b\"", cursor) or source[cursor] == '"':
            start = cursor
        else:
            result.append(source[cursor])
            cursor += 1
            continue
        parsed = rust_string_end(source, start)
        if parsed is None:
            result.append(source[cursor])
            cursor += 1
            continue
        end, content, _kind = parsed
        token = source[start:end]
        prefix = ""
        body = content
        while match := re.match(r"\{[A-Za-z_][A-Za-z0-9_]*\}", body):
            prefix += match.group(0)
            body = body[match.end():]
        replacement = prefix + (PORTER.convert(body) if LEGACY.search(body) else body)
        # L3 removes direction roots from purpose declarations. Keep purpose
        # names and every following line; only the obsolete parent is dropped.
        replacement = ROOT_PARENT.sub(r"\1\2", replacement)
        if replacement != content:
            result.append(encode_string(replacement, token))
            changed += 1
        else:
            result.append(token)
        cursor = end
    return "".join(result), changed


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path)
    args = parser.parse_args()
    for path in args.paths:
        source = path.read_text()
        migrated, count = port(source)
        if migrated != source:
            path.write_text(migrated)
        print(f"{path}: migrated {count} Rust string literal(s)")


if __name__ == "__main__":
    main()
