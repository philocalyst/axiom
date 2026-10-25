#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target_dir="${CARGO_TARGET_DIR:-target}"
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" cargo build --release -p axiom-web --target wasm32-unknown-unknown --locked
wasm-bindgen --target web --out-dir web/pkg "$target_dir/wasm32-unknown-unknown/release/axiom_web.wasm"
if [[ "${AXIOM_WEB_THREADS:-0}" == 1 ]]; then
  thread_target="${AXIOM_THREAD_TARGET_DIR:-$target_dir/threaded}"
  thread_env=("CARGO_TARGET_DIR=$thread_target" "RUSTFLAGS=${RUSTFLAGS:-} -C target-feature=+atomics,+bulk-memory,+mutable-globals,+simd128")
  if [[ -n "${AXIOM_THREAD_RUSTUP_HOME:-}" ]]; then
    thread_env+=("RUSTUP_HOME=$AXIOM_THREAD_RUSTUP_HOME")
  fi
  env "${thread_env[@]}" cargo "+${AXIOM_THREAD_TOOLCHAIN:-nightly-2026-10-25}" rustc \
    --release -p axiom-web --lib --target wasm32-unknown-unknown --features threads --locked \
    -Z build-std=std,panic_abort -- \
    -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=4294967296 \
    -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size \
    -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base
  rm -rf web/public/pkg-threads
  wasm-bindgen --target web --out-dir web/public/pkg-threads "$thread_target/wasm32-unknown-unknown/release/axiom_web.wasm"
fi
cd web
npm ci --cache "${AXIOM_NPM_CACHE:-${TMPDIR:-/tmp}/axiom-npm-cache}" --no-audit --no-fund
VITE_AXIOM_THREADS="${AXIOM_WEB_THREADS:-0}" npm run build
