import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { initSync, Ledger } from '../pkg/axiom_web.js';
import { appendGoal, archiveSource } from '../src/goals.js';
import { dayNumber } from '../src/model.js';

initSync({ module: await readFile(new URL('../pkg/axiom_web_bg.wasm', import.meta.url)) });
const id = '00000000-0000-4000-8000-000000000001';
const base =
  'use std\nbase USD\naccount assets/home : bank\nopening 2026-01-01\n  assets/home 700 USD\n';
const fields = {
  caption: 'Hôme "deposit"\\next\n🦀',
  target: '600',
  due: '2026-03-31',
  metric: 'liquid',
  unit: 'USD',
};
const spec = JSON.stringify({ until: dayNumber(fields.due), paths: 17, infer: false });

test('real WASM carries typed deadline/off-grid observations and adapter-only unit diagnostics', async () => {
  const ledger = new Ledger('2026-01-31');
  try {
    for (const fixture of ['forecast-goals', 'forecast-goals-invalid-unit']) {
      const text = await readFile(
        new URL(`../../crates/kernel/tests/fixtures/${fixture}.ax`, import.meta.url),
        'utf8',
      );
      ledger.load(JSON.stringify([{ path: `${fixture}.ax`, text }]));
      assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
      const result = JSON.parse(ledger.forecast(spec));
      if (fixture === 'forecast-goals') {
        const home = result.goals.rows.find((row) => row.caption === 'Home');
        assert.equal(home.coverage, 'deadline');
        assert.equal(home.target, '600');
        assert.equal(home.observed.value, '500');
        assert.equal(home.attained, false);
        assert.equal(home.first_observed, dayNumber('2026-01-31'));
        assert.equal(home.samples, null);
        assert.equal(result.goals.rows.find((row) => row.metric === 'worth').coverage, 'off_grid');
      } else {
        assert.deepEqual(result.diagnostics, []);
        assert.equal(result.goals.diagnostics[0].code, 'unit_mismatch');
        assert.equal(result.goals.diagnostics[0].path, `${fixture}.ax`);
      }
    }
  } finally {
    ledger.free();
  }
});

test('ordinary generated source previews all drafts, round-trips captions, archives at origin and undoes', () => {
  const ledger = new Ledger('2026-01-31');
  let analysis;
  try {
    ledger.load(
      JSON.stringify([
        { path: 'a.ax', text: base },
        { path: 'b.ax', text: 'entity vendor\n' },
      ]),
    );
    const original = ledger.revision();
    const text = appendGoal(base, fields, id);
    analysis = ledger.analyze(
      JSON.stringify([
        { path: 'a.ax', text },
        {
          path: 'b.ax',
          text: 'kind flags\n  has enabled bool\nentity vendor : flags\n  enabled 1 USD\n',
        },
      ]),
    );
    assert.ok(
      JSON.parse(analysis.preview()).source_diagnostics.some((item) => item.severity === 'error'),
    );
    assert.equal(ledger.revision(), original);
    analysis.free();
    analysis = ledger.analyze(JSON.stringify([{ path: 'a.ax', text }]));
    const preview = JSON.parse(analysis.preview());
    assert.deepEqual(preview.source_diagnostics, []);
    assert.deepEqual(
      JSON.parse(ledger.preview('a.ax', text)).source_diagnostics,
      preview.source_diagnostics,
    );
    ledger.apply(
      original,
      JSON.stringify([{ file: 0, span: { start: 0, end: Buffer.byteLength(base) }, text }]),
    );
    const row = JSON.parse(ledger.forecast(spec)).goals.rows[0];
    assert.equal(row.caption, fields.caption);
    assert.equal(row.name, `goals/g-${id}`);
    assert.equal(row.path, 'a.ax');
    const archived = text + archiveSource(row, '2026-01-31');
    assert.deepEqual(JSON.parse(ledger.preview('a.ax', archived)).source_diagnostics, []);
    ledger.apply(
      ledger.revision(),
      JSON.stringify([
        { file: 0, span: { start: 0, end: Buffer.byteLength(text) }, text: archived },
      ]),
    );
    assert.equal(JSON.parse(ledger.forecast(spec)).goals, undefined);
    assert.equal(ledger.undo(), true);
    assert.equal(JSON.parse(ledger.forecast(spec)).goals.rows[0].caption, fields.caption);
    assert.equal(ledger.undo(), true);
    assert.equal(ledger.revision(), original);
    assert.equal(ledger.redo(), true);
    assert.equal(JSON.parse(ledger.forecast(spec)).goals.rows.length, 1);
  } finally {
    analysis?.free();
    ledger.free();
  }
});

test('full machine-name and suffix collisions are rejected by the same all-source preview', () => {
  const ledger = new Ledger('2026-01-31');
  try {
    for (const [before, code] of [
      [base + `entity goals/g-${id}\n`, 'duplicate'],
      [
        `use std\nbase USD\naccount assets/g-${id} : bank\nentity vendor\n2026-02-01 g-${id} -> vendor 1 USD\n`,
        'ambiguous_name',
      ],
    ]) {
      ledger.load(JSON.stringify([{ path: 'book.ax', text: before }]));
      assert.deepEqual(JSON.parse(ledger.diagnostics()), []);
      const analysis = ledger.analyze(
        JSON.stringify([{ path: 'book.ax', text: appendGoal(before, fields, id) }]),
      );
      try {
        assert.ok(
          JSON.parse(analysis.preview()).source_diagnostics.some(
            (item) => item.code === code && item.severity === 'error',
          ),
        );
      } finally {
        analysis.free();
      }
    }
  } finally {
    ledger.free();
  }
});
