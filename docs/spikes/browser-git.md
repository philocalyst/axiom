# Browser Git pull preservation

The browser now protects accepted ledger edits before pulling. The pull handler
writes the worker's current authored sources through the existing `writeSources`
boundary, then uses the existing Git status/dirty guard. An unsaved worker edit
becomes an uncommitted checkout edit, so pull rejects it before fetching. The
worker is never reinitialized on that rejection; its text, revision and undo/redo
history remain intact. No second dirty-state cache or new production API is added.

The core fix is one line in `web/src/main.js`. Real Git testing also found a
prerequisite runtime failure: the locked isomorphic-git browser build throws
`Missing Buffer dependency` during clone. `git.js` now imports the existing
`buffer` package and supplies its global when absent. Buffer 6.0.3 was already in
the lockfile transitively; it is now an explicit dependency. These are the only
three added production JavaScript lines. The package script and lockfile record
the dependency and browser integration command.

## Reproduction and observed behavior

The unchanged original web snapshot is under `baseline/web`. Its actual clone
attempt reaches native Git remote discovery, then reports the missing Buffer
error; `evidence/missing-buffer.*` records that failure. `clone-ready/web` adds
only the Buffer prerequisite, leaving the old pull handler intact. This allows
the requested loss to be reproduced without replacing Git, its filesystem, the
worker or the remote.

The same browser test then runs against the fixed candidate:

| Action | Observed result |
| --- | --- |
| Clone | Real native Git objects are fetched into real LightningFS; the real WASM worker opens the authored sources. |
| Apply a 7 USD source edit without saving or committing | Worker revision/text change while stored checkout and Git status remain clean at the initial source. |
| Pull on clone-ready baseline | Pull succeeds, reloads the stored initial source, discards the 7 USD worker edit and resets its revision. |
| Pull on fixed candidate | Current worker sources are written first; dirty check rejects before any additional HTTP request. Worker revision/text remain unchanged and undo/redo still work. |
| Commit and push | Browser commit reaches the temporary native bare remote over smart HTTP. Native `git show` reads exactly the worker-authored source. |
| Advance remote natively, then pull | Native Git appends an 11 USD entry and pushes. Browser fast-forwards, loads both local and remote entries, changes worker revision and leaves the checkout clean. |
| Commit a local 3 USD branch; independently push a remote 5 USD branch | Pull rejects non-fast-forward history and preserves worker text/revision and the clean local committed checkout. Remote source stays on its own branch. |
| Push the divergent local branch | Push rejects; local worker/checkout and remote history remain unchanged. No force or merge is attempted. |

Repository snapshots include a second authored source, and the test checks that
a non-ledger README survives. Fetching divergence can update remote-tracking metadata; the assertions
concern the local authored tree, worker state and remote branch, not byte equality
of all `.git` metadata. Unapplied textarea drafts and concurrent tabs are outside
this bounded accepted-worker-edit check.

## Actual browser and Git evidence

`test/git-server.mjs` creates private temporary native repositories and serves
native `git http-backend` on an ephemeral `127.0.0.1` port. Its local bare remote
allows receive-pack so successful browser pushes are real writes. Native Git
creates remote advances and reads back pushed blobs. The fixture cleans up its
repositories and listeners afterward. No existing repository or external remote
is used; no credentials are supplied. Browser routing rejects requests outside
loopback, and both passing traces record no external requests or page errors.

`test/browser-git.mjs` uses Chromium, actual isomorphic-git and LightningFS, and
the actual copied WASM package through the real application worker. It drives the
existing UI. Repository inspection calls existing `readSources` and `state`;
there are no mock Git, FS, worker or ledger implementations.

Both development-server and **built-bundle** workflows pass. The built test adds
a test-only read-only observer entry that re-exports those existing Git functions
from the same bundled module instance. It does not change production source or
the normal build. The ordinary production build also passes without that entry.

The whole source/proof package was executed from its relocated relative paths.
`results/` contains the final before, after and built-bundle screenshots, source
snapshots, worker revisions, native remote commit IDs and real smart-HTTP request
transcripts. The initial and exploratory evidence is retained separately under
`evidence/`.

## Verification

- Reproduced actual source loss on the prerequisite-only baseline using the final test.
- Passed the complete real browser Git workflow in development and built modes.
- Passed normal `npm run build` and `npm run format:check`.
- Passed the pure web/model and real WASM tests.
- Passed the copied baseline's complete `npm test` suite (three test files), including the
  10,000-record and other import comparisons, with copied existing native/pure
  helper executables and copied statement fixtures in the expected layout.
- Passed a read-only apply check against current main with `--directory=rewrite`.

The standalone web copy initially lacked the native executable/fixture layout
required by the existing import parity test. The complete suite was then run in
the correct isolated layout using copied tools; no Rust build was performed.
Hashes of those optional native tools are retained. They are not needed for the
browser Git proof and are not included as unrelated binary build outputs.

The copied WASM package remains byte-identical to the supplied verified snapshot:

```text
axiom_web_bg.wasm
4d1bdc53e78cae85ffc43f1ed95b0b9109d06419f462a72cffa619a45a60ed71
```

It is 2,604,726 bytes. No WASM regeneration or Rust compilation was needed.
The test used Node 24.19.0, Chromium 154.0.8037.57, Git 2.52.0, isomorphic-git
1.44.4, LightningFS 4.10.3, Buffer 6.0.3, Vite 7.3.7 and Playwright core 1.64.1.

## Scope, source and reproduction

The focused patch changes six files: three production JavaScript lines, two
package-script/dependency lines, one lockfile line, and 421 browser/backend test
lines. It changes neither the existing formatter variants nor their evidence.
The pull hunk is far from the editor's formatter-button integration. Main and
original source trees were read-only; only private test repositories were
committed or pushed, then removed.

The archive includes original, prerequisite-only and fixed web sources, all copied
WASM bindings/binary files, lockfiles, statement fixtures, test sources, hashes,
screenshots and raw results. It excludes `node_modules`, generated `dist` and
unrelated native executables. Source dependencies and fixture paths are relative.

```sh
AXIOM_NODE_MODULES=/path/to/existing/locked/node_modules ./reproduce.sh
```

The script copies that dependency tree into its own candidate. Without the
variable it uses `npm ci`; registry access may then be needed. Running the tests
themselves needs Node, Git with `http-backend`, and Chromium. Set `CHROMIUM_PATH`
when it is elsewhere. Loopback listener/browser permissions are required in a
sandbox. The complete native import parity suite additionally runs when compatible
`AXIOM_NATIVE_BIN` and `AXIOM_PURE_IMPORT_BIN` paths are supplied; the default
browser/WASM proof needs no Rust tools or native application build.

Exports:

- `axiom-browser-git.patch`: complete focused change and tests, relative to rewrite.
- `axiom-browser-git-pull-only.patch`: only the one-line pull preservation change.
- `axiom-browser-git-runtime.patch`: only the Buffer prerequisite and dependency.
- `axiom-browser-git-report.md` and `axiom-browser-git-proof.tar.gz`.

## Main integration

The focused patch applies after the browser draft formatter. Main reran both development and built-bundle workflows with its newly regenerated combined WASM; both pass. The normal build and Prettier check pass. The original archive retains the earlier isolated WASM and its explicitly recorded hash; it is not claimed to contain the later main bundle. The [portable proof](../evidence.md#browser-git-source-tar-gz) is SHA-256 `18bdca150da547d31cdf734f52a55f2572dc2ef3a769a070da4097738261e9da`.
