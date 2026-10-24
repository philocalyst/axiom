#!/usr/bin/env python3
"""Compare complete forecast results and elapsed time for two release CLIs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("baseline", type=Path)
parser.add_argument("candidate", type=Path)
parser.add_argument("--repetitions", type=int, default=3)
args = parser.parse_args()
assert args.repetitions > 0
binaries = [str(args.baseline.resolve()), str(args.candidate.resolve())]
env = os.environ.copy()
env["RAYON_NUM_THREADS"] = "4"
history = "account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 1_000_000 USD\n" + "".join(
    f"2026-01-02 checking -> savings 0.01 USD ^payment-{i}\n" for i in range(10000)
)
varying = "".join(
    f"2026-01-{date:02d} checking <- client {amount} USD\n" for date, amount in [(1,10),(8,20),(15,30),(22,15)]
)
fixtures = [
    ("identical", history, ["--paths", "4096", "--no-infer"]),
    ("varying", "account checking : bank\n" + varying, ["--paths", "17", "--seed", "42"]),
    ("varying_large_history", history + varying, ["--paths", "4096", "--seed", "42"]),
]
report = {
    "workers": 4, "repetitions": args.repetitions,
    "baseline_sha256": hashlib.sha256(Path(binaries[0]).read_bytes()).hexdigest(),
    "candidate_sha256": hashlib.sha256(Path(binaries[1]).read_bytes()).hexdigest(),
    "includes": "process startup, source loading, compilation and forecast", "cases": [],
}
with tempfile.TemporaryDirectory(prefix="axiom-forecast-") as directory:
    for label, source, options in fixtures:
        project = Path(directory) / f"{label}.ax"
        project.write_text(source)
        outputs, timings = [], []
        for binary in binaries:
            times = []
            for _ in range(args.repetitions):
                start = time.perf_counter()
                process = subprocess.run([binary, "-C", str(project), "--today", "2026-01-31", "--json", "forecast", "--until", "2027-01-31", *options], env=env, capture_output=True, text=True, check=True)
                times.append(time.perf_counter() - start)
                output = json.loads(process.stdout)
                if outputs:
                    assert output == outputs[0], f"{label}: complete results differ"
                else:
                    outputs.append(output)
            timings.append(times)
        report["cases"].append({"case": label, "paths": outputs[0]["paths"], "results_identical": True,
            "baseline_seconds": timings[0], "candidate_seconds": timings[1],
            "median_speedup": statistics.median(timings[0]) / statistics.median(timings[1])})
print(json.dumps(report, indent=2))
