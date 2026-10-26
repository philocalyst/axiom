#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
python3 -m unittest discover -s tests
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test -p axiom-kernel --no-default-features --locked
npm --prefix web run format:check
