# LSP multi-root spike and file-root regression

Baseline: `a864b28` (`/workspace/axiom`). The main checkout was not edited by this follow-up.

`main-multiroot.patch` contains multi-root workspace support and dynamic watched-file registration. `file-root-followup.patch` fixes the single-file-root URI mapping and adds a memory-transport regression. Both patches use repository-relative paths under `rewrite/`.

## File-root correction

When the workspace root itself is a file, its canonical URI path equals `Server.root`. Folder-root logic stripped that exact path to an empty string, although `project::source_files` identifies the source by its basename. `Server` now captures whether the root was a file at load time and maps only an exact root-path match to that basename. Directory roots continue using component-aware prefix stripping.

The protocol test starts with an existing `actual.ax` root and verifies one source identity across open, versioned edit, diagnostics, hover, close, and disk reload. The edited hover reports `300 USD`; closing restores the original disk contents.

## Validation

- `cargo test --workspace --offline`: 249 passed across 33 test binaries.
- `cargo clippy --workspace --all-targets --offline -- -D warnings`: passed.
- `cargo fmt --all -- --check`: passed.
- `git apply --check` for the follow-up against the multi-root main checkout: passed.

## Change size

The main multi-root patch adds 416 net production lines and 355 protocol-test lines. The file-root follow-up adds 7 net production lines and 127 test lines. Combined: 423 net production lines and 482 test lines.

`source/` contains the final versions of the three changed files. `SHA256SUMS` records their hashes. Build targets are intentionally excluded from this package.
