import { chromium } from 'playwright-core';
import { createServer, preview } from 'vite';
import { fileURLToPath } from 'node:url';
import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
const root = fileURLToPath(new URL('..', import.meta.url));
const production = process.argv.includes('--production');
const app = production
  ? await preview({ root, preview: { host: '127.0.0.1', port: 0 } })
  : await createServer({ root, server: { host: '127.0.0.1', port: 0 } });
if (!production) await app.listen();
let browser;
try {
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
    headless: true,
    args: ['--no-sandbox', '--disable-dev-shm-usage'],
  });
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.addInitScript(() => {
    const NativeWorker = window.Worker;
    window.ledgerCalls = [];
    window.ledgerReplies = [];
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        this.addEventListener('message', (event) => window.ledgerReplies.push(event.data.id));
      }
      postMessage(message, ...args) {
        window.ledgerCalls.push(message);
        return super.postMessage(message, ...args);
      }
    };
  });
  const idle = () =>
    page.waitForFunction(() =>
      window.ledgerCalls.every((call) => window.ledgerReplies.includes(call.id)),
    );
  const date = async (value) => {
    await page.locator('#today').fill(value);
    await page.locator('#today').dispatchEvent('change');
    await idle();
  };
  const amount = async (value) =>
    page.waitForFunction(
      (value) =>
        [...document.querySelectorAll('#results tbody tr')].some(
          (row) =>
            row.cells[0]?.textContent === 'checking' && row.textContent.includes(`${value} USD`),
        ),
      value,
    );
  await page.goto(`http://127.0.0.1:${app.httpServer.address().port}/`);
  await page.locator('#notice').filter({ hasText: 'Example book' }).waitFor();
  const source = await readFile(
    new URL('../../crates/kernel/tests/fixtures/date-views.ax', import.meta.url),
    'utf8',
  );
  await page
    .locator('#files')
    .setInputFiles({ name: 'date.ax', mimeType: 'text/plain', buffer: Buffer.from(source) });
  await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  await page.locator('#views button[data-view=balance]').click();
  await idle();
  await date('2026-01-31');
  await amount('820');
  const original = await page.locator('#revision').textContent();
  const initializations = await page.evaluate(
    () => window.ledgerCalls.filter((call) => call.method === 'initialize').length,
  );
  await date('2026-02-15');
  assert.equal(await page.locator('#revision').textContent(), original);
  assert.equal(await page.locator('#attention .warning').count(), 1);
  await page.locator('#edit-open').click();
  await page.locator('#source').fill(source.replace('merchant 20 USD', 'merchant 40 USD'));
  await page.locator('#apply').click();
  await page.locator('#notice').filter({ hasText: 'Edit applied' }).waitFor();
  const edited = await page.locator('#revision').textContent();
  assert.notEqual(edited, original);
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await date('2026-03-02');
  await amount('780');
  assert.equal(await page.locator('#revision').textContent(), edited);
  await page.locator('#edit-open').click();
  assert.ok((await page.locator('#source').inputValue()).includes('merchant 40 USD'));
  await page.locator('#undo').click();
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent === revision,
    original,
  );
  await amount('800');
  assert.ok((await page.locator('#source').inputValue()).includes('merchant 20 USD'));
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await date('2026-02-15');
  await page.locator('#edit-open').click();
  await page.locator('#redo').click();
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent === revision,
    edited,
  );
  assert.ok((await page.locator('#source').inputValue()).includes('merchant 40 USD'));
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await date('2026-03-02');
  await amount('780');
  assert.equal(
    await page.evaluate(
      () => window.ledgerCalls.filter((call) => call.method === 'initialize').length,
    ),
    initializations,
    'date changes must not recreate Ledger or compile/reload sources',
  );
  assert.ok(
    await page.evaluate(() => window.ledgerCalls.some((call) => call.method === 'set_date')),
  );
  const lots = await readFile(
    new URL('../../crates/kernel/tests/fixtures/lots/valuation.ax', import.meta.url),
    'utf8',
  );
  const beforeLots = await page.locator('#revision').textContent();
  await page
    .locator('#files')
    .setInputFiles({ name: 'valuation.ax', mimeType: 'text/plain', buffer: Buffer.from(lots) });
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent !== revision,
    beforeLots,
  );
  await page.locator('#views button[data-view=lots]').click();
  await date('2026-01-31');
  const parcel = (account) =>
    page.locator('#results tbody').evaluate((body, account) => {
      const row = [...body.rows].find((row) => row.cells[0].textContent === account);
      return [...row.cells].map((cell) => cell.textContent);
    }, account);
  assert.deepEqual((await parcel('broker')).slice(5), ['20 USD', '10 USD', '1y30d', 'long', '—']);
  assert.deepEqual((await parcel('unpriced')).slice(5, 7), ['—', '—']);
  assert.equal((await parcel('client'))[9], '^invoice');
  const lotRevision = await page.locator('#revision').textContent();
  await date('2026-02-28');
  assert.deepEqual((await parcel('broker')).slice(5, 9), ['24 USD', '14 USD', '1y1m27d', 'long']);
  assert.equal(await page.locator('#revision').textContent(), lotRevision);
  await page.locator('#filter').fill('broker');
  await page.waitForFunction(() => document.querySelectorAll('#results tbody tr').length === 1);
  assert.equal((await parcel('broker'))[5], '24 USD');
  assert.deepEqual(errors, []);
  console.log(
    'Browser date flow passed: unchanged revisions, dated properties/checks, edit history, typed lot durations, dated valuation, unavailable prices and filtering.',
  );
} finally {
  await browser?.close();
  await app.close();
}
