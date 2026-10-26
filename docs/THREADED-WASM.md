# Optional threaded WASM build

The normal web build stays serial and uses the repository's pinned stable compiler. An optional build uses wasm-bindgen-rayon and the same Rust kernel, with a serial artifact retained for hosts without shared memory. The Ledger methods and JSON formats are unchanged.

Install the separate pinned toolchain, then build both artifacts:

```sh
rustup toolchain install nightly-2026-10-25 --profile minimal --component rust-src
AXIOM_WEB_THREADS=1 scripts/build-web.sh
```

The script rebuilds the threaded standard library, enables atomics/bulk memory/SIMD, and supplies the shared-memory, imported-memory and TLS exports required by the pinned compiler and wasm-bindgen. It does not change the default compiler. `AXIOM_THREAD_TOOLCHAIN`, `AXIOM_THREAD_RUSTUP_HOME` and `AXIOM_THREAD_TARGET_DIR` can select an isolated toolchain and target directory. Build intermediates belong on a volume with enough space for the compiler, rebuilt standard library and both targets.

The build emits the ordinary serial package in `web/pkg` and an unbundled threaded package in `web/public/pkg-threads`. Vite copies the latter into `dist`. Keeping the adapter's no-bundler package intact preserves its module and worker URLs in both production and standalone embedding. Do not discard its `snippets` directory.

The repository includes a portable end-to-end check:

```sh
cargo build --release -p axiom --bin axiom --locked
AXIOM_NATIVE_BIN="$PWD/target/release/axiom" npm --prefix web run test:threads
```

It captures freshly compared native/serial results, replays them with real two- and four-worker pools, checks direct embedding, and builds temporary production bundles at `/` and `/ledger/`. Both isolation and serial fallback must match native and terminate all worker targets. Captures and temporary bundles are removed afterwards. `CHROMIUM_PATH` selects a browser; the test uses loopback servers and rejects remote imports.

The app enables thread selection only when built with `AXIOM_WEB_THREADS=1`. Its ledger worker checks browser isolation and actual WASM thread support, initializes a pool of up to four workers, and only then constructs a Ledger. Unsupported hosts use the existing serial package. For development, set both `AXIOM_WEB_THREADS=1` and `VITE_AXIOM_THREADS=1` when starting Vite.

## Hosting and embedding

The page must be a secure context and return these response headers:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

Vite development and preview supply them when `AXIOM_WEB_THREADS=1`. A production host must configure them independently; files in `dist` cannot set HTTP headers by themselves. Cross-origin resources still need appropriate CORS/CORP responses. If a CSP is present, it must permit the adapter's blob workers. An iframe embedder must also permit cross-origin isolation. A host that cannot supply isolation uses serial fallback.

For direct embedding, load the selected package and initialize its pool before constructing any Ledger:

```js
import init, { initThreadPool, Ledger } from './pkg-threads/axiom_web.js';
await init();
await initThreadPool(2);
const ledger = new Ledger('2026-04-01');
ledger.load(JSON.stringify([{ path: 'book.ax', text: source }]));
```

Choose the ordinary `pkg/axiom_web.js` package when isolation/thread support is unavailable; that package needs only `await init()`. The pool belongs to the module/worker, not one Ledger. Freeing a Ledger does not destroy a global pool. The app cancels by terminating its owner worker and recreating it; its pool children terminate with that owner. Active threaded termination can be delayed: the isolated Chromium proof took about 3.4 seconds to remove all worker targets, whereas idle termination was immediate. This is an observed cost, not a timeout guarantee.

## Work that can run concurrently

The causal financial continuation remains sequential. Source parsing and sparse-unit inference retain the existing Rayon implementation. Independent statistical forecast samples may use borrowed mutable path slices in Rayon; seed derivation, category order, monthly rounding and the final ordered summary remain unchanged. Sampling batches below 1024 paths or 4096 category draws use the serial sampling loop; parallel chunks contain at least 64 paths. Pool startup and additional stacks have a real cost, so deterministic/small books need not benefit.

The adapter currently uses a deprecated but supported initializer form in its child-worker helper with wasm-bindgen 0.2.129. This combination is pinned and must be retested when either dependency or the nightly toolchain changes.
