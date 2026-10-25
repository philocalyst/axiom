# Root workspace

The embeddable implementation now builds from the repository root. Run `cargo run -- -C examples/household.ax check` for the CLI, `cargo test --workspace --all-targets --locked` for native checks, and `scripts/build-web.sh` for the browser. The default workspace member is the native host; the kernel, input adapters and WASM adapter remain separate libraries.

The former `rewrite/` prefix has been removed. Crate names, library APIs and the `.ax` examples retain their names. Scripts resolve paths from their own location and the browser build respects `CARGO_TARGET_DIR`. The browser smoke test starts its own server; `AXIOM_TEST_URL` can select an existing one. Pass `--production` to exercise the built application.

The superseded root, `v2/` and `v2-previous/` implementations are preserved in Git at `628f475`. Their original documentation is under `docs/history/original`; original root examples and fixture data are under `examples/legacy`. Those `.axm` inputs belong to the earlier language and are not current compatibility tests. The current reference remains the Claude branch pinned in [PARITY.md](PARITY.md).

This consolidation does not establish feature parity. [PARITY.md](PARITY.md) records the compatibility scope and remaining work. CI checks the root workspace, the serial kernel, the real WASM package against the native CLI, browser editing and imports, and browser Git against a local smart-HTTP remote.

The promoted source passed a fresh root build: 675 workspace/all-target tests, 553 serial-kernel tests, strict all-target Clippy and formatting. The release CLI and SIMD-enabled WASM matched across 101 complete query tables, 17 varying forecast paths and 4,096 identical paths. All 18 Node tests, the production-browser smoke test and production-browser Git test passed. The import comparison used the separately built native `preview` example; custom build directories can select it with `AXIOM_PURE_IMPORT_BIN` and the CLI with `AXIOM_NATIVE_BIN`.
