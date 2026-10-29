#!/usr/bin/env bash
set -euo pipefail
source /workspace/toolchains/activate
cd /workspace/axiom
export CARGO_TARGET_DIR=/tmp/axiom-final-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
proof=/tmp/axiom-final-validation
cargo metadata --no-deps --locked --offline --format-version 1 > "$proof/metadata.json"
cargo fmt --all --check > "$proof/fmt.log" 2>&1
python3 -m unittest discover -s tests > "$proof/evidence-tests.log" 2>&1
python3 "$proof/checkpoint.py" > "$proof/workspace-tests.log" 2>&1
python3 "$proof/checkpoint-serial.py" > "$proof/serial-tests.log" 2>&1
cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings > "$proof/clippy.log" 2>&1
cargo build --release -p axiom -p axiom-input --bin axiom --example preview --locked --offline > "$proof/native-release.log" 2>&1
CARGO_TARGET_DIR=/tmp/axiom-final-wasm-target RUSTFLAGS='-C target-feature=+simd128' cargo build --release -p axiom-web --target wasm32-unknown-unknown --locked --offline > "$proof/serial-release.log" 2>&1
wasm-bindgen --target web --out-dir web/pkg /tmp/axiom-final-wasm-target/wasm32-unknown-unknown/release/axiom_web.wasm > "$proof/serial-bindgen.log" 2>&1
RUSTUP_HOME=/tmp/axiom-threaded-rustup CARGO_TARGET_DIR=/tmp/axiom-final-thread-target RUSTFLAGS='-C target-feature=+atomics,+bulk-memory,+mutable-globals,+simd128' cargo +nightly-2026-10-25 rustc --release -p axiom-web --lib --target wasm32-unknown-unknown --features threads --locked --offline -Z build-std=std,panic_abort -- -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=4294967296 -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base > "$proof/thread-release.log" 2>&1
wasm-bindgen --target web --out-dir web/public/pkg-threads /tmp/axiom-final-thread-target/wasm32-unknown-unknown/release/axiom_web.wasm > "$proof/thread-bindgen.log" 2>&1
VITE_AXIOM_THREADS=1 npm --prefix web run build > "$proof/production-build.log" 2>&1
