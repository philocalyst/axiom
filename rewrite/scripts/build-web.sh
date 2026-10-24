#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" cargo build --release -p axiom-web --target wasm32-unknown-unknown --locked
wasm-bindgen --target web --out-dir web/pkg target/wasm32-unknown-unknown/release/axiom_web.wasm
cd web
npm ci --cache "${AXIOM_NPM_CACHE:-${TMPDIR:-/tmp}/axiom-npm-cache}" --no-audit --no-fund
npm run build
