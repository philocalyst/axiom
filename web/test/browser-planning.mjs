import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { unzipSync, strFromU8 } from 'fflate';

export async function checkPlanning(page) {
  const base = await readFile(
    new URL('../../crates/kernel/tests/fixtures/planning-product.ax', import.meta.url),
    'utf8',
  );
  await page.locator('#notice').evaluate((node) => {
    node.textContent = '';
  });
  await page.locator('#files').setInputFiles([
    { name: 'a.ax', mimeType: 'text/plain', buffer: Buffer.from(base) },
    { name: 'b.ax', mimeType: 'text/plain', buffer: Buffer.from('entity other\n') },
  ]);
  await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  await page.locator('#today').fill('2026-01-31');
  await page.locator('#today').dispatchEvent('change');
  await page.locator('#views [data-view=planning]').click();
  const living = () =>
    page
      .locator('[data-plan-edit]')
      .filter({ has: page.getByRole('heading', { name: 'Living', exact: true }) });
  await living().waitFor();
  await page.screenshot({ path: '/tmp/axiom-planning-spike/spend-keep.png', fullPage: true });
  const originalRevision = await page.locator('#revision').textContent();
  const source = page.locator('#source');
  const close = () => page.getByRole('button', { name: 'Close editor', exact: true }).click();
  const ready = () =>
    page.locator('#preview').filter({ hasText: 'This draft has no diagnostics.' }).waitFor();
  const select = async (path) =>
    page
      .locator('#source-file')
      .selectOption(
        await page.getByRole('option', { name: path, exact: true }).getAttribute('value'),
      );
  const compare = async () => {
    await page.locator('#draft-until').fill('2026-03-31');
    await page.locator('#project-drafts').click();
    await page.locator('#draft-forecast tbody tr').last().waitFor();
  };
  const apply = async () => {
    await page.locator('#notice').evaluate((node) => {
      node.textContent = '';
    });
    await page.locator('#apply').click();
    await page.locator('#notice').filter({ hasText: 'Edit applied.' }).waitFor();
  };
  await living().locator('input[name=monthly]').fill('900');
  await living().getByRole('button', { name: 'Review amount', exact: true }).click();
  await ready();
  assert.match(await source.inputValue(), /2026-01-31 plans\/living now monthly 900 USD/);
  await compare();
  assert.deepEqual(
    await page.locator('#draft-forecast tbody tr').last().locator('td').allTextContents(),
    ['2026-03-31', '2200 USD', '2200 USD', '7100.00 USD', '7300.00 USD'],
  );
  assert.match(await page.locator('#draft-forecast').textContent(), /270000 USD/);
  assert.equal(await page.locator('#revision').textContent(), originalRevision);
  await select('b.ax');
  await source.fill('entity other\n// Other project draft 🦀\n');
  await ready();
  await apply();
  await close();
  assert.equal(await living().locator('input[name=monthly]').inputValue(), '900');
  const download = page.waitForEvent('download');
  await page.locator('#save').click();
  const archive = unzipSync(await readFile(await (await download).path()));
  assert.match(strFromU8(archive['a.ax']), /now monthly 900 USD/);
  assert.match(strFromU8(archive['b.ax']), /Other project draft 🦀/);
  await page.locator('#edit-open').click();
  await page.locator('#undo').click();
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent === revision,
    originalRevision,
  );
  await select('b.ax');
  assert.equal(await source.inputValue(), 'entity other\n');
  await select('a.ax');
  assert.equal(await source.inputValue(), base);
  await close();

  // A newly appended line still runs before the pre-existing residual route.
  await page.locator('#plan-open').click();
  const form = page.locator('#plan-form');
  await form.locator('[name=caption]').fill('Added spending');
  await form.locator('[name=monthly]').fill('25');
  await form.locator('[name=party]').fill('merchant');
  await form.locator('[name=on]').fill('26');
  await form.locator('[name=from]').fill('2026-02-01');
  await form.getByRole('button', { name: 'Review plan source' }).click();
  await ready();
  assert.match(await source.inputValue(), /contract plans\/p-.*\/payment with merchant/);
  await compare();
  assert.match(await page.locator('#draft-forecast tbody tr').last().textContent(), /7050.00 USD/);
  assert.match(await page.locator('#draft-forecast').textContent(), /307500 USD/);
  await apply();
  await page.locator('#undo').click();
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent === revision,
    originalRevision,
  );
  await close();

  await page.locator('#fi-open').click();
  const fi = page.locator('#fi-form');
  await fi.locator('[name=caption]').fill('Independent scenario');
  await fi.locator('[name=withdrawal]').fill('5');
  await fi.locator('[name=due]').fill('2026-03-31');
  await fi.locator('[name=account]').selectOption('retirement');
  await fi.getByRole('button', { name: 'Review FI source' }).click();
  await ready();
  assert.match(await source.inputValue(), /withdrawal 5%/);
  await compare();
  assert.match(await page.locator('#draft-forecast').textContent(), /240000 USD/);
  await apply();
  await page.locator('#undo').click();
  await page.waitForFunction(
    (revision) => document.querySelector('#revision').textContent === revision,
    originalRevision,
  );
  await close();

  await page.locator('#plan-project').click();
  assert.equal(await page.locator('#forecast-infer').inputValue(), 'explicit');
  await page.locator('#forecast-until').fill('2026-03-31');
  await page.getByRole('button', { name: 'Project', exact: true }).click();
  await page.locator('#forecast-dialog').waitFor({ state: 'hidden' });
  assert.match(await page.locator('#results').textContent(), /Committed Worth/);
  assert.match(await page.locator('#results').textContent(), /300000 USD/);
  await page.screenshot({ path: '/tmp/axiom-planning-spike/horizon.png', fullPage: true });
  await page.locator('#views [data-view=planning]').click();
  await living().waitFor();

  // Growth controls stage source, and stale or cancelled forecasts never commit.
  const growth = page.locator('[data-growth-edit]');
  await growth.locator('input').fill('5.25');
  await growth.getByRole('button', { name: 'Review growth' }).click();
  await ready();
  assert.match(await source.inputValue(), /grows 5.25% yearly/);
  await page.evaluate(() => {
    window.editorProbe.hold = 'forecast';
  });
  await page.locator('#project-drafts').click();
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  const draft = (await source.inputValue()) + '// Changed during projection\n';
  await source.fill(draft);
  await page.evaluate(() => window.editorProbe.held.shift()());
  await page.waitForFunction(() => !document.querySelector('#project-drafts').disabled);
  assert.equal(await page.locator('#draft-forecast table').count(), 0);
  await ready();
  await page.evaluate(() => {
    window.editorProbe.hold = 'forecast';
  });
  await page.locator('#project-drafts').click();
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  await page.locator('#cancel-draft-forecast').click();
  await page.locator('#notice').filter({ hasText: 'Projection cancelled.' }).waitFor();
  assert.equal(await source.inputValue(), draft);
  assert.equal(await page.locator('#revision').textContent(), originalRevision);
  await page.evaluate(() => {
    window.editorProbe.held.length = 0;
  });
  await page.screenshot({ path: '/tmp/axiom-planning-spike/browser.png', fullPage: true });
  await close();
}
