import assert from 'node:assert/strict';

// Hold real worker responses at the browser boundary so stale success/error
// races are deterministic, without adding test hooks to the application.
export async function installEditorProbe(page) {
  await page.addInitScript(() => {
    const NativeWorker = window.Worker;
    const probe = (window.editorProbe = {
      analyses: 0,
      applies: 0,
      previews: 0,
      dates: [],
      held: [],
      hold: null,
    });
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        this.requests = new Map();
        this.released = new Set();
        this.addEventListener('message', (event) => {
          const method = this.requests.get(event.data.id);
          if (method === 'analyze' && event.data.value) probe.dates.push(event.data.value.at);
          if (this.released.delete(event.data.id)) return;
          this.requests.delete(event.data.id);
          if (method !== probe.hold) return;
          probe.hold = null;
          event.stopImmediatePropagation();
          probe.held.push((error) => {
            this.released.add(event.data.id);
            this.dispatchEvent(
              new MessageEvent('message', {
                data: error ? { id: event.data.id, error } : event.data,
              }),
            );
          });
        });
      }
      postMessage(message, ...args) {
        this.requests.set(message.id, message.method);
        if (message.method === 'analyze') probe.analyses++;
        if (message.method === 'apply') probe.applies++;
        if (message.method === 'preview') probe.previews++;
        super.postMessage(message, ...args);
      }
    };
  });
}

export async function checkEditor(page) {
  const original = 'base USD\nuse std\nuse alpha\naccount cash : bank\nentity client\n';
  const locals =
    '  law locals\n    on in\n    let 𐐀 = 1 USD\n    let x = 𐐀 + 1 USD\n    let x = x + 1 USD\n    count x as observed\n';
  const draft =
    original.replace('entity client\n', `${locals}entity client\n`) +
    'law inspect\n  each year\n  count open(^invoice) as observed\n2026-01-01 client owes me 10 USD ^invoice\n2026-01-03 cash <- client 1 USD\n';
  const other = '2026-01-03 client owes me 30 USD ^other\n';
  const otherDraft = other.replace('^other', '^invoice');
  await page.locator('#files').setInputFiles([
    { name: 'a.ax', mimeType: 'text/plain', buffer: Buffer.from(original) },
    { name: 'b.ax', mimeType: 'text/plain', buffer: Buffer.from(other) },
    {
      name: 'alpha.ax',
      mimeType: 'text/plain',
      buffer: Buffer.from(
        'system alpha\nparam limit USD\n  2026 single 10 USD\n  2026 joint 20 USD\n',
      ),
    },
  ]);
  await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  const revision = await page.locator('#revision').textContent();
  const balances = await page.locator('#results').textContent();
  await page.locator('#edit-open').click();
  const input = page.locator('#source');
  const select = async (path) => {
    const value = await page.getByRole('option', { name: path, exact: true }).getAttribute('value');
    await page.locator('#source-file').selectOption(value);
  };
  const caret = async (position) => {
    await input.evaluate((element, at) => {
      element.focus();
      element.setSelectionRange(at, at);
      element.dispatchEvent(new Event('select', { bubbles: true }));
    }, position);
  };
  const selection = () =>
    input.evaluate((element) => ({
      text: element.value.slice(element.selectionStart, element.selectionEnd),
      start: element.selectionStart,
    }));
  await input.fill(draft);
  await select('b.ax');
  await input.fill(otherDraft);
  await select('a.ax');
  assert.equal(await input.inputValue(), draft, 'unapplied drafts survive document switching');
  await caret(draft.indexOf('count x') + 'count '.length);
  await page.locator('#consequences').waitFor({ state: 'visible' });
  const originalDate = await page.locator('#today').inputValue();
  const savedSelection = await selection();
  const changeDate = async (value) => {
    const before = await page.evaluate(() => window.editorProbe.analyses);
    const previousDate = await page.locator('#today').inputValue();
    await page.evaluate((value) => {
      const today = document.querySelector('#today');
      today.value = value;
      today.dispatchEvent(new Event('change', { bubbles: true }));
    }, value);
    await page.waitForFunction(
      ({ before, changed, value }) =>
        (!changed || window.editorProbe.analyses > before) &&
        window.editorProbe.dates.at(-1) === value &&
        !document.querySelector('#consequences').hidden,
      { before, changed: value !== previousDate, value },
    );
  };
  await changeDate('2026-01-31');
  const januaryDraftBalance = await page.locator('#draft-balance').textContent();
  await changeDate('2025-12-31');
  assert.notEqual(
    await page.locator('#draft-balance').textContent(),
    januaryDraftBalance,
    'date-only change recomputes the draft financial preview',
  );
  assert.equal(
    await page.locator('#revision').textContent(),
    revision,
    'financial date does not change source revision',
  );
  assert.equal(await input.inputValue(), draft, 'date-only refresh preserves the authored draft');
  assert.deepEqual(await selection(), savedSelection, 'date-only refresh preserves selection');
  await select('b.ax');
  assert.equal(await input.inputValue(), otherDraft, 'date-only refresh preserves other drafts');
  await select('a.ax');
  await caret(savedSelection.start);
  await changeDate(originalDate);
  const analyses = await page.evaluate(() => window.editorProbe.analyses);
  const previews = await page.evaluate(() => window.editorProbe.previews);
  await input.press('F12');
  await page.waitForFunction(
    (at) => document.querySelector('#source').selectionStart === at,
    draft.indexOf('let x = x') + 4,
  );
  assert.deepEqual(await selection(), {
    text: 'x',
    start: draft.indexOf('let x = x') + 4,
  });
  await caret(draft.indexOf('𐐀 +'));
  await page.locator('#definition').click();
  await page.waitForFunction(
    (at) => document.querySelector('#source').selectionStart === at,
    draft.indexOf('let 𐐀') + 4,
  );
  assert.deepEqual(await selection(), {
    text: '𐐀',
    start: draft.indexOf('let 𐐀') + 4,
  });
  await caret(draft.indexOf('open(^invoice') + 'open(^inv'.length);
  await page.locator('#definition').click();
  await page.waitForFunction(
    () => document.querySelectorAll('#definition-targets button').length === 2,
  );
  const targets = await page.locator('#definition-targets button').allTextContents();
  assert.ok(targets.some((target) => target.startsWith('a.ax:')));
  assert.ok(targets.some((target) => target.startsWith('b.ax:')));
  await page.locator('#definition-targets button').filter({ hasText: 'b.ax:' }).click();
  assert.equal(
    await input.inputValue(),
    otherDraft,
    'target text comes from the all-draft capture',
  );
  await select('a.ax');
  assert.equal(await input.inputValue(), draft);
  assert.equal(
    await page.evaluate(() => window.editorProbe.analyses),
    analyses,
    'preview, caret queries and navigation share one compiled capture',
  );
  assert.equal(
    await page.evaluate(() => window.editorProbe.previews),
    previews,
    'financial preview is computed once per capture, independently of caret changes',
  );
  await caret(draft.indexOf('cash : bank') + 'cash : ba'.length);
  await page.locator('#definition').click();
  await page.waitForFunction(() => document.querySelector('#source').readOnly);
  assert.equal((await selection()).text, 'kind bank : deposit\n');
  assert.ok((await input.inputValue()).includes('kind bank : deposit'));
  assert.equal(await page.locator('#apply').isDisabled(), true);
  await select('a.ax');
  assert.equal(await input.inputValue(), draft);

  // A delayed financial preview cannot overwrite a newer draft's diagnostics.
  await page.evaluate(() => {
    window.editorProbe.hold = 'preview';
  });
  await input.fill(`${draft}// Earlier preview\n`);
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  const nested = `${draft}law partial\n  each year\n  count max(1 USD, min(2 USD, `;
  await input.fill(nested);
  await caret(nested.length);
  await page
    .locator('#signature .active-signature code')
    .filter({ hasText: 'min(first' })
    .waitFor();
  assert.match(await page.locator('#signature .active-parameter').textContent(), /values/);
  const nestedDiagnostics = await page.locator('#preview').textContent();
  await page.evaluate(() => window.editorProbe.held.shift()());
  assert.equal(await page.locator('#preview').textContent(), nestedDiagnostics);
  assert.match(await page.locator('#signature .active-signature code').textContent(), /^min\(/);

  // An older signature error cannot replace a newer draft's successful help.
  await page.evaluate(() => {
    window.editorProbe.hold = 'signature_help';
  });
  await caret(nested.length - 1);
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  const table = `${draft}law partial\n  each year\n  count limit[year, `;
  await input.fill(table);
  await caret(table.length);
  await page
    .locator('#signature .active-signature code')
    .filter({ hasText: 'limit[year' })
    .waitFor();
  assert.match(
    await page.locator('#signature .active-parameter').textContent(),
    /Known values: joint, single/,
  );
  await page.evaluate(() => window.editorProbe.held.shift()('stale signature failure'));
  assert.ok(!(await page.locator('#preview').textContent()).includes('stale signature failure'));

  // An older definition success cannot jump after switching documents.
  await input.fill(draft);
  await caret(draft.indexOf('count x') + 6);
  await page.locator('#consequences').waitFor({ state: 'visible' });
  await page.evaluate(() => {
    window.editorProbe.hold = 'definition';
  });
  await page.locator('#definition').click();
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  await select('b.ax');
  await page.evaluate(() => window.editorProbe.held.shift()());
  assert.equal(await input.inputValue(), otherDraft);
  assert.equal(await page.locator('#revision').textContent(), revision);
  assert.equal(await page.locator('#results').textContent(), balances);
  await page.evaluate(() => {
    window.editorProbe.hold = 'signature_help';
  });
  await caret(otherDraft.length);
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
  await page.evaluate(() => window.editorProbe.held.shift()('closed editor failure'));
  assert.ok(!(await page.locator('#preview').textContent()).includes('closed editor failure'));
  await page.locator('#edit-open').click();
  await select('a.ax');
  assert.equal(await input.inputValue(), draft, 'closing and reopening preserves drafts');

  // Commit exactly the submitted version while retaining edits typed during apply.
  await page.evaluate(() => {
    window.editorProbe.hold = 'apply';
  });
  await page.locator('#apply').click();
  await page.waitForFunction(() => window.editorProbe.held.length === 1);
  const newerDraft = `${draft}// Typed while applying\n`;
  await input.fill(newerDraft);
  await page.evaluate(() => window.editorProbe.held.shift()());
  await page.locator('#notice').filter({ hasText: 'Edit applied' }).waitFor();
  assert.equal(await input.inputValue(), newerDraft);
  await select('b.ax');
  assert.equal(await input.inputValue(), otherDraft);
  await select('a.ax');
  assert.equal(await input.inputValue(), newerDraft);
  await select('b.ax');
  await page.locator('#undo').click();
  await page.waitForFunction(
    (value) => document.querySelector('#revision').textContent === value,
    revision,
  );
  assert.equal(await input.inputValue(), other, 'one undo restores every submitted document');
  await page.locator('#redo').click();
  await page.waitForFunction(
    (value) => document.querySelector('#revision').textContent !== value,
    revision,
  );
  await select('a.ax');
  assert.equal(await input.inputValue(), draft, 'undo/redo history contains the submitted edit');
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();

  // Explicitly loading another book clears path-identical drafts.
  await page.locator('#files').setInputFiles({
    name: 'a.ax',
    mimeType: 'text/plain',
    buffer: Buffer.from('base USD\nuse std\naccount cash : bank\n'),
  });
  await page.locator('#notice').filter({ hasText: 'Opened your files' }).waitFor();
  await page.locator('#edit-open').click();
  assert.equal(await input.inputValue(), 'base USD\nuse std\naccount cash : bank\n');
  await page.getByRole('button', { name: 'Close editor', exact: true }).click();
}
