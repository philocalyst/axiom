import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  zoomDays,
  dayNumber,
  timePosition,
  dateText,
  cellText,
  tableRows,
  escapeHtml,
  sourcePath,
  appendSource,
} from '../src/model.js';
test('zoom is monotonic and continuously spans weeks', () => {
  let previous = 0;
  let week = false;
  for (let zoom = 0; zoom <= 1000; zoom++) {
    const days = zoomDays(zoom);
    assert.ok(days >= previous);
    week ||= days === 7;
    previous = days;
  }
  assert.ok(week);
  assert.equal(previous, 36525);
});
test('dates round trip across leap and epoch boundaries', () => {
  for (const date of ['1969-12-31', '2000-02-29', '2026-10-23'])
    assert.equal(dateText(dayNumber(date)), date);
});
test('clipped history and future deadlines share the selected date axis', () => {
  const from = dayNumber('2024-02-27');
  const selected = { from, until: dayNumber('2024-03-05') };
  assert.equal(timePosition(from, selected), 0);
  assert.equal(timePosition(dayNumber('2024-02-29'), selected), 2 / 7);
  assert.equal(timePosition(dayNumber('2024-03-01'), selected), 3 / 7);
  assert.equal(timePosition(selected.until, selected), 1);
  assert.equal(timePosition(from, { from, until: from }), 0);
});
test('money never passes through floating point for display', () => {
  assert.equal(
    cellText({ type: 'amount', value: { value: '9007199254740993.01', unit: 'USD' } }),
    '9007199254740993.01 USD',
  );
  assert.equal(escapeHtml('<script>"'), '&lt;script&gt;&quot;');
});
test('flat table rows reconstruct the correct cells', () => {
  assert.deepEqual(
    tableRows({ rows: [{ cells: { start: 1, end: 3 } }], cells: [1, 2, 3, 4] })[0].cells,
    [2, 3],
  );
});
test('import destinations stay inside the source book', () => {
  assert.equal(sourcePath(' imports\\bank.ax '), 'imports/bank.ax');
  for (const path of [
    '../bank.ax',
    '/bank.ax',
    'C:\\bank.ax',
    '.git/bank.ax',
    'bank.csv',
    'a//bank.ax',
  ])
    assert.throws(() => sourcePath(path));
});
test('statement additions preserve existing content and line endings', () => {
  const addition = '2026-01-02 checking -> vendor 10 USD\n';
  assert.equal(appendSource('', addition), addition);
  assert.equal(appendSource('base USD', addition), `base USD\n${addition}`);
  assert.equal(
    appendSource('base USD\r\n', addition),
    `base USD\r\n${addition.replaceAll('\n', '\r\n')}`,
  );
});

test('calendar duration cells preserve zero and leap-month remainders', () => {
  for (const [value, expected] of [
    [{ months: 0, days: 0 }, '0d'],
    [{ months: 11, days: 30 }, '11m30d'],
    [{ months: 12, days: 1 }, '1y1d'],
    [{ months: 25, days: 2 }, '2y1m2d'],
    [{ months: -13, days: -1 }, '-1y-1m-1d'],
  ])
    assert.equal(cellText({ type: 'duration', value }), expected);
});
