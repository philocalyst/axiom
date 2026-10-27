import { test } from 'node:test';
import assert from 'node:assert/strict';
import { appendGoal, archiveSource, goalSummary, goalMarkup, goalMarkers } from '../src/goals.js';
import { dayNumber } from '../src/model.js';

const id = '00000000-0000-4000-8000-000000000001';
const fields = {
  caption: 'Home "deposit"\nnext',
  target: '9007199254740993.01',
  due: '2026-02-15',
  metric: 'liquid',
  unit: 'USD',
};
const day = dayNumber('2026-01-31');
const row = {
  name: `goals/g-${id}`,
  path: 'goals.ax',
  caption: '<Home>',
  metric: 'liquid',
  target: fields.target,
  due: dayNumber(fields.due),
  location: { file: 0, span: { start: 0, end: 10 } },
  coverage: 'off_grid',
  attained: null,
  observed: { day, value: '500' },
  first_observed: day,
  samples: { attained: 0, ever_observed: 24, evaluated: 24 },
};

test('goals author normal source with independent machine identity and exact decimal text', () => {
  const source = appendGoal('base USD\r\n', fields, id);
  assert.match(source, new RegExp(`entity goals/g-${id} : forecast-goal`));
  assert.ok(source.includes('name "Home \\"deposit\\"\\nnext"'));
  assert.ok(source.includes('target 9007199254740993.01 USD\r\n'));
  assert.ok(source.includes('use planning\r\n'));
  assert.equal(archiveSource(row, '2026-01-31'), `2026-01-31 goals/g-${id} now active false\n`);
  for (const invalid of ['1e3', '1\nentity injected', '', 'NaN'])
    assert.throws(() => appendGoal('', { ...fields, target: invalid }, id));
  assert.throws(() => appendGoal('', { ...fields, due: '2026-02-30' }, id));
  assert.throws(() => appendGoal('', fields, 'home'));
});

test('last-checkpoint frequencies do not claim off-grid deadline success or first-passage probability', () => {
  const text = goalSummary(row, 'USD').join('\n');
  assert.match(text, /no exact deadline result/);
  assert.match(text, /0\/24 sampled paths meet the threshold on 2026-01-31/);
  assert.match(text, /24\/24 crossed at an observed checkpoint/);
  assert.match(text, /may later fall/);
  assert.doesNotMatch(text, /probability|simulated paths|100%/);
  assert.match(
    goalSummary({ ...row, coverage: 'deadline', attained: false }, 'USD')[0],
    /Below threshold at deadline/,
  );
  assert.match(goalSummary({ ...row, coverage: 'horizon' }, 'USD')[0], /not yet covered/);
  assert.match(goalSummary({ ...row, coverage: 'cancelled' }, 'USD')[0], /cancelled/);
  assert.match(
    goalSummary(
      { ...row, coverage: { unavailable: 'missing_price' }, observed: { day, value: null } },
      'USD',
    )[0],
    /missing_price/,
  );
  assert.match(
    goalSummary({ ...row, metric: 'worth', samples: null }, 'USD').join(' '),
    /committed forecast; no sampled Worth probability/,
  );
});

test('cards and exact deadline markers follow the same continuous span including weeks', () => {
  const from = dayNumber('2026-02-12');
  const result = { unit: 'USD', goals: { rows: [row] } };
  const span = { from, until: from + 7 };
  assert.match(goalMarkup(result, span), /&lt;Home&gt;/);
  assert.doesNotMatch(goalMarkup(result, span), /goals\/g-00000000/);
  assert.match(goalMarkup(result, span), /Liquid · cash available after obligations/);
  assert.match(goalMarkup(result, span), /9007199254740993.01 USD/);
  const marker = goalMarkers(result, span);
  assert.ok(marker.includes(`left:${(3 / 7) * 100}%`));
  assert.match(marker, /2026-02-15/);
  assert.match(
    goalMarkup(result, { from: row.due + 1, until: row.due + 8 }),
    /<details.*outside selected span/,
  );
  assert.equal(goalMarkers(result, { from: row.due + 1, until: row.due + 8 }), '');
});
