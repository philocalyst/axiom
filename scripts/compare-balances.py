#!/usr/bin/env python3
"""Compare nonzero native-unit positions without hiding sign or amount differences."""
import argparse
from decimal import Decimal
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("reference", type=Path)
parser.add_argument("--binary", type=Path, default=Path("target/release/axiom"))
parser.add_argument("--at", default="2026-12-31")
args = parser.parse_args()

def balance(binary, project):
    process = subprocess.run(
        [str(binary.resolve()), "-C", str(project), "--today", args.at, "--json", "balance"],
        capture_output=True, text=True, timeout=60,
    )
    value = json.loads(process.stdout)
    positions = {}
    if "facts" in value:
        for fact in value["facts"]:
            if fact["concept"] == "balance":
                positions[(fact["of"], fact["unit"])] = Decimal(fact["value"])
    else:
        for row in value["rows"]:
            account, amount = value["cells"][row["cells"]["start"]:row["cells"]["start"] + 2]
            key = (account["value"], amount["value"]["unit"])
            positions[key] = positions.get(key, Decimal(0)) + Decimal(amount["value"]["value"])
    return process.returncode, {key: value for key, value in positions.items() if value}

results = []
for project in ["02-household", "04-freelancer", "09-shared", "explore-v5/07-relators/employer"]:
    directory = args.reference / "examples" / project
    reference_exit, reference = balance(args.reference / "target/release/axiom", directory)
    rewrite_exit, rewrite = balance(args.binary, directory)
    differences = [
        {"account": account, "unit": unit,
         "reference": str(reference[(account, unit)]) if (account, unit) in reference else None,
         "rewrite": str(rewrite[(account, unit)]) if (account, unit) in rewrite else None}
        for account, unit in sorted(reference.keys() | rewrite.keys())
        if reference.get((account, unit)) != rewrite.get((account, unit))
    ]
    results.append({
        "project": project, "reference_exit": reference_exit, "rewrite_exit": rewrite_exit,
        "equal": not differences,
        "matching_positions": sum(reference[key] == rewrite.get(key) for key in reference),
        "reference_positions": len(reference), "rewrite_positions": len(rewrite),
        "differences": differences,
    })
print(json.dumps({
    "at": args.at,
    "reference_commit": "fed4762467258d6f8be8957c4f4d894fd57c1b59",
    "recognition": "nonzero economic positions, no market-value conversion; legal directions and owners aggregated for this comparison only",
    "results": results,
}, indent=2))
