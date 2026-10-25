#!/usr/bin/env bash
# Install into writable workspace caches; no changes to the user's HOME.
set -euo pipefail
cd "$(dirname "$0")/.."
toolchains="${AXIOM_TOOLCHAIN_ROOT:-/workspace/toolchains}"
export RUSTUP_HOME="$toolchains/rustup"
export CARGO_HOME="$toolchains/cargo"
export PATH="$CARGO_HOME/bin:$PATH"
export AXIOM_NPM_CACHE="${AXIOM_NPM_CACHE:-$toolchains/npm-cache}"
mkdir -p "$toolchains" "$CARGO_HOME"
if ! command -v rustup >/dev/null; then
  installer="$(mktemp "${TMPDIR:-/tmp}/axiom-rustup.XXXXXX")"
  trap 'rm -f "$installer"' EXIT
  curl --fail --location --proto '=https' --tlsv1.2 https://sh.rustup.rs -o "$installer"
  sh "$installer" -y --no-modify-path --default-toolchain none
fi
for program in cc pkg-config node npm; do
  command -v "$program" >/dev/null || { echo "Missing prerequisite: $program" >&2; exit 1; }
done
node -e 'const [major, minor] = process.versions.node.split(".").map(Number); if (major < 20 || (major === 20 && minor < 19)) throw Error("Node 20.19+ required")'
rustup toolchain install 1.99.1 --profile minimal --component rustfmt --component clippy --target wasm32-unknown-unknown
{
  printf 'export RUSTUP_HOME=%q\n' "$RUSTUP_HOME"
  printf 'export CARGO_HOME=%q\n' "$CARGO_HOME"
  printf 'export PATH=%q/bin:$PATH\n' "$CARGO_HOME"
} > "$toolchains/activate"
cargo fetch --locked
if ! command -v wasm-bindgen >/dev/null || [[ "$(wasm-bindgen --version)" != "wasm-bindgen 0.2.129" ]]; then
  cargo install wasm-bindgen-cli --version 0.2.129 --locked
fi
npm --prefix web ci --cache "$AXIOM_NPM_CACHE" --no-audit --no-fund
