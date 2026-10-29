import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { build, createServer, preview } from 'vite';
import { localRemote } from './git-server.mjs';

const root = resolve(process.env.AXIOM_WEB_ROOT || fileURLToPath(new URL('..', import.meta.url)));
const expectLoss = process.argv.includes('--expect-loss');
const production = process.argv.includes('--production');
const output = process.env.AXIOM_GIT_TEST_OUTPUT;
const initial = 'account checking : bank\nopening 2026-01-01\n  checking 100 USD\n';
const edited = initial + '2026-01-02 checking -> shop 7 USD "Worker-only edit"\n';
const credentials = { username: 'axiom-test', token: 'local-test-token' };
const remote = await localRemote(initial, credentials);
let app;
if (production) {
  const outDir = resolve(remote.directory, 'app');
  const observer = '\0axiom-git-observer';
  await build({
    root,
    plugins: [
      {
        name: 'git-test-observer',
        resolveId: (id) => (id === 'git-observer' ? observer : null),
        load: (id) =>
          id === observer
            ? `export { readSources, state } from ${JSON.stringify(resolve(root, 'src/git.js'))};`
            : null,
      },
    ],
    build: {
      outDir,
      emptyOutDir: true,
      rollupOptions: {
        preserveEntrySignatures: 'strict',
        input: { app: resolve(root, 'index.html'), inspect: 'git-observer' },
        output: { entryFileNames: 'assets/[name].js' },
      },
    },
  });
  app = await preview({ root, build: { outDir }, preview: { host: '127.0.0.1', port: 0 } });
} else {
  app = await createServer({ root, server: { host: '127.0.0.1', port: 0 } });
  await app.listen();
}
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
  headless: true,
  args: ['--no-sandbox', '--disable-dev-shm-usage'],
});
const evidence = {
  expectedLoss: expectLoss,
  production,
  steps: [],
  requests: remote.requests,
  pageErrors: [],
  externalRequests: [],
};
let page;
try {
  const context = await browser.newContext();
  await context.route('**/*', (route) => {
    if (new URL(route.request().url()).hostname === '127.0.0.1') return route.continue();
    evidence.externalRequests.push(route.request().url());
    return route.abort();
  });
  page = await context.newPage();
  page.on('pageerror', (error) => evidence.pageErrors.push(error.message));
  await page.goto(`http://127.0.0.1:${app.httpServer.address().port}/`);
  await page.locator('#notice').filter({ hasText: 'Example book' }).waitFor();
  const repository = () =>
    page.evaluate(
      async (path) => {
        const repo = await import(path);
        const sources = await repo.readSources();
        return {
          dirty: await repo.state(),
          sources: sources.sort((a, b) => a.path.localeCompare(b.path)),
        };
      },
      production ? '/assets/inspect.js' : '/src/git.js',
    );
  const revision = () => page.locator('#revision').textContent();
  const openGit = () => page.locator('#git-open').click();
  const closeGit = () => page.locator('#git-close').click();
  const openEditor = async () => {
    await page.locator('#edit-open').click();
    const option = page.locator('#source-file option').filter({ hasText: /^axiom.ax$/ });
    await page.locator('#source-file').selectOption(await option.getAttribute('value'));
  };
  const workerText = async () => {
    await closeGit();
    await openEditor();
    const text = await page.locator('#source').inputValue();
    await page.getByRole('button', { name: 'Close editor', exact: true }).click();
    await openGit();
    return text;
  };
  const edit = async (text) => {
    const before = await revision();
    await closeGit();
    await openEditor();
    await page.locator('#source').fill(text);
    await page.locator('#apply').click();
    await page.waitForFunction(
      (value) => document.querySelector('#revision').textContent !== value,
      before,
    );
    await page.locator('#notice').filter({ hasText: 'Edit applied' }).waitFor();
    assert.equal(await page.locator('#source').inputValue(), text);
    await page.getByRole('button', { name: 'Close editor', exact: true }).click();
    await openGit();
  };
  const gitAction = async (button) => {
    const before = await page.evaluate(() => ({
      notice: document.querySelector('#notice').textContent,
      state: document.querySelector('#git-state').textContent,
    }));
    await page.locator(button).click();
    await page.waitForFunction(
      (before) =>
        document.querySelector('#git-state').textContent !== before.state ||
        (document.querySelector('#notice').classList.contains('error') &&
          document.querySelector('#notice').textContent !== before.notice),
      before,
    );
    return page.evaluate(
      (before) => ({
        error:
          document.querySelector('#git-state').textContent === before.state
            ? document.querySelector('#notice').textContent
            : null,
        gitState: document.querySelector('#git-state').textContent,
      }),
      before,
    );
  };
  const pull = async (state) => {
    const result = await gitAction('#pull');
    return {
      worker: await workerText(),
      revision: await revision(),
      repository: await repository(),
      ...result,
      ...state,
    };
  };
  await openGit();
  await page.locator('#git-reopen').click();
  await page
    .locator('#notice.error')
    .filter({ hasText: 'No browser repository is saved yet' })
    .waitFor();
  await page.locator('#git-form input[name=url]').fill(remote.url);
  await page.locator('#git-form input[name=username]').fill(credentials.username);
  await page.locator('#git-form input[name=token]').fill(credentials.token);
  await page.locator('#git-form button[type=submit]').click();
  await page.waitForFunction(
    () =>
      document.querySelector('#git-state').textContent.includes('Cloned into browser storage') ||
      document.querySelector('#notice').classList.contains('error'),
  );
  assert.equal(
    await page.locator('#notice.error').count(),
    0,
    await page.locator('#notice').textContent(),
  );
  assert.deepEqual((await repository()).dirty, []);
  assert.equal(await page.locator('#git-form input[name=token]').inputValue(), '');
  assert.equal(await workerText(), initial);
  const initialRevision = await revision();
  const initialHead = remote.head();
  await edit(edited);
  const editedRevision = await revision();
  assert.notEqual(editedRevision, initialRevision);
  assert.equal((await repository()).sources.find((s) => s.path === 'axiom.ax').text, initial);
  assert.deepEqual(
    (await repository()).dirty,
    [],
    'stored checkout is clean while worker edit is unsaved',
  );
  const beforePullRequests = remote.requests.length;
  const attempted = await pull({ name: 'unsaved pull', initialRevision, editedRevision });
  evidence.steps.push(attempted);
  if (expectLoss) {
    assert.equal(attempted.worker, initial);
    assert.equal(attempted.revision, initialRevision);
    assert.equal(attempted.error, null);
    assert.ok(remote.requests.length > beforePullRequests);
    console.log(
      'Reproduced: a clean stored checkout discarded the unsaved WASM worker edit on pull.',
    );
  } else {
    assert.equal(attempted.worker, edited);
    assert.equal(attempted.revision, editedRevision);
    assert.match(attempted.error, /Commit local edits before fetching/);
    assert.deepEqual(attempted.repository.dirty, ['axiom.ax']);
    assert.equal(attempted.repository.sources.find((s) => s.path === 'axiom.ax').text, edited);
    assert.equal(
      remote.requests.length,
      beforePullRequests,
      'dirty guard runs before network fetch',
    );
    assert.equal(remote.head(), initialHead);
    await closeGit();
    await openEditor();
    await page.locator('#undo').click();
    await page.waitForFunction(
      (value) => document.querySelector('#revision').textContent === value,
      initialRevision,
    );
    assert.equal(await page.locator('#source').inputValue(), initial);
    await page.locator('#redo').click();
    await page.waitForFunction(
      (value) => document.querySelector('#revision').textContent === value,
      editedRevision,
    );
    assert.equal(await page.locator('#source').inputValue(), edited);
    await page.getByRole('button', { name: 'Close editor', exact: true }).click();
    await openGit();
    await page.locator('#author').fill('Browser Git Test');
    await page.locator('#email').fill('browser@example.invalid');
    await page.locator('#commit').click();
    await page
      .locator('#git-state')
      .filter({ hasText: /^Committed / })
      .waitFor();
    assert.deepEqual((await repository()).dirty, []);
    await page.locator('#push').click();
    await page.locator('#git-state').filter({ hasText: 'Pushed commits' }).waitFor();
    assert.equal(remote.text(), edited);
    assert.notEqual(remote.head(), initialHead);
    evidence.steps.push({
      name: 'commit and push',
      remote: remote.head(),
      worker: await workerText(),
      repository: await repository(),
    });
    const advanced = edited + '2026-01-03 checking -> shop 11 USD "Remote advance"\n';
    const advancedHead = await remote.advance(advanced);
    const pulled = await pull({ name: 'remote fast-forward', remote: advancedHead });
    evidence.steps.push(pulled);
    assert.equal(pulled.error, null);
    assert.equal(pulled.worker, advanced);
    assert.notEqual(pulled.revision, editedRevision);
    assert.deepEqual(pulled.repository.dirty, []);
    const local = advanced + '2026-01-04 checking -> shop 3 USD "Local branch"\n';
    await edit(local);
    const localRevision = await revision();
    await page.locator('#commit').click();
    await page
      .locator('#git-state')
      .filter({ hasText: /^Committed / })
      .waitFor();
    const diverged = advanced + '2026-01-05 checking -> shop 5 USD "Remote branch"\n';
    const remoteHead = await remote.advance(diverged);
    const rejected = await pull({ name: 'divergent pull', remote: remoteHead });
    evidence.steps.push(rejected);
    assert.match(rejected.error, /fast.forward/i);
    assert.equal(rejected.worker, local);
    assert.equal(rejected.revision, localRevision);
    assert.deepEqual(rejected.repository.dirty, []);
    assert.equal(rejected.repository.sources.find((s) => s.path === 'axiom.ax').text, local);
    assert.equal(remote.text(), diverged);
    const pushed = await gitAction('#push');
    assert.match(pushed.error, /fast.forward|reject/i);
    assert.equal(await workerText(), local);
    assert.equal(await revision(), localRevision);
    assert.equal(remote.head(), remoteHead);
    assert.equal(remote.text('README.md'), 'Keep non-ledger repository files.\n');
    evidence.steps.push({
      name: 'divergent push',
      error: await page.locator('#notice').textContent(),
      remote: remote.head(),
      worker: await workerText(),
      repository: await repository(),
    });
    const stored = await repository();
    const requestCount = remote.requests.length;
    await closeGit();
    await page.locator('#files').setInputFiles({
      name: 'unrelated.ax',
      mimeType: 'text/plain',
      buffer: Buffer.from('account elsewhere : bank\n'),
    });
    await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
    await openGit();
    assert.equal(await page.locator('#git-sync').isHidden(), true);
    await page.locator('#commit').dispatchEvent('click');
    await page
      .locator('#notice.error')
      .filter({ hasText: 'Open the browser repository before synchronizing' })
      .waitFor();
    assert.deepEqual(await repository(), stored);
    assert.equal(remote.requests.length, requestCount);
    assert.equal(remote.head(), remoteHead);
    await page.locator('#git-reopen').click();
    await page.locator('#notice').filter({ hasText: 'Opened the repository saved' }).waitFor();
    assert.equal(await page.locator('#git-sync').isVisible(), true);
    assert.equal(await workerText(), local);
    assert.deepEqual(await repository(), stored);
    assert.ok(remote.requests.some((request) => request.status === 401));
    assert.ok(
      remote.requests.some(
        (request) => request.path.endsWith('/git-receive-pack') && request.authenticated,
      ),
    );
    evidence.steps.push({ name: 'local files detach repository actions', preserved: true });
    console.log(
      'Real browser Git passed: authenticated clone and sync, worker edits, undo/redo, fast-forward, divergence and local-file isolation.',
    );
  }
  assert.deepEqual(evidence.pageErrors, []);
  assert.deepEqual(evidence.externalRequests, []);
  if (output) {
    await mkdir(output, { recursive: true });
    await page.screenshot({
      path: resolve(
        output,
        expectLoss ? 'before.png' : production ? 'after-production.png' : 'after.png',
      ),
      fullPage: true,
    });
  }
} finally {
  if (output) {
    await mkdir(output, { recursive: true });
    if (page) {
      evidence.notice = await page.locator('#notice').textContent();
      evidence.gitState = await page.locator('#git-state').textContent();
    }
    await writeFile(
      resolve(
        output,
        expectLoss ? 'before.json' : production ? 'after-production.json' : 'after.json',
      ),
      JSON.stringify(evidence, null, 2) + '\n',
    );
  }
  await browser.close();
  if (app.close) await app.close();
  else await new Promise((resolve) => app.httpServer.close(resolve));
  await remote.close();
}
