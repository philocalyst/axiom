#!/usr/bin/env python3
"""Count physical source lines and nonblank, non-line-comment lines separately."""
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]

def count(paths):
    physical = code = 0
    for path in paths:
        lines = path.read_text().splitlines()
        physical += len(lines)
        code += sum(bool(line.strip()) and not line.lstrip().startswith("//") for line in lines)
    return {"physical": physical, "nonblank_noncomment": code}

crates = {p.name: count(sorted((p / "src").rglob("*.rs"))) for p in sorted((root / "crates").iterdir()) if p.is_dir()}
print(json.dumps({
    "rust_production": crates,
    "rust_production_total": {key: sum(row[key] for row in crates.values()) for key in ("physical", "nonblank_noncomment")},
    "rust_tests": count(sorted((root / "crates").glob("*/tests/*.rs"))),
    "fixture_sources": count(sorted((root / "crates/kernel/tests/fixtures").rglob("*.ax"))),
    "browser_sources": count(sorted((root / "web/src").rglob("*.*")) + [root / "web/index.html"]),
    "bundled_system_sources": count(sorted((root / "crates/kernel/systems").rglob("*.ax"))),
    "method": "Rust src/**/*.rs only, no generated code or dependencies. Integration tests are separate; the inline continuation test module is conservatively included in the production count. Bundled .ax system data and compatibility .ax fixtures are separate. Browser CSS block comments are included.",
}, indent=2))
