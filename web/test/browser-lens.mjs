import { chromium } from 'playwright-core';
import { preview } from 'vite';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const app = await preview({
  root: fileURLToPath(new URL('..', import.meta.url)),
  preview: { host: '127.0.0.1', port: 0 },
});
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
  headless: true,
  args: ['--no-sandbox', '--disable-dev-shm-usage'],
});
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  await page.addInitScript(() => {
    const Original = window.Worker;
    window.__lensDates = [];
    window.Worker = class extends Original {
      constructor(...args) {
        super(...args);
        this.addEventListener('message', (event) => {
          if (event.data.id !== this.heldId) return;
          event.stopImmediatePropagation();
          window.__lensHeld = true;
          window.__releaseLens = () => {
            this.heldId = null;
            window.__lensHeld = false;
            this.dispatchEvent(new MessageEvent('message', { data: event.data }));
          };
        });
      }
      postMessage(message, ...rest) {
        if (message.method === 'query') {
          const query = JSON.parse(message.args[0]);
          if (query.view === 'why') {
            window.__lensDates.push(query.at);
            if (window.__holdLensOnce) {
              window.__holdLensOnce = false;
              this.heldId = message.id;
            }
          }
        }
        super.postMessage(message, ...rest);
      }
    };
  });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(`http://127.0.0.1:${app.httpServer.address().port}/`);
  await page.locator('#notice').filter({ hasText: 'Example book' }).waitFor({ timeout: 30000 });
  const today = await page.locator('#today').inputValue();
  const source = `use std\naccount cash : bank\naccount pocket : cash\n${today} cash <- client 11 USD\n${today} pocket <- client 7 USD\n${today} cash -> merchant 1 USD "pocket"\n`;
  await page
    .locator('#files')
    .setInputFiles({ name: 'lens-book.ax', mimeType: 'text/plain', buffer: Buffer.from(source) });
  await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  await page.locator('#results [data-noun="pocket"][data-namespace="value"]').click();
  await page.locator('#lens-title').filter({ hasText: 'value · pocket' }).waitFor();
  assert.equal(await page.locator('#editor').isVisible(), false);
  await page.locator('#lens-results [data-noun="cash"][data-namespace="kind"]').click();
  await page.locator('#lens-title').filter({ hasText: 'kind · cash' }).waitFor();
  const kindAmounts = await page.locator('#lens-results td.numeric').allTextContents();
  assert.ok(kindAmounts.includes('7 USD'));
  assert.ok(!kindAmounts.includes('11 USD'));
  await page.locator('#lens-results tr[data-file]').first().locator('td').first().click();
  await page.locator('#editor').waitFor({ state: 'visible' });
  assert.equal(await page.locator('#source').getAttribute('readonly'), '');
  assert.ok(
    (await page.locator('#source-file option:checked').textContent()).includes('@systems/std.ax'),
  );
  assert.equal(
    await page
      .locator('#source')
      .evaluate((e) => e.value.slice(e.selectionStart, e.selectionStart + 4)),
    'cash',
  );
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await page.getByRole('button', { name: 'Close Lens', exact: true }).click();
  await page.locator('#results [data-noun="cash"][data-namespace="value"]').click();
  await page.locator('#lens-title').filter({ hasText: 'value · cash' }).waitFor();
  const valueAmounts = await page.locator('#lens-results td.numeric').allTextContents();
  assert.ok(valueAmounts.includes('11 USD'));
  assert.ok(!valueAmounts.includes('7 USD'));
  await page.screenshot({
    path: process.env.AXIOM_LENS_SCREENSHOT || '/tmp/axiom-lens.png',
    fullPage: true,
  });
  await page.locator('#lens-results tr[data-file]').first().locator('td').first().click();
  await page.locator('#editor').waitFor({ state: 'visible' });
  assert.equal(await page.locator('#source').getAttribute('readonly'), null);
  assert.equal(
    await page
      .locator('#source')
      .evaluate((e) => e.value.slice(e.selectionStart, e.selectionStart + 4)),
    'cash',
  );
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await page.getByRole('button', { name: 'Close Lens', exact: true }).click();
  const later = new Date(Date.parse(`${today}T00:00:00Z`) + 10 * 86400000)
    .toISOString()
    .slice(0, 10);
  const previousRevision = await page.locator('#revision').textContent();
  await page.locator('#files').setInputFiles({
    name: 'dated-lens.ax',
    mimeType: 'text/plain',
    buffer: Buffer.from(
      `use std\naccount pocket : cash\n${today} pocket <- client 7 USD\n${later} pocket <- client 5 USD\n`,
    ),
  });
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent !== revision,
    previousRevision,
  );
  await page
    .locator('#results [data-noun="cash"][data-namespace="value"]')
    .waitFor({ state: 'detached' });
  await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  await page.waitForFunction(() =>
    document.querySelector('#results').textContent.includes('7 USD'),
  );
  const sourceRevision = await page.locator('#revision').textContent();
  await page.evaluate(() => {
    window.__holdLensOnce = true;
  });
  await page.locator('#results [data-noun="pocket"]').click();
  await page.waitForFunction(() => window.__lensHeld);
  await page.locator('#today').fill(later);
  await page.locator('#today').dispatchEvent('change');
  await page.waitForFunction(() =>
    document.querySelector('#results').textContent.includes('12 USD'),
  );
  assert.equal(await page.locator('#revision').textContent(), sourceRevision);
  await page.evaluate(async () => {
    window.__releaseLens();
    await Promise.resolve();
    await Promise.resolve();
  });
  assert.equal(await page.locator('#lens').isVisible(), false);
  await page.locator('#results [data-noun="pocket"]').click();
  await page.locator('#lens').waitFor({ state: 'visible' });
  assert.ok((await page.locator('#lens-results td.numeric').allTextContents()).includes('5 USD'));
  const requests = await page.evaluate(() => window.__lensDates);
  assert.equal(requests.at(-2), Date.parse(`${today}T00:00:00Z`) / 86400000);
  assert.equal(requests.at(-1), Date.parse(`${later}T00:00:00Z`) / 86400000);
  assert.deepEqual(errors, []);
  console.log(
    'Production Lens passed: borrowed noun wire, value -> kind traversal, namespace collision separation, exact authored/readonly declaration navigation, date-bound requests and stale same-revision date response rejection.',
  );
} finally {
  await browser.close();
  await app.close();
}
