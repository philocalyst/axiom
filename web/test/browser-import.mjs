import assert from 'node:assert/strict';

export async function checkStatementImport(page) {
  const before = await page.locator('#revision').textContent();
  const date = await page.locator('#today').inputValue();
  const header = 'id,date,payee,amount,unit,account,memo\n';
  const statement = `${header}browser-1,${date},market,-12.34,USD,checking,Statement review\n`;
  const upload = (text) =>
    page.locator('#bank-file').setInputFiles({
      name: 'bank.csv',
      mimeType: 'text/csv',
      buffer: Buffer.from(text),
    });
  const close = () => page.getByRole('button', { name: 'Close statement import' }).click();

  await upload(statement);
  await page.locator('#bank-summary').filter({ hasText: '1 new entry' }).waitFor();
  assert.equal(await page.locator('#revision').textContent(), before);
  assert.ok((await page.locator('#bank-source').inputValue()).includes('12.34 USD'));
  assert.ok((await page.locator('#bank-records').textContent()).includes('-12.34'));
  await page.locator('#bank-destination').fill('../outside.ax');
  await page.locator('#bank-apply').click();
  await page.locator('#bank-summary.error').filter({ hasText: 'relative .ax file' }).waitFor();
  assert.equal(await page.locator('#revision').textContent(), before);
  await page.locator('#bank-destination').fill('imports/bank.ax');
  await page.locator('#bank-apply').click();
  await page.locator('#notice').filter({ hasText: '1 entry added' }).waitFor();
  const after = await page.locator('#revision').textContent();
  assert.notEqual(after, before);
  assert.ok((await page.locator('#results').textContent()).includes('Statement review'));

  await page.getByRole('button', { name: 'Edit source', exact: true }).click();
  const imported = page.locator('#source-file option').filter({ hasText: 'imports/bank.ax' });
  await page.locator('#source-file').selectOption(await imported.getAttribute('value'));
  assert.ok((await page.locator('#source').inputValue()).includes('Statement review'));
  await page.locator('#undo').click();
  await page.waitForFunction(
    (value) => document.querySelector('#revision').textContent === value,
    before,
  );
  assert.equal(await imported.count(), 0);
  await page.locator('#redo').click();
  await page.waitForFunction(
    (value) => document.querySelector('#revision').textContent === value,
    after,
  );
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();

  await upload(statement);
  await page
    .locator('#bank-summary')
    .filter({ hasText: '0 new entries · 1 already recorded' })
    .waitFor();
  assert.equal(await page.locator('#bank-apply').isDisabled(), true);
  await close();
  await upload(statement.replace('-12.34', '-99.99'));
  await page
    .locator('#bank-summary.error')
    .filter({ hasText: 'conflicting signed amount' })
    .waitFor();
  assert.equal(await page.locator('#bank-apply').isDisabled(), true);
  await close();
  await upload(`${header}browser-2,${date},market,invalid,USD,checking,Bad amount\n`);
  await page.locator('#bank-summary.error').waitFor();
  assert.equal(await page.locator('#bank-apply').isDisabled(), true);
  assert.equal(await page.locator('#bank-source').inputValue(), '');
  assert.equal(await page.locator('#revision').textContent(), after);
  await close();
}
