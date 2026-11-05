import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';
import { createServer, preview } from 'vite';
import { fileURLToPath } from 'node:url';
import { checkStatementImport } from './browser-import.mjs';
import { checkEditor, installEditorProbe } from './browser-editor.mjs';
import { checkGoals } from './browser-goals.mjs';
import { checkPlanning } from './browser-planning.mjs';
let app;
let address = process.env.AXIOM_TEST_URL;
if (!address) {
  const root = fileURLToPath(new URL('..', import.meta.url));
  app = process.argv.includes('--production')
    ? await preview({ root, preview: { host: '127.0.0.1', port: 0 } })
    : await createServer({ root, server: { host: '127.0.0.1', port: 0 } });
  if (!process.argv.includes('--production')) await app.listen();
  address = `http://127.0.0.1:${app.httpServer.address().port}/`;
}
let browser;
try {
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
    headless: true,
    args: ['--no-sandbox', '--disable-dev-shm-usage'],
  });
  const page = await browser.newPage({
    viewport: { width: 1440, height: 1000 },
  });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await installEditorProbe(page);
  await page.goto(address);
  await page.locator('#notice').filter({ hasText: 'Example book' }).waitFor({ timeout: 30000 });
  assert.deepEqual(await page.locator('#results tbody tr td:first-child').allTextContents(), [
    'checking',
    'savings',
    'Money in hand',
    'Available to spend',
  ]);
  await page.getByRole('button', { name: 'Edit source', exact: true }).click();
  await page.locator('#editor').waitFor({ state: 'visible' });
  const source = await page.locator('#source').inputValue();
  assert.ok(source.includes('account checking : bank'));
  const library = await page
    .locator('#source-file option')
    .filter({ hasText: '@systems/std.ax' })
    .getAttribute('value');
  await page.locator('#source-file').selectOption(library);
  assert.equal(await page.locator('#source').getAttribute('readonly'), '');
  assert.equal(await page.locator('#apply').isDisabled(), true);
  assert.equal(await page.locator('#format-source').isDisabled(), true);
  assert.ok((await page.locator('#source').inputValue()).includes('system std'));
  await page.locator('#source-file').selectOption('0');
  assert.equal(await page.locator('#apply').isEnabled(), true);
  assert.equal(await page.locator('#format-source').isEnabled(), true);
  const today = await page.locator('#today').inputValue();
  await page.locator('#source').fill(`${source}\n${today}   checking ->   market 1 USD\n`);
  await page.getByRole('button', { name: 'Format draft', exact: true }).click();
  await page.waitForFunction(
    (day) => document.querySelector('#source').value.endsWith(`${day} checking -> market 1 USD\n`),
    today,
  );
  assert.equal(await page.locator('#results tbody tr').count(), 4);
  await page.locator('#consequences').waitFor({ state: 'visible' });
  const currentBalances = await page.locator('#current-balance tbody').innerText();
  const draftBalances = await page.locator('#draft-balance tbody').innerText();
  assert.notEqual(currentBalances, draftBalances);
  await page.locator('#source-file').selectOption(library);
  assert.equal(await page.locator('#consequences').isHidden(), true);
  await page.locator('#source-file').selectOption('0');
  await page.locator('#source').fill(`${source}\n${today} checking -> market 1 USD\n`);
  await page.locator('#consequences').waitFor({ state: 'visible' });
  assert.equal(await page.locator('#current-balance tbody').innerText(), currentBalances);
  assert.equal(await page.locator('#draft-balance tbody').innerText(), draftBalances);
  await page.getByRole('button', { name: 'Apply drafts', exact: true }).click();
  await page.locator('#notice').filter({ hasText: 'Edit applied' }).waitFor();
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await page.locator('#zoom').evaluate((input) => {
    input.value = '1000';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await page.locator('#views button[data-view=register]').click();
  await page.locator('#view-title').filter({ hasText: 'Register' }).waitFor();
  assert.ok((await page.locator('#results tbody tr').count()) >= 4);
  await page.locator('#views button[data-view=flow]').click();
  await page.locator('#view-title').filter({ hasText: 'Flow' }).waitFor();
  await page.locator('#recognition').selectOption('cash');
  await page.locator('#recognition').selectOption('accrual-rounded');
  assert.ok((await page.locator('#results tbody tr').count()) > 0);
  await page.locator('#views button[data-view=forecast]').click();
  await page.locator('#paths').fill('8');
  await page.getByRole('button', { name: 'Project', exact: true }).click();
  await page.locator('#forecast-dialog').waitFor({ state: 'hidden' });
  assert.match(await page.locator('#notice').textContent(), /Forecast path count: 8/);
  assert.ok((await page.locator('#results tbody tr').count()) > 0);
  assert.equal(await page.locator('#views button.active').textContent(), 'Horizon');
  await checkStatementImport(page);
  await checkEditor(page);
  await checkGoals(page);
  await checkPlanning(page);
  assert.deepEqual(errors, []);
  await page.screenshot({ path: '/tmp/axiom-web.png', fullPage: true });
  console.log(
    'Browser smoke passed: WASM worker, draft formatting, multi-document analysis/navigation/signatures, stale response guards, zoom, register, recognition, forecast, statement review/apply/undo, duplicate and conflict handling.',
  );
} finally {
  await browser?.close();
  await app?.close();
}
