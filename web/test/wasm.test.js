import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { initSync, Ledger } from '../pkg/axiom_web.js';
import { dayNumber } from '../src/model.js';
initSync({ module: await readFile(new URL('../pkg/axiom_web_bg.wasm', import.meta.url)) });
test('transaction links change gain classification while preserving HSA money in real WASM', async () => {
  const text = await readFile(
    new URL('../../crates/kernel/tests/fixtures/against/hsa-linked.ax', import.meta.url),
    'utf8',
  );
  const ledger = new Ledger('2025-12-31');
  try {
    const results = [];
    for (const source of [text, text.replace(' against ^bill', '')]) {
      ledger.load(JSON.stringify([{ path: 'hsa-linked.ax', text: source }]));
      const diagnostics = JSON.parse(ledger.diagnostics());
      assert.deepEqual(
        diagnostics.filter((diagnostic) => diagnostic.severity === 'error'),
        [],
      );
      const gains = JSON.parse(ledger.query(JSON.stringify({ view: 'gains' })));
      assert.equal(gains.rows.length, 1);
      for (const [column, value] of [
        ['Basis', '0'],
        ['Proceeds', '620'],
        ['Gain', '620'],
      ]) {
        assert.deepEqual(gains.cells[gains.columns.indexOf(column)].value, { value, unit: 'USD' });
      }
      const tax = JSON.parse(ledger.query(JSON.stringify({ view: 'tax' })));
      results.push({
        diagnostics,
        gains: gains.cells,
        balance: JSON.parse(ledger.query(JSON.stringify({ view: 'balance' }))).cells,
        distributions: tax.rows
          .filter(
            (row) =>
              tax.cells[row.cells.start + tax.columns.indexOf('Line')].value === 'distributions',
          )
          .map((row) => tax.cells[row.cells.start + tax.columns.indexOf('Amount')].value),
      });
    }
    assert.deepEqual(results[0].gains, results[1].gains);
    assert.deepEqual(results[0].balance, results[1].balance);
    const warnings = (result) =>
      result.diagnostics.filter((diagnostic) => diagnostic.severity === 'warning');
    assert.deepEqual(warnings(results[0]), warnings(results[1]));
    const notices = (result) =>
      result.diagnostics
        .filter((diagnostic) => diagnostic.severity === 'information')
        .map((diagnostic) => diagnostic.message);
    assert.deepEqual(notices(results[0]), []);
    assert.deepEqual(notices(results[1]), [
      '124 USD owed to irs as nonqualified-hsa-penalty, due 2026-04-15',
    ]);
    assert.deepEqual(results[0].distributions, []);
    assert.deepEqual(results[1].distributions, [{ value: '620', unit: 'USD' }]);
  } finally {
    ledger.free();
  }
});

test('draft definitions follow an accepted earlier link and exclude rejected owners', () => {
  const target = '2026-01-02 checking -> dentist 5 USD ^bill\n';
  const prefix =
    'use std\nbase USD\naccount checking : bank\nentity dentist\nopening 2026-01-01\n  checking 100 USD\n' +
    target;
  const future = '2026-03-01 checking -> dentist 5 USD ^bill\n';
  const ledger = new Ledger('2026-04-01');
  try {
    for (const [body, accepted] of [
      ['2026-02-01 checking -> dentist 5 USD against ^bill\n', true],
      ['2026-02-01 checking -> 5 USD against ^bill\n  -> dentist 5 USD via checking\n', false],
    ]) {
      const text = prefix + body + future;
      ledger.load(JSON.stringify([{ path: 'links.ax', text }]));
      const diagnostics = JSON.parse(ledger.diagnostics());
      assert.equal(
        diagnostics.some((diagnostic) => diagnostic.severity === 'error'),
        !accepted,
      );
      const analysis = ledger.analyze('[]');
      try {
        const offset = text.indexOf('against ^bill') + 'against '.length + 1;
        const definitions = JSON.parse(analysis.definition('links.ax', offset));
        if (accepted) {
          assert.equal(definitions.length, 1);
          const [location] = definitions;
          assert.equal(location.file, 0);
          assert.equal(
            Buffer.from(text).subarray(location.span.start, location.span.end).toString(),
            target,
          );
        } else {
          assert.deepEqual(definitions, []);
        }
      } finally {
        analysis.free();
      }
    }
  } finally {
    ledger.free();
  }
});

test('keyed parameter tables retain the reference amounts in real WASM', async () => {
  const ledger = new Ledger('2026-01-31');
  try {
    for (const [fixture, expected] of [
      ['named', '5'],
      ['two-names', '7'],
      ['dated-names', '4'],
      ['dated-before-change', '3'],
      ['undated-schedule', '50'],
    ]) {
      const text = await readFile(
        new URL(
          `../../crates/kernel/tests/fixtures/keyed-parameters/${fixture}.ax`,
          import.meta.url,
        ),
        'utf8',
      );
      ledger.load(JSON.stringify([{ path: `${fixture}.ax`, text }]));
      assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
      const table = JSON.parse(ledger.query(JSON.stringify({ view: 'tax' })));
      assert.deepEqual(
        table.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value),
        [{ value: expected, unit: 'USD' }],
      );
    }
  } finally {
    ledger.free();
  }
});

test('open claims allocate and round each canonical parcel', async () => {
  const ledger = new Ledger('2026-12-31');
  try {
    for (const [fixture, expected] of [
      ['claim-open-cents', [{ value: '0.02', unit: 'USD' }]],
      ['fx-per-parcel', []],
    ]) {
      const text = await readFile(
        new URL(`../../crates/kernel/tests/fixtures/open-claims/${fixture}.ax`, import.meta.url),
        'utf8',
      );
      ledger.load(JSON.stringify([{ path: 'open.ax', text }]));
      assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
      const table = JSON.parse(ledger.query(JSON.stringify({ view: 'tax', owner: 'me' })));
      const amounts = table.cells
        .filter((cell) => cell.type === 'amount')
        .map((cell) => cell.value);
      assert.deepEqual(amounts, expected);
    }
  } finally {
    ledger.free();
  }
});
test('claims borrow first-clause terms and allocate the current financial title', async () => {
  const ledger = new Ledger('2026-02-02');
  try {
    const text = await readFile(
      new URL('../../crates/kernel/tests/fixtures/claim-terms.ax', import.meta.url),
      'utf8',
    );
    ledger.load(JSON.stringify([{ path: 'claim-terms.ax', text }]));
    const diagnostics = JSON.parse(ledger.diagnostics());
    assert.equal(diagnostics.length, 1);
    const [{ code, severity, message, location }] = diagnostics;
    assert.deepEqual(
      { code, severity, message },
      {
        code: 'overdue',
        severity: 'warning',
        message: 'client still owes 1.00 USD, 1 days past its due day 2026-02-01',
      },
    );
    assert.equal(text.slice(location.span.start, location.span.end), '  0 USD due 2026-02-01\n');
    const table = JSON.parse(ledger.query(JSON.stringify({ view: 'claims', owner: 'me' })));
    assert.equal(table.rows.length, 1);
    const cells = table.cells;
    assert.equal(cells[2].value, '2026-02-01');
    assert.deepEqual(cells[4].value, { value: '0.6', unit: 'USD' });
    assert.equal(cells[5].value, '2026-01-02');
    assert.equal(cells[7].value, 'overdue');
    const other = JSON.parse(ledger.query(JSON.stringify({ view: 'claims', owner: 'riley' })));
    assert.deepEqual(other.rows, []);
  } finally {
    ledger.free();
  }
});
test('inherited template flows keep occurrence codes and parse shared code glob lists', async () => {
  const ledger = new Ledger('2026-02-02');
  try {
    const text = await readFile(
      new URL('../../crates/kernel/tests/fixtures/inherited-header-code.ax', import.meta.url),
      'utf8',
    );
    ledger.load(JSON.stringify([{ path: 'inherited-header-code.ax', text }]));
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    const tax = JSON.parse(ledger.query(JSON.stringify({ view: 'tax' })));
    const amounts = tax.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value);
    assert.deepEqual(amounts, [{ value: '100', unit: 'USD' }]);
  } finally {
    ledger.free();
  }
});
test('real WASM parses, folds, queries and versions the same economic source', () => {
  const ledger = new Ledger('2026-01-31');
  const source =
    'account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> savings 37.25 USD ^move\n';
  const revision = ledger.load(JSON.stringify([{ path: 'axiom.ax', text: source }]));
  assert.equal(revision.length, 64);
  assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
  const table = JSON.parse(ledger.query(JSON.stringify({ view: 'balance' })));
  const values = table.cells.filter((c) => c.type === 'amount').map((c) => c.value.value);
  assert.deepEqual(values, ['62.75', '37.25']);
  const edits = [{ file: 0, span: { start: 0, end: 0 }, text: '// browser edit\n' }];
  const change = JSON.parse(ledger.apply(revision, JSON.stringify(edits)));
  assert.notEqual(change.after, revision);
  assert.throws(() => ledger.apply(revision, JSON.stringify(edits)));
  assert.equal(ledger.undo(), true);
  assert.equal(ledger.revision(), revision);
  ledger.free();
});
test('system documents can be inspected while exports and edits stay authored', () => {
  const ledger = new Ledger('2026-01-31');
  const source = { path: 'axiom.ax', text: 'use std\naccount checking : bank\n' };
  const revision = ledger.load(JSON.stringify([source]));
  const documents = JSON.parse(ledger.documents());
  assert.equal(documents.length, 2);
  assert.equal(documents[0].readOnly, false);
  assert.equal(documents[1].path, '@systems/std.ax');
  assert.equal(documents[1].readOnly, true);
  assert.ok(documents[1].text.includes('system std'));
  assert.deepEqual(JSON.parse(ledger.sources()), [source]);
  assert.throws(() =>
    ledger.apply(
      revision,
      JSON.stringify([{ file: 1, span: { start: 0, end: 0 }, text: 'changed' }]),
    ),
  );
  assert.equal(ledger.revision(), revision);
  ledger.free();
});
test('computed source operands use the same live fold in real WASM', async () => {
  const ledger = new Ledger('2026-01-31');
  try {
    const text = await readFile(
      new URL('../../crates/kernel/tests/fixtures/computed-amounts.ax', import.meta.url),
      'utf8',
    );
    ledger.load(JSON.stringify([{ path: 'computed.ax', text }]));
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    const table = JSON.parse(ledger.query(JSON.stringify({ view: 'balance' })));
    assert.deepEqual(
      table.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value),
      [
        { value: '60', unit: 'USD' },
        { value: '30', unit: 'USD' },
        { value: '10', unit: 'EUR' },
      ],
    );
  } finally {
    ledger.free();
  }
});
test('acquisition basis, incoming split and covered recognition share one dated execution', async () => {
  const text = await readFile(
    new URL(
      '../../crates/kernel/tests/fixtures/source-programs/acquisition-and-coverage.ax',
      import.meta.url,
    ),
    'utf8',
  );
  const ledger = new Ledger('2026-02-02');
  const rows = (view) => {
    const table = JSON.parse(ledger.query(JSON.stringify({ view })));
    return table.rows.map(({ cells }) =>
      table.cells.slice(cells.start, cells.end).map((cell) => cell.value),
    );
  };
  const usd = (value) => ({ value, unit: 'USD' });
  try {
    const revision = ledger.load(JSON.stringify([{ path: 'book.ax', text }]));
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    assert.deepEqual(rows('lots'), [
      [
        'house',
        { value: '1', unit: 'house' },
        usd('100'),
        '2020-01-01',
        '',
        undefined,
        undefined,
        { months: 73, days: 1 },
        'long',
        undefined,
      ],
    ]);
    assert.deepEqual(rows('flow'), []);
    ledger.set_date('2026-02-04');
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    assert.deepEqual(rows('lots'), [
      [
        'equipment',
        { value: '1', unit: 'equipment' },
        usd('105.9'),
        '2025-01-01',
        '',
        undefined,
        undefined,
        { months: 13, days: 3 },
        'long',
        undefined,
      ],
      [
        'house',
        { value: '1', unit: 'house' },
        usd('100'),
        '2020-01-01',
        '',
        undefined,
        undefined,
        { months: 73, days: 3 },
        'long',
        undefined,
      ],
    ]);
    ledger.set_date('2026-02-20');
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    assert.deepEqual(rows('gains'), [
      [
        '2026-02-05',
        'equipment',
        { value: '1', unit: 'equipment' },
        '2025-01-01',
        usd('105.9'),
        usd('150'),
        usd('44.1'),
      ],
    ]);
    assert.deepEqual(rows('flow'), [
      ['sale', usd('150')],
      ['covered-receipt', usd('51')],
    ]);
    assert.deepEqual(rows('tax'), [[2026, 'me', 'project', 'received', usd('59')]]);
    assert.equal(ledger.revision(), revision);
  } finally {
    ledger.free();
  }
});
test('coarse calendar landings post one forecast payment per due day', async () => {
  const text = await readFile(
    new URL('../../crates/kernel/tests/fixtures/calendar-coarse.ax', import.meta.url),
    'utf8',
  );
  const ledger = new Ledger('2026-01-01');
  try {
    ledger.load(JSON.stringify([{ path: 'calendar.ax', text }]));
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    const spec = JSON.stringify({ until: dayNumber('2026-02-20'), paths: 1, infer: false });
    const forecast = JSON.parse(ledger.forecast(spec));
    assert.equal(forecast.bands.at(-1).committed, '19840');
    ledger.query(JSON.stringify({ view: 'available' }));
    assert.deepEqual(JSON.parse(ledger.forecast(spec)), forecast);
  } finally {
    ledger.free();
  }
});
test('computed adjustment intent and commodity lot policy survive real WASM', async () => {
  const ledger = new Ledger('2026-01-16');
  const query = (view) => JSON.parse(ledger.query(JSON.stringify({ view })));
  try {
    for (const fixture of ['amount-normalization', 'unit-selection/unit-lifo']) {
      const text = await readFile(
        new URL(`../../crates/kernel/tests/fixtures/${fixture}.ax`, import.meta.url),
        'utf8',
      );
      ledger.load(JSON.stringify([{ path: 'book.ax', text }]));
      assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
      if (fixture === 'amount-normalization') {
        const cash = query('balance').cells.find((cell) => cell.type === 'amount');
        assert.deepEqual(cash.value, { value: '103', unit: 'USD' });
      } else {
        const gains = query('gains').cells;
        assert.equal(gains[3].value, '2026-01-03');
        assert.deepEqual(
          gains.filter((cell) => cell.type === 'amount').map((cell) => cell.value),
          [
            { value: '1', unit: 'ABC' },
            { value: '20', unit: 'USD' },
            { value: '30', unit: 'USD' },
            { value: '10', unit: 'USD' },
          ],
        );
      }
    }
  } finally {
    ledger.free();
  }
});
test('draft formatting shares syntax without changing revision or source', () => {
  const ledger = new Ledger('2026-01-31');
  const text = 'use std\naccount checking : bank\n2026-01-05   checking ->   market 5 USD\n';
  const source = { path: 'axiom.ax', text };
  const revision = ledger.load(JSON.stringify([source]));
  const formatted = ledger.format(source.path, text);
  assert.equal(formatted, text.replace('   checking ->   market', ' checking -> market'));
  assert.equal(ledger.format(source.path, formatted), formatted);
  const invalid = '2026-01-05   checking -> market 5 USD "unfinished';
  assert.equal(ledger.format(source.path, invalid), invalid);
  assert.equal(ledger.revision(), revision);
  assert.deepEqual(JSON.parse(ledger.sources()), [source]);
  assert.throws(() => ledger.format('@systems/std.ax', text));
  assert.throws(() => ledger.format('missing.ax', text));
  ledger.free();
});
test('financial preview returns both snapshots without applying a draft', () => {
  const ledger = new Ledger('2026-01-31');
  const source = {
    path: 'axiom.ax',
    text: 'account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 100 USD\n',
  };
  const revision = ledger.load(JSON.stringify([source]));
  const before = JSON.parse(ledger.query('{}'));
  const text = source.text + '2026-01-02 checking -> savings 25 USD\n';
  const preview = JSON.parse(ledger.preview(source.path, text));
  assert.equal(preview.base_revision, revision);
  assert.notEqual(preview.revision, revision);
  assert.deepEqual(preview.before, before);
  assert.deepEqual(preview.diagnostics, []);
  assert.deepEqual(
    preview.balance.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value.value),
    ['75', '25'],
  );
  assert.equal(ledger.revision(), revision);
  assert.deepEqual(JSON.parse(ledger.query('{}')), before);
  assert.deepEqual(JSON.parse(ledger.sources()), [source]);
  ledger.free();
});

test('one immutable analysis shares all authored drafts across preview and navigation', () => {
  const ledger = new Ledger('2026-01-31');
  const declarations =
    'use std\naccount checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 100 USD\n';
  const payment = '2026-01-02 checking -> savings 25 USD ^move\n';
  const sources = [
    { path: 'accounts.ax', text: declarations },
    { path: 'journal.ax', text: payment },
  ];
  const revision = ledger.load(JSON.stringify(sources));
  const drafts = [
    { path: 'accounts.ax', text: `// 🦀 draft\n${declarations}` },
    { path: 'journal.ax', text: payment.replace('25 USD', '37 USD') },
  ];
  const analysis = ledger.analyze(JSON.stringify(drafts));
  try {
    assert.equal(analysis.base_revision(), revision);
    assert.notEqual(analysis.revision(), revision);
    const preview = JSON.parse(analysis.preview());
    assert.equal(preview.revision, analysis.revision());
    assert.deepEqual(preview.diagnostics, []);
    const amounts = (table) =>
      table.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value.value);
    assert.deepEqual(amounts(preview.before), ['75', '25']);
    assert.deepEqual(amounts(preview.balance), ['63', '37']);
    const documents = JSON.parse(analysis.documents());
    const [target] = JSON.parse(analysis.definition('journal.ax', payment.indexOf('checking') + 2));
    assert.equal(documents[target.file].path, 'accounts.ax');
    assert.equal(
      Buffer.from(documents[target.file].text)
        .subarray(target.span.start, target.span.end)
        .toString(),
      'account checking : bank\n',
    );
    assert.deepEqual(JSON.parse(ledger.sources()), sources);
    assert.equal(ledger.revision(), revision);
    ledger.replace('journal.ax', payment.replace('25 USD', '50 USD'));
    assert.deepEqual(
      JSON.parse(analysis.preview()),
      preview,
      'later session edits cannot change captured inputs',
    );
    assert.deepEqual(JSON.parse(analysis.documents()), documents);
    ledger.set_date('2026-01-01');
    assert.equal(analysis.at(), '2026-01-31');
    assert.deepEqual(JSON.parse(analysis.preview()), preview);
    const earlier = ledger.analyze(JSON.stringify(drafts));
    try {
      assert.equal(earlier.at(), '2026-01-01');
      assert.equal(earlier.revision(), analysis.revision());
      assert.equal(amounts(JSON.parse(earlier.preview()).balance)[0], '100');
    } finally {
      earlier.free();
    }
  } finally {
    analysis.free();
    ledger.free();
  }
});

test('draft analysis uses shared incomplete-call signatures and shipped definitions', () => {
  const ledger = new Ledger('2026-01-31');
  const source = { path: 'book.ax', text: 'use std\naccount checking : bank\n' };
  ledger.load(JSON.stringify([source]));
  const text = `${source.text}law demo\n  each month\n  count max(1 USD, min(2 USD, `;
  const analysis = ledger.analyze(JSON.stringify([{ ...source, text }]));
  try {
    const help = JSON.parse(analysis.signature_help(source.path, Buffer.byteLength(text)));
    assert.match(help.signatures[help.active_signature].label, /^min\(/);
    assert.equal(help.active_parameter, 1);
    const [target] = JSON.parse(analysis.definition(source.path, text.indexOf('bank') + 1));
    const document = JSON.parse(analysis.documents())[target.file];
    assert.equal(document.path, '@systems/std.ax');
    assert.equal(document.readOnly, true);
    assert.equal(
      Buffer.from(document.text).subarray(target.span.start, target.span.end).toString(),
      'kind bank : deposit\n',
    );
  } finally {
    analysis.free();
    ledger.free();
  }
});

test('analysis validates authored drafts and byte boundaries without changing the session', () => {
  const ledger = new Ledger('2026-01-31');
  const source = { path: 'book.ax', text: '// 🦀\nuse std\naccount checking : bank\n' };
  const revision = ledger.load(JSON.stringify([source]));
  const analysis = ledger.analyze('[]');
  try {
    assert.equal(analysis.revision(), revision);
    for (const drafts of [
      [{ path: 'missing.ax', text: '' }],
      [{ path: '@systems/std.ax', text: '' }],
      [source, source],
    ])
      assert.throws(() => ledger.analyze(JSON.stringify(drafts)));
    for (const offset of [4, Buffer.byteLength(source.text) + 1]) {
      assert.throws(() => analysis.definition(source.path, offset));
      assert.throws(() => analysis.signature_help(source.path, offset));
    }
    assert.throws(() => analysis.definition('missing.ax', 0));
    assert.equal(ledger.revision(), revision);
    assert.deepEqual(JSON.parse(ledger.sources()), [source]);
  } finally {
    analysis.free();
    ledger.free();
  }
});

test('daily observations do not become a calendar spending habit', async () => {
  const ledger = new Ledger('2026-01-03');
  try {
    ledger.load(
      JSON.stringify([
        {
          path: 'sampling.ax',
          text: await readFile(
            new URL('../../crates/kernel/tests/fixtures/forecast-sampling.ax', import.meta.url),
            'utf8',
          ),
        },
      ]),
    );
    const until = Date.UTC(2026, 0, 4) / 86400000;
    const result = JSON.parse(ledger.forecast(JSON.stringify({ until, paths: 32, seed: 19 })));
    assert.deepEqual(result.diagnostics, []);
    assert.equal(result.paths, 32);
    assert.equal(result.bands.length, 2);
    for (const { low, median, high, committed, worth, mean } of result.bands)
      assert.deepEqual(
        { low, median, high, committed, worth, mean },
        { low: '93', median: '93', high: '93', committed: '93', worth: '93', mean: 93 },
      );
  } finally {
    ledger.free();
  }
});

test('claim recognition shares source facts across laws, flow and budgets', async () => {
  const ledger = new Ledger('2026-04-01');
  try {
    const text = await readFile(
      new URL('../../crates/kernel/tests/fixtures/claim-recognition.ax', import.meta.url),
      'utf8',
    );
    ledger.load(JSON.stringify([{ path: 'claim-recognition.ax', text }]));
    assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
    const query = (view, extra = {}) =>
      JSON.parse(ledger.query(JSON.stringify({ view, ...extra })));
    const flow = query('flow');
    const recognized = Object.fromEntries(
      flow.rows.map((row) => {
        const [purpose, amount] = flow.cells.slice(row.cells.start, row.cells.end);
        return [purpose.value, Number(amount.value.value)];
      }),
    );
    assert.deepEqual(recognized, { design: 150, retail: 0, fees: -30 });
    const amounts = (table) =>
      table.cells.filter((cell) => cell.type === 'amount').map((cell) => Number(cell.value.value));
    assert.deepEqual(amounts(query('balance')), [1120]);
    assert.deepEqual(amounts(query('budget')), [30, 100, 70]);
    assert.deepEqual(amounts(query('tax')), [350, 450]);
  } finally {
    ledger.free();
  }
});

test('filed provenance and limit readings share the kernel query surface', async () => {
  const { readFile } = await import('node:fs/promises');
  const source = await readFile(
    new URL('../../crates/kernel/tests/fixtures/filed-limits.ax', import.meta.url),
    'utf8',
  );
  const ledger = new Ledger('2026-01-31');
  try {
    ledger.load(JSON.stringify([{ path: 'filed-limits.ax', text: source }]));
    assert.ok(
      JSON.parse(ledger.diagnostics()).every((diagnostic) => diagnostic.severity !== 'error'),
    );
    const query = (view, extra = {}) =>
      JSON.parse(ledger.query(JSON.stringify({ view, ...extra })));
    const limits = query('limits');
    assert.equal(limits.rows.length, 2);
    assert.deepEqual(
      limits.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value.value),
      ['30', '20', '-10', '30', '20', '-10'],
    );
    assert.equal(limits.cells.filter((cell) => cell.value === '150%').length, 2);
    assert.ok(limits.rows.every((row) => row.location !== null));
    const why = query('why', { target: 'filed-limits.ax:13' });
    assert.equal(why.rows.length, 1);
    assert.equal(why.cells[1].value, 'filed: 2025 for us by me');
    assert.equal(why.rows[0].location.span.start, source.indexOf('2026-04-15'));
  } finally {
    ledger.free();
  }
});

test('dynamic limit readings retain the actual same-day comparison', async () => {
  const { readFile } = await import('node:fs/promises');
  const text = await readFile(
    new URL('../../crates/kernel/tests/fixtures/limits-fx.ax', import.meta.url),
    'utf8',
  );
  const ledger = new Ledger('2026-01-31');
  try {
    ledger.load(JSON.stringify([{ path: 'limits-fx.ax', text }]));
    const table = JSON.parse(ledger.query(JSON.stringify({ view: 'limits' })));
    assert.deepEqual(
      table.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value),
      [
        { value: '3', unit: 'USD' },
        { value: '1', unit: 'USD' },
        { value: '-2', unit: 'USD' },
      ],
    );
    assert.equal(table.cells[6].value, '300%');
  } finally {
    ledger.free();
  }
});

test('nested require reparations share ordered locals and the normal effect path', async () => {
  const text = await readFile(
    new URL('../../crates/kernel/tests/fixtures/nested-else.ax', import.meta.url),
    'utf8',
  );
  const ledger = new Ledger('2026-01-31');
  try {
    ledger.load(JSON.stringify([{ path: 'nested-else.ax', text }]));
    assert.ok(
      JSON.parse(ledger.diagnostics()).every((diagnostic) => diagnostic.severity !== 'error'),
    );
    const tax = JSON.parse(ledger.query(JSON.stringify({ view: 'tax' })));
    assert.deepEqual(
      tax.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value),
      [{ value: '3', unit: 'USD' }],
    );
    assert.ok(tax.cells.some((cell) => cell.value === 'auditfirst'));
    const diagnostics = JSON.parse(ledger.query(JSON.stringify({ view: 'diagnostics' })));
    assert.ok(
      diagnostics.cells.some(
        (cell) => cell.value === '3 USD owed to vendor as auditfirst, due 2026-01-05',
      ),
    );
  } finally {
    ledger.free();
  }
});

test('temporal budgets retain legal ownership and restore dated allowances', async () => {
  const text = await readFile(
    new URL('../../crates/kernel/tests/fixtures/temporal-budget.ax', import.meta.url),
    'utf8',
  );
  const ledger = new Ledger('2026-03-31');
  try {
    ledger.load(JSON.stringify([{ path: 'temporal-budget.ax', text }]));
    assert.ok(
      JSON.parse(ledger.diagnostics()).every((diagnostic) => diagnostic.severity !== 'error'),
    );
    const query = (view, owner) => JSON.parse(ledger.query(JSON.stringify({ view, owner })));
    const amounts = (table) =>
      table.cells.filter((cell) => cell.type === 'amount').map((cell) => cell.value.value);
    assert.deepEqual(amounts(query('budget', 'me')), ['420', '400', '-20']);
    assert.deepEqual(amounts(query('budget', 'jordan')), ['0', '100', '100']);
    assert.deepEqual(amounts(query('limits', 'me')), ['420', '400', '-20']);
    assert.deepEqual(query('limits', 'jordan').rows, []);
  } finally {
    ledger.free();
  }
});

test('date views preserve source revision and edit history through dated properties and future checks', async () => {
  const ledger = new Ledger('2026-01-31');
  const text = await readFile(
    new URL('../../crates/kernel/tests/fixtures/date-views.ax', import.meta.url),
    'utf8',
  );
  const balances = () =>
    JSON.parse(ledger.query(JSON.stringify({ view: 'balance' })))
      .cells.filter((c) => c.type === 'amount')
      .map((c) => c.value.value);
  const warnings = () =>
    JSON.parse(ledger.diagnostics()).filter((d) => d.code === 'law' && d.severity === 'warning')
      .length;
  try {
    const original = ledger.load(JSON.stringify([{ path: 'date.ax', text }]));
    assert.deepEqual(balances(), ['820']);
    assert.equal(warnings(), 0);
    ledger.set_date('2026-02-15');
    assert.equal(ledger.revision(), original);
    assert.equal(warnings(), 1);
    assert.deepEqual(JSON.parse(ledger.sources()), [{ path: 'date.ax', text }]);
    const edited = ledger.replace('date.ax', text.replace('merchant 20 USD', 'merchant 40 USD'));
    ledger.set_date('2026-03-02');
    assert.equal(ledger.revision(), edited);
    assert.deepEqual(balances(), ['780']);
    assert.equal(ledger.undo(), true);
    assert.equal(ledger.revision(), original);
    assert.deepEqual(balances(), ['800']);
    ledger.set_date('2026-02-15');
    assert.equal(ledger.redo(), true);
    assert.equal(ledger.revision(), edited);
    assert.equal(warnings(), 1);
    ledger.set_date('2026-03-02');
    assert.deepEqual(balances(), ['780']);
    assert.throws(() => ledger.set_date('not-a-date'));
    assert.equal(ledger.revision(), edited);
    assert.deepEqual(balances(), ['780']);
    ledger.load(JSON.stringify([{ path: 'date.ax', text }]));
    assert.deepEqual(balances(), ['800'], 'load keeps the current book date');
  } finally {
    ledger.free();
  }
});
