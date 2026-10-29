import assert from 'node:assert/strict';

export async function checkGoals(page) {
  const input = page.locator('#source');
  const close = () => page.getByRole('button', { name: 'Close editor', exact: true }).click();
  const select = async (path) => {
    const file = await page.getByRole('option', { name: path, exact: true }).getAttribute('value');
    await page.locator('#source-file').selectOption(file);
  };
  const load = async (a, b = 'entity vendor\n') => {
    // A previous load can have the same notice; observe this completion only.
    await page.locator('#notice').evaluate((element) => {
      element.textContent = '';
    });
    await page.locator('#files').setInputFiles([
      { name: 'a.ax', mimeType: 'text/plain', buffer: Buffer.from(a) },
      { name: 'b.ax', mimeType: 'text/plain', buffer: Buffer.from(b) },
    ]);
    await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  };
  const ready = () =>
    page.locator('#preview').filter({ hasText: 'This draft has no diagnostics.' }).waitFor();
  const applied = () => page.locator('#notice').filter({ hasText: 'Edit applied' }).waitFor();
  const revision = () => page.locator('#revision').textContent();
  const a =
    'use std\nbase USD\nkind local-bank : bank\n  has enabled bool optional\naccount checking : local-bank\n';
  const b = 'account savings : local-bank\n';
  await load(a, b);
  const original = await revision();
  await page.locator('#edit-open').click();
  await select('a.ax');
  await input.fill(a.replaceAll('local-bank', 'renamed-bank'));
  await select('b.ax');
  const renamed = b.replaceAll('local-bank', 'renamed-bank');
  await input.fill(renamed);
  await ready();
  await page.evaluate(() => {
    window.editorProbe.hold = 'apply';
  });
  await page.locator('#apply').click();
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  const newer = renamed + '// Typed while project edit applies\n';
  await input.fill(newer);
  await page.evaluate(() => window.editorProbe.held.shift()());
  await applied();
  assert.equal(await input.inputValue(), newer);
  await page.locator('#undo').click();
  await page.waitForFunction(
    (text) => document.querySelector('#revision').textContent === text,
    original,
  );
  assert.equal(await input.inputValue(), b, 'one undo restores the usage');
  await select('a.ax');
  assert.equal(await input.inputValue(), a, 'the same undo restores the declaration');
  await page.locator('#redo').click();
  await page.waitForFunction(
    (text) => document.querySelector('#revision').textContent !== text,
    original,
  );
  assert.match(await input.inputValue(), /kind renamed-bank/);
  await select('b.ax');
  assert.equal(await input.inputValue(), renamed);

  // A semantic source error blocks Apply without losing the editable buffer.
  const admitted = await revision();
  const invalid = 'account savings : renamed-bank\n  enabled 1 USD\n';
  await input.fill(invalid);
  await page.locator('#preview').filter({ hasText: 'wrong_kind' }).waitFor();
  const calls = await page.evaluate(() => window.editorProbe.applies);
  await page.locator('#apply').click();
  await page.waitForFunction(() => !document.querySelector('#apply').disabled);
  assert.equal(await revision(), admitted);
  assert.equal(await input.inputValue(), invalid);
  assert.equal(await page.evaluate(() => window.editorProbe.applies), calls);
  await close();

  const base =
    'use std\nbase USD\naccount assets/home : bank\nopening 2026-01-01\n  assets/home 700 USD\n2026-02-10 home -> vendor 200 USD\n';
  await load(base);
  await page.locator('#today').fill('2026-01-31');
  await page.locator('#today').dispatchEvent('change');
  await page.locator('#zoom').evaluate((element) => {
    element.value = '1000';
    element.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const project = async () => {
    await page.locator('#views button[data-view=forecast]').click();
    await page.locator('#forecast-until').fill('2026-03-31');
    await page.locator('#paths').fill('17');
    await page.getByRole('button', { name: 'Project', exact: true }).click();
    await page.locator('#forecast-dialog').waitFor({ state: 'hidden' });
    await page.locator('#goal-open').waitFor();
  };
  await project();
  assert.match(await page.locator('#notice').textContent(), /Forecast path count: 17/);
  const add = async (caption) => {
    await page.locator('#goal-open').click();
    await page.locator('#goal-caption').fill(caption);
    await page.locator('#goal-target').fill('600');
    await page.locator('#goal-due').fill('2026-03-31');
    await page.getByRole('button', { name: 'Review source draft', exact: true }).click();
    await page.locator('#editor').waitFor({ state: 'visible' });
  };
  const id = '00000000-0000-4000-8000-000000000001';
  await page.evaluate(
    (id) => Object.defineProperty(crypto, 'randomUUID', { value: () => id, configurable: true }),
    id,
  );
  await add('Home, 🦀');
  await ready();
  assert.match(await input.inputValue(), new RegExp(`goals/g-${id}`));
  assert.match(await input.inputValue(), /name "Home, 🦀"/);
  await page.locator('#apply').click();
  await applied();
  assert.equal(await page.locator('#view-title').textContent(), 'Horizon');
  assert.equal(await page.locator('#forecast-reopen').count(), 1);
  assert.equal(
    await page.locator('#goal-open').count(),
    0,
    'invalidated results have no stale actions',
  );
  await close();
  await page.locator('#forecast-reopen').click();
  assert.equal(await page.locator('#forecast-until').inputValue(), '2026-03-31');
  assert.equal(await page.locator('#paths').inputValue(), '17');
  await page.getByRole('button', { name: 'Project', exact: true }).click();
  await page.locator('#forecast-dialog').waitFor({ state: 'hidden' });
  assert.match(await page.locator('#results').textContent(), /Below threshold at deadline/);
  assert.match(await page.locator('#results').textContent(), /may later fall/);
  assert.match(await page.locator('#results').textContent(), /No sampled paths/);
  assert.equal(await page.locator('#goal-markers button').count(), 1);
  const axis = await page.evaluate(() => {
    const svg = document.querySelector('#chart svg');
    const points = svg.querySelector('polyline').points;
    const last = points.getItem(points.numberOfItems - 1).matrixTransform(svg.getScreenCTM());
    const marker = document.querySelector('#goal-markers button').getBoundingClientRect();
    const [from, until] = document.querySelector('#range-label').textContent.split(' — ');
    const fraction = (date) =>
      (Date.parse(date) - Date.parse(from)) / (Date.parse(until) - Date.parse(from));
    const plot = svg.getBoundingClientRect();
    return {
      actualHistory: last.x,
      expectedHistory: plot.left + fraction('2026-01-31') * plot.width,
      actualDeadline: marker.left + marker.width / 2,
      expectedDeadline: plot.left + fraction('2026-03-31') * plot.width,
    };
  });
  assert.ok(Math.abs(axis.actualHistory - axis.expectedHistory) < 1);
  assert.ok(Math.abs(axis.actualDeadline - axis.expectedDeadline) < 1);
  assert.ok(axis.actualHistory < axis.actualDeadline, 'history ends before the future deadline');
  await page.screenshot({ path: '/tmp/axiom-goals.png', fullPage: true });
  await page.locator('[data-goal-inspect]').first().click();
  assert.match(await input.inputValue(), /name "Home, 🦀"/);
  await close();
  await page.locator('[data-goal-archive]').click();
  await ready();
  assert.match(await input.inputValue(), /2026-01-31 goals\/g-.* now active false/);
  await page.locator('#apply').click();
  await applied();
  await close();
  await project();
  assert.match(await page.locator('#results').textContent(), /Financial targets \(0\)/);
  await page.locator('#edit-open').click();
  await page.locator('#undo').click();
  await ready();
  await close();
  await project();
  assert.match(await page.locator('#results').textContent(), /Home, 🦀/);

  // A forced UUID collision is an ordinary compiler error, never a replacement.
  const beforeCollision = await revision();
  await add('Second caption');
  await page.locator('#preview').filter({ hasText: 'duplicate' }).waitFor();
  await page.locator('#apply').click();
  await page.waitForFunction(() => !document.querySelector('#apply').disabled);
  assert.equal(await revision(), beforeCollision);
  assert.match(await input.inputValue(), /Second caption/);
  await close();

  // A worker restart cancels projection without resetting unapplied source drafts.
  await load(base);
  await page.locator('#edit-open').click();
  await select('a.ax');
  await input.fill(base + '// Draft A\n');
  await select('b.ax');
  await input.fill('entity vendor\n// Draft B\n');
  await ready();
  await close();
  const analyses = await page.evaluate(() => window.editorProbe.analyses);
  await page.locator('#views button[data-view=forecast]').click();
  await page.locator('#cancel-forecast').click();
  await page.locator('#notice').filter({ hasText: 'Projection cancelled.' }).waitFor();
  await page.locator('#edit-open').click();
  await select('a.ax');
  assert.match(await input.inputValue(), /Draft A/);
  await select('b.ax');
  assert.match(await input.inputValue(), /Draft B/);
  await ready();
  assert.ok((await page.evaluate(() => window.editorProbe.analyses)) > analyses);
  await close();

  // Financial require failures are displayed but do not become source admission errors.
  await load(base + 'law unmet\n  by 2026-01-31\n  require false\n');
  await page.locator('#edit-open').click();
  await select('a.ax');
  const failing = await input.inputValue();
  await input.fill(failing + '// Admitted source despite unmet law\n');
  await page.locator('#preview').filter({ hasText: 'law' }).waitFor();
  const beforeLawEdit = await revision();
  await page.locator('#apply').click();
  await applied();
  assert.notEqual(await revision(), beforeLawEdit);
  await close();
}
