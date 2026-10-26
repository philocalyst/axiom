// Prerequisites: release CLI, web/pkg, web/public/pkg-threads, and npm dependencies.
// No downloads or development server: serve only compiled assets on loopback.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFile, mkdtemp, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const web = fileURLToPath(new URL('../', import.meta.url));
const root = path.dirname(web);
const directory = fileURLToPath(new URL('./', import.meta.url));
const environment = Object.freeze({ ...process.env });
const binary = environment.AXIOM_NATIVE_BIN || path.join(root, 'target/release/axiom');
const temporary = await mkdtemp(path.join(tmpdir(), 'axiom-threads-'));
const forecastJSON = '{"until":20818,"paths":4096,"seed":9007199254740993,"infer":true}';
let browser;
const servers = new Set();

function command(binary, args, env = environment, cwd = web) {
  const result = spawnSync(binary, args, {
    cwd,
    env,
    encoding: 'utf8',
    timeout: 120000,
    maxBuffer: 16 * 1024 * 1024,
  });
  assert.equal(result.status, 0, `${binary}: ${result.error || result.stderr || result.stdout}`);
  return result.stdout;
}

async function serve(routes, isolated, requests = [], shell = false) {
  const server = createServer(async (request, response) => {
    try {
      const pathname = new URL(request.url, 'http://localhost').pathname;
      requests.push(pathname);
      if (isolated) {
        response.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
        response.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
      }
      if (shell && pathname === '/') {
        response.setHeader('Content-Type', 'text/html');
        return response.end('<!doctype html><title>Axiom embedding test</title>');
      }
      const route = routes.find(([prefix]) => pathname.startsWith(prefix));
      if (!route) throw new Error(`unexpected route: ${pathname}`);
      const [prefix, directory] = route;
      const file = path.resolve(
        directory,
        decodeURIComponent(pathname.slice(prefix.length)) || 'index.html',
      );
      if (!file.startsWith(`${path.resolve(directory)}${path.sep}`))
        throw new Error('outside static root');
      const type = file.endsWith('.wasm')
        ? 'application/wasm'
        : file.endsWith('.html')
          ? 'text/html'
          : file.endsWith('.css')
            ? 'text/css'
            : 'text/javascript';
      response.setHeader('Content-Type', type);
      response.end(await readFile(file));
    } catch (error) {
      response.statusCode = 404;
      response.end(String(error));
    }
  });
  servers.add(server);
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });
  return { server, url: `http://127.0.0.1:${server.address().port}` };
}

async function close(server) {
  server.closeAllConnections();
  await new Promise((resolve) => server.close(resolve));
  servers.delete(server);
}

async function deadline(promise) {
  let timer;
  try {
    return await Promise.race([
      promise,
      new Promise((_, reject) => {
        timer = setTimeout(
          () => reject(new Error('browser operation exceeded 120 seconds')),
          120000,
        );
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

try {
  const tracePath = path.join(temporary, 'cross-host.json');
  const parity = command(process.execPath, [path.join(directory, 'cross-host.mjs')], {
    ...environment,
    AXIOM_NATIVE_BIN: binary,
    AXIOM_TRACE_PATH: tracePath,
  });
  console.log(parity.trim());
  let calls = JSON.parse(await readFile(tracePath, 'utf8'));
  await rm(tracePath);
  assert.ok(calls.length > 0, 'parity capture must contain operations');
  const checked = calls.filter(({ method }) => !['new', 'free'].includes(method)).length;
  assert.ok(checked > 0, 'parity capture must contain return values');
  const fixturePath = path.join(root, 'crates/kernel/tests/fixtures/forecast-category-order.ax');
  const fixture = await readFile(fixturePath, 'utf8');
  const expected = JSON.parse(
    command(binary, [
      '-C',
      fixturePath,
      '--today',
      '2026-04-01',
      '--json',
      'forecast',
      '--until',
      '2026-12-31',
      '--paths',
      '4096',
      '--seed',
      '9007199254740993',
    ]),
  );
  const vite = path.join(
    path.dirname(createRequire(import.meta.url).resolve('vite/package.json')),
    'bin/vite.js',
  );
  const builds = [];
  for (const base of ['/', '/ledger/']) {
    const dist = path.join(temporary, base === '/' ? 'root' : 'ledger');
    command(process.execPath, [vite, 'build', '--base', base, '--outDir', dist], {
      ...environment,
      NODE_ENV: 'production',
      VITE_AXIOM_THREADS: '1',
    });
    builds.push({ base, dist });
  }
  browser = await chromium.launch({
    executablePath: environment.CHROMIUM_PATH || '/usr/bin/chromium',
    headless: true,
    args: ['--no-sandbox', '--disable-dev-shm-usage'],
  });
  // Any accidental remote import is rejected; the entire suite runs offline.
  const context = await browser.newContext();
  await context.route('**/*', (route) => {
    new URL(route.request().url()).hostname === '127.0.0.1' ? route.continue() : route.abort();
  });
  const cdp = await browser.newBrowserCDPSession();
  const workerTargets = async () =>
    (await cdp.send('Target.getTargets')).targetInfos.filter(({ type }) => type === 'worker');
  const idle = async () => {
    for (let i = 0; i < 500 && (await workerTargets()).length; i++) {
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    assert.equal((await workerTargets()).length, 0, 'all actor and Rayon workers terminate');
  };
  const embedded = await serve(
    [
      ['/test/', directory],
      ['/engine/threads/', path.join(web, 'public/pkg-threads')],
      ['/engine/serial/', path.join(web, 'pkg')],
    ],
    true,
    [],
    true,
  );
  for (const threads of [2, 4]) {
    const page = await context.newPage();
    try {
      await page.goto(embedded.url);
      const result = await deadline(
        page.evaluate(
          ({ calls, threads }) =>
            new Promise((resolve, reject) => {
              const worker = (window.replayWorker = new Worker('/test/threads-actor.mjs', {
                type: 'module',
              }));
              worker.onmessage = ({ data }) =>
                data.error ? reject(new Error(data.stack || data.error)) : resolve(data);
              worker.onerror = (event) => reject(new Error(event.message));
              worker.postMessage({
                calls,
                threads,
                engineURL: '/engine/threads/axiom_web.js',
              });
            }),
          { calls, threads },
        ),
      );
      assert.deepEqual(result, {
        threads,
        checked,
        operations: calls.length,
        exact: true,
      });
      assert.equal(
        (await workerTargets()).length,
        threads + 1,
        `${threads} real Rayon workers plus actor`,
      );
      await page.evaluate(() => window.replayWorker.terminate());
      await idle();
      console.log(
        `Thread replay passed: ${threads} workers, ${calls.length} operations, ${checked} return values.`,
      );
    } finally {
      await page.close();
    }
  }
  for (const threads of [0, 2]) {
    const page = await context.newPage();
    try {
      await page.goto(embedded.url);
      const actual = await deadline(
        page.evaluate(
          async ({ fixture, threads, forecastJSON }) => {
            const engine = await import(
              threads ? '/engine/threads/axiom_web.js' : '/engine/serial/axiom_web.js'
            );
            const exports = await engine.default();
            if (threads) await engine.initThreadPool(threads);
            const ledger = new engine.Ledger('2026-04-01');
            try {
              ledger.load(JSON.stringify([{ path: 'forecast-category-order.ax', text: fixture }]));
              return {
                shared: exports.memory.buffer instanceof SharedArrayBuffer,
                result: JSON.parse(ledger.forecast(forecastJSON)),
              };
            } finally {
              ledger.free();
            }
          },
          { fixture, threads, forecastJSON },
        ),
      );
      assert.deepEqual(actual.result, expected);
      assert.equal(actual.shared, Boolean(threads));
      assert.equal((await workerTargets()).length, threads);
    } finally {
      await page.close();
    }
    await idle();
  }
  await close(embedded.server);
  calls = undefined;
  for (const { base, dist } of builds) {
    for (const isolated of [true, false]) {
      const requests = [];
      const app = await serve([[base, dist]], isolated, requests);
      const page = await context.newPage();
      const errors = [];
      page.on('pageerror', (error) => errors.push(String(error)));
      try {
        await page.addInitScript(() => {
          const Native = window.Worker;
          window.Worker = class extends Native {
            constructor(url, options) {
              super(url, options);
              window.actualLedgerWorker ??= this;
              window.actualLedgerWorkerURL ??= String(url);
            }
          };
        });
        await page.goto(app.url + base);
        await page
          .locator('#notice')
          .filter({ hasText: 'Example book' })
          .waitFor({ timeout: 30000 });
        const actual = await deadline(
          page.evaluate(
            async ({ fixture, forecastJSON }) => {
              const worker = window.actualLedgerWorker;
              let id = -1000;
              const request = (method, ...args) =>
                new Promise((resolve, reject) => {
                  const wanted = --id;
                  const listener = ({ data }) => {
                    if (data.id !== wanted) return;
                    worker.removeEventListener('message', listener);
                    data.error ? reject(new Error(data.error)) : resolve(data.value);
                  };
                  worker.addEventListener('message', listener);
                  worker.postMessage({ id: wanted, method, args });
                });
              await request('initialize', '2026-04-01', [
                { path: 'forecast-category-order.ax', text: fixture },
              ]);
              return {
                isolated: self.crossOriginIsolated,
                cores: navigator.hardwareConcurrency || 2,
                url: window.actualLedgerWorkerURL,
                result: JSON.parse(await request('forecast', forecastJSON)),
              };
            },
            { fixture, forecastJSON },
          ),
        );
        assert.deepEqual(actual.result, expected);
        assert.equal(actual.isolated, isolated);
        assert.ok(new URL(actual.url).pathname.startsWith(`${base}assets/worker-`));
        // Production caps the pool at four and falls back on a single-core browser.
        const poolSize = isolated && actual.cores > 1 ? Math.min(4, actual.cores) : 0;
        assert.equal((await workerTargets()).length, poolSize + 1);
        assert.equal(
          requests.some((url) => url.startsWith(`${base}pkg-threads/snippets/`)),
          poolSize > 0,
        );
        assert.equal(requests.includes(`${base}pkg-threads/axiom_web_bg.wasm`), poolSize > 0);
        assert.deepEqual(errors, []);
        await page.evaluate(() => window.actualLedgerWorker.terminate());
        await idle();
        console.log(
          `Production ${base} passed: ${poolSize + 1} ${isolated ? 'isolated' : 'fallback'} workers, native-exact forecast, 0 idle workers.`,
        );
      } finally {
        await page.close();
        await close(app.server);
      }
    }
  }
  console.log('Standalone serial/threaded embedding passed with exact full-width seed.');
} finally {
  await browser?.close();
  for (const server of servers) await close(server);
  await rm(temporary, { recursive: true, force: true });
}
