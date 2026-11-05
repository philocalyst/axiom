import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { initSync, Ledger } from '../pkg/axiom_web.js';
import { dayNumber, tableRows } from '../src/model.js';
import { appendPlan, growthSource } from '../src/planning.js';

initSync({ module: await readFile(new URL('../pkg/axiom_web_bg.wasm', import.meta.url)) });
const base = await readFile(
  new URL('../../crates/kernel/tests/fixtures/planning-product.ax', import.meta.url),
  'utf8',
);
const spec = { until: dayNumber('2026-03-31'), infer: false, paths: 17 };

test('real WASM exposes source planning and exact captured-draft financial and FI outcomes', () => {
  const ledger = new Ledger('2026-01-31');
  let analysis;
  try {
    const revision = ledger.load(
      JSON.stringify([
        { path: 'a.ax', text: base },
        { path: 'b.ax', text: 'entity other\n' },
      ]),
    );
    const plan = JSON.parse(ledger.query(JSON.stringify({ view: 'planning' })));
    assert.deepEqual(plan.diagnostics, []);
    assert.equal(
      tableRows(plan).find((row) => row.cells[1].value === 'Unassigned before routing').cells[3]
        .value.value,
      '875',
    );
    const ordinary = JSON.parse(ledger.forecast(JSON.stringify(spec)));
    assert.equal(ordinary.bands.at(-1).worth, '7100.00');
    assert.equal(
      ordinary.goals.rows.find((row) => row.name === 'goals/fi').observed.value,
      '4900.00',
    );
    const changed = base + '2026-01-31 plans/living now monthly 900 USD\n';
    analysis = ledger.analyze(
      JSON.stringify([
        { path: 'a.ax', text: changed },
        { path: 'b.ax', text: 'entity other\n// Captured together\n' },
      ]),
    );
    assert.deepEqual(JSON.parse(analysis.preview()).source_diagnostics, []);
    const documents = JSON.parse(analysis.documents());
    const scenario = JSON.parse(
      ledger.forecast(
        JSON.stringify({
          ...spec,
          scenarios: documents
            .filter((doc) => !doc.readOnly)
            .map(({ path, text }) => ({ path, text })),
        }),
      ),
    );
    assert.equal(scenario.bands.at(-1).worth, '7300.00');
    assert.equal(scenario.goals.rows.find((row) => row.name === 'goals/fi').target, '270000');
    assert.equal(ledger.revision(), revision);
    ledger.apply(
      revision,
      JSON.stringify([
        { file: 0, span: { start: 0, end: Buffer.byteLength(base) }, text: changed },
        {
          file: 1,
          span: { start: 0, end: Buffer.byteLength('entity other\n') },
          text: 'entity other\n// Captured together\n',
        },
      ]),
    );
    assert.equal(JSON.parse(ledger.forecast(JSON.stringify(spec))).bands.at(-1).worth, '7300.00');
    assert.equal(ledger.undo(), true);
    assert.equal(ledger.revision(), revision);
    assert.deepEqual(JSON.parse(ledger.sources()), [
      { path: 'a.ax', text: base },
      { path: 'b.ax', text: 'entity other\n' },
    ]);
  } finally {
    analysis?.free();
    ledger.free();
  }
});

test('real source spans stage growth and every generated cashflow policy compiles through WASM', () => {
  const ledger = new Ledger('2026-01-31');
  try {
    ledger.load(JSON.stringify([{ path: 'a.ax', text: base }]));
    const plan = JSON.parse(ledger.query(JSON.stringify({ view: 'planning' })));
    const growth = tableRows(plan).find((row) => row.cells[2].value === 'growth');
    const changed = growthSource(base, growth, '5.25');
    assert.deepEqual(JSON.parse(ledger.preview('a.ax', changed)).source_diagnostics, []);
    const result = JSON.parse(
      ledger.forecast(JSON.stringify({ ...spec, scenarios: [{ path: 'a.ax', text: changed }] })),
    );
    assert.equal(result.bands.at(-1).worth, '7142.97');
    const common = {
      caption: 'Added',
      monthly: '25',
      unit: 'USD',
      holding: 'checking',
      on: '26',
      from: '2026-02-01',
      floor: '100',
      threshold: '1100',
      rising: '2',
    };
    const id = '00000000-0000-4000-8000-000000000001';
    for (const fields of [
      { lane: 'spend', policy: 'fixed', party: 'merchant' },
      { lane: 'income', policy: 'fixed', party: 'employer' },
      { lane: 'match', policy: 'fixed', party: 'employer' },
      { lane: 'keep', policy: 'fixed', party: 'retirement', security: 'FUND' },
      { lane: 'keep', policy: 'emergency', party: 'savings' },
      { lane: 'keep', policy: 'residual', party: 'retirement', security: 'FUND' },
    ]) {
      const text = appendPlan(base, { ...common, ...fields }, id);
      assert.deepEqual(
        JSON.parse(ledger.preview('a.ax', text)).source_diagnostics,
        [],
        JSON.stringify(fields),
      );
    }
  } finally {
    ledger.free();
  }
});
