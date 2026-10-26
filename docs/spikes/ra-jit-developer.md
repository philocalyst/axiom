# ra-jit developer execution reproduction

This is an optional developer build/run experiment, not a DSL backend or product runtime dependency. All measurements below are the **original 2026-10-24 measurements**. Portable packaging and its extraction smoke check did not repeat timings.

The original trial built unmodified ra-jit commit `f99186a88219236119e58f84cd3a0b55e262f3dc` with **Rust 1.99.0 plus rust-src**. Both contenders used that same toolchain, locked probe, unchanged kernel/syntax snapshot, two Cargo jobs and two pinned Linux CPUs.

| Complete command-to-result | Cargo | ra-jit |
|---|---:|---:|
| First result, separate fresh targets, one sample each | 15.46 s | 54.06 s |
| Additional daemon readiness | — | 10.46 s |
| First edited result | 188.9 ms | 246.6 ms |
| Median edited result, five body edits | 180.8 ms | 31.6 ms |
| Subsequent four edited results | 177.5–187.9 ms | 29.5–32.4 ms |
| Median unchanged run, three samples | 39.9 ms | 18.8 ms |

All five edits and three unchanged runs used actual `[ra-jit]` builds; there were zero warm Cargo fallbacks. Exact financial outputs matched. The probe executes checked Decimal arithmetic and an actual kernel law: withholding on 125,000 USD less a 15,000 USD deduction, with body-only percentage edits from 24 through 29. Results range from 26,400 to 31,900 USD, with one posting and one effect.

The original compiler build took 10m12s. At readiness the worker reported 1431MB memory. Median warm edit-to-result improved about 5.7× on this small probe, but initial startup and the first edit were slower. The result supports a repeated warm developer loop, not a one-off tiny probe. It does not establish benefits for editing kernel internals, structural/API changes, test additions, browser builds or production execution speed.

The original kernel dependency was an immutable isolated ExprId prototype snapshot, shared by both contenders. It was not a live main dependency. The package preserves all included kernel/syntax source, bundled modules and manifests byte-for-byte. Unused host/web/tests/examples and the old snapshot's toolchain-selection file are omitted; the explicit environment selects 1.99.0. Main files and its default 1.99.1 toolchain were unchanged, and the original private daemon was stopped.

The [source archive](../evidence.md#ra-jit-developer-source-tar-gz) contains the files below. [Original measurements](ra-jit-developer-results.json) and the [packaging verification](ra-jit-developer-verification.json) are also available separately. Extract the archive and run the commands from its top-level directory.

## Contents

- `measurements-original.json`: original durations, outputs and explicit provenance.
- `evidence-original.txt`: selected original log lines with machine paths omitted.
- `probe/`: the original 24% source, manifest and lockfile.
- `kernel-snapshot/`: pinned kernel/syntax dependency sources, bundled modules and original workspace manifests.
- `source-provenance.json`: hashes of included snapshot files.
- `manifest-sha256.json`, `verify.py`: integrity verification for every packaged file.
- `benchmark.py`: portable reproduction driver; **new** results go under `.run/results/`.
- `env.sh`, `developer-run.sh`: optional configuration and wrapper local to this extracted bundle.

No targets, cache, compiler binaries, ra-jit source checkout or credential files are included. Paths derive from the extraction directory; `AXIOM_SPIKE_ROOT` is the single optional root override.

## Ordinary Cargo smoke run

Install rustup/Cargo using the normal environment for the machine. Install the additional toolchain without changing defaults or repository overrides:

```sh
rustup toolchain install 1.99.0 --profile minimal --component rust-src --no-self-update
python3 verify.py
(
  source ./env.sh
  cargo run --manifest-path "$AXIOM_SPIKE_ROOT/probe/Cargo.toml" --locked --jobs 2
)
```

Expected output:

```text
rate=24 tax=26400 postings=1 effects=1
```

Network access for dependency setup should use the machine's existing proxy/CA configuration. The reproduction benchmark uses `--offline`; fetch the probe's locked dependencies before timing if necessary:

```sh
(
  source ./env.sh
  cargo fetch --manifest-path "$AXIOM_SPIKE_ROOT/probe/Cargo.toml" --locked
)
```

## Install ra-jit externally

Follow upstream [cargo integration](https://github.com/indexable-inc/ra-jit/blob/f99186a88219236119e58f84cd3a0b55e262f3dc/docs/cargo.md). To reproduce the tested revision rather than whichever release is currently published, build its external checkout:

```sh
(
  source ./env.sh
  mkdir -p "$AXIOM_SPIKE_ROOT/.tools"
  git clone https://github.com/indexable-inc/ra-jit.git "$AXIOM_SPIKE_ROOT/.tools/ra-jit"
  git -C "$AXIOM_SPIKE_ROOT/.tools/ra-jit" checkout f99186a88219236119e58f84cd3a0b55e262f3dc
  CARGO_TARGET_DIR="$AXIOM_SPIKE_ROOT/.tools/ra-jit-target" \
    cargo +1.99.0 build --manifest-path "$AXIOM_SPIKE_ROOT/.tools/ra-jit/Cargo.toml" \
      -p ra-jit --release --locked --jobs 2
)
```

All four executables must stay together on PATH: `cargo-ra-jit`, `ra-jit`, `ra-jit-rustc`, `ra-jit-rustc-first`. Alternatively, upstream documents `cargo +1.99.0 install --locked ra-jit`; that selects a release and does not pin this experiment's commit.

## Developer run and optional new timings

```sh
(
  source ./env.sh
  export PATH="$AXIOM_SPIKE_ROOT/.tools/ra-jit-target/release:$PATH"
  ./developer-run.sh run --jobs 2 --locked --offline
  ./developer-run.sh status
  # Edit only rate_percent() in probe/src/main.rs, then repeat the same run command.
  ./developer-run.sh run --jobs 2 --locked --offline
  ./developer-run.sh stop
)
```

The first run uses Cargo and starts a background compiler. Wait for `status` to say ready before interpreting warm edit results. A `[ra-jit]` Finished line identifies a daemon build. Manifest, toolchain or build-flag changes can require another Cargo build/load. The wrapper never runs global `ra-jit enable`, edits a product manifest or adds a runtime crate.

To collect a **new** reproduction dataset:

```sh
(
  source ./env.sh
  export PATH="$AXIOM_SPIKE_ROOT/.tools/ra-jit-target/release:$PATH"
  python3 benchmark.py --fresh
)
```

`--fresh` stops only this bundle's private daemon and removes only generated measurement targets/cache under `.run/`. The original JSON is never overwritten. New runs reuse the source workload, five edits, alternating contender order, three unchanged runs and resource settings. On Linux the driver chooses the first two allowed CPUs; other platforms record no affinity restriction. Startup has one sample per contender; OS/package caches can be warm. No claim of identical future timing is made.
