#!/usr/bin/env python3
"""Run unchanged reference example books; diagnostics are evidence, not parity."""
import argparse
import collections
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("reference", type=Path, help="checkout of the reference Claude branch")
parser.add_argument("--binary", type=Path, default=Path("target/release/axiom"))
parser.add_argument("--require-clean", action="store_true")
args = parser.parse_args()
binary = str(args.binary.resolve())
results = []
for entry in sorted((args.reference / "examples").rglob("axiom.ax")):
    project = entry.parent
    process = subprocess.run(
        [binary, "-C", str(project), "--today", "2026-12-31", "--json", "check"],
        text=True, capture_output=True, timeout=60,
    )
    try:
        table = json.loads(process.stdout)
        rows = [table["cells"][r["cells"]["start"]:r["cells"]["end"]] for r in table["rows"]]
        counts = collections.Counter(row[1]["value"] for row in rows)
        errors = sum(row[0]["value"] == "Error" for row in rows)
        samples = [row[2]["value"] for row in rows[:5]]
    except (ValueError, KeyError, IndexError):
        counts, errors, samples = {}, 1, [process.stderr[:1000]]
    results.append({
        "project": str(project.relative_to(args.reference)),
        "exit_code": process.returncode, "errors": errors,
        "diagnostics": dict(sorted(counts.items())), "samples": samples,
    })
report = {
    "at": "2026-12-31",
    "reference": subprocess.check_output(["git", "-C", str(args.reference), "rev-parse", "HEAD"], text=True).strip()
        if (args.reference / ".git").exists() else "archived source; see PARITY.md for reference commit",
    "projects": len(results), "clean_checks": sum(r["exit_code"] == 0 for r in results),
    "results": results,
}
print(json.dumps(report, indent=2))
if args.require_clean and any(r["exit_code"] != 0 for r in results):
    raise SystemExit(1)
