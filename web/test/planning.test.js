import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  appendPlan,
  planAmendment,
  fiSource,
  forecastComparison,
  growthSource,
} from '../src/planning.js';

const id = '00000000-0000-4000-8000-000000000001';
const fields = {
  caption: 'Living 🦀',
  lane: 'spend',
  policy: 'fixed',
  monthly: '9007199254740993.01',
  unit: 'USD',
  holding: 'checking',
  party: 'merchant',
  on: '15',
  from: '2026-02-01',
  floor: '100',
  threshold: '1000',
};

test('plan source preserves exact amounts and distinct amendment and contract identities', () => {
  const source = appendPlan('base USD\r\n', fields, id);
  assert.match(source, /monthly 9007199254740993.01 USD\r\n/);
  assert.match(source, new RegExp(`contract plans/p-${id}/payment with merchant`));
  assert.match(source, /monthly on 15 from checking/);
  assert.doesNotMatch(source, /budget |opening |goal/);
  for (const invalid of ['1e6', '-1', '1\nentity injected', 'NaN'])
    assert.throws(() => appendPlan('', { ...fields, monthly: invalid }, id));
  assert.throws(() => appendPlan('', { ...fields, party: 'merchant\nentity injected' }, id));
  assert.throws(() => appendPlan('', { ...fields, on: '28' }, id));
});

test('emergency clipping and residual security purchases author one ordinary causal cash path', () => {
  const emergency = appendPlan(
    '',
    { ...fields, lane: 'keep', policy: 'emergency', party: 'savings' },
    id,
  );
  assert.match(
    emergency,
    /min\(value\(plans\/.*\.monthly, USD\), max\(value\(plans\/.*\.threshold, USD\) - stock\(savings, USD\)/,
  );
  assert.match(emergency, /monthly on 27 from checking/);
  const residual = appendPlan(
    '',
    { ...fields, lane: 'keep', policy: 'residual', party: 'market', security: 'FUND' },
    id,
  );
  assert.match(residual, /monthly 0 USD/);
  assert.match(residual, /buy FUND for \(max\(stock\(checking, USD\)/);
  assert.match(residual, /monthly on 28 from checking/);
  assert.throws(() => appendPlan('', { ...fields, policy: 'emergency' }, id));
  assert.throws(() =>
    appendPlan('', { ...fields, lane: 'keep', policy: 'emergency', security: 'FUND' }, id),
  );
});

test('amendments and FI assumptions remain ordinary source', () => {
  const row = {
    cells: [
      { value: `plans/p-${id}` },
      {},
      {},
      { value: { unit: 'USD' } },
      {},
      {},
      {},
      {},
      { value: 'emergency' },
    ],
  };
  const source = planAmendment(
    row,
    { monthly: '625', threshold: '6000', floor: '100' },
    '2026-01-31',
  );
  assert.equal(source.split('\n').filter(Boolean).length, 3);
  assert.match(source, /now threshold 6000 USD/);
  const fi = fiSource(
    { caption: 'Work optional', withdrawal: '4', due: '2056-12-31', account: 'checking' },
    id,
  );
  assert.match(fi, /: forecast-fi-goal/);
  assert.match(fi, /withdrawal 4%/);
  assert.doesNotMatch(fi, /reserve|require|target|300000/);
});

test('forecast comparison renders exact shared results without calculating money in JavaScript', () => {
  const result = {
    unit: 'USD',
    diagnostics: [],
    bands: [{ day: 20484, committed: '9007199254740993.01', worth: '9007199254740993.01' }],
  };
  const rendered = forecastComparison(result, result);
  assert.equal((rendered.match(/9007199254740993.01/g) || []).length, 4);
});

test('growth edits use exact UTF-8 source spans and rebase unrelated drafts conservatively', () => {
  const before = '// 🦀\ncommodity FUND : security\n  grows 4% yearly\n';
  const start = Buffer.byteLength(before.split('grows')[0]);
  const end = start + Buffer.byteLength('grows 4% yearly');
  const row = { location: { span: { start, end } }, cells: Array.from({ length: 9 }, () => ({})) };
  row.cells[8] = { value: 'growth-present' };
  assert.match(growthSource(before, row, '5.25'), /grows 5.25% yearly/);
  assert.match(
    growthSource(before + '// other draft\n', row, '5.25', before),
    /grows 5.25% yearly/,
  );
  assert.match(growthSource('// first\n' + before, row, '5.25', before), /grows 5.25% yearly/);
  assert.throws(() => growthSource(before.replace('4%', '6%'), row, '5.25', before), /draft edits/);
});
