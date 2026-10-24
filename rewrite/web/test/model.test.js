import { test } from 'node:test';
import assert from 'node:assert/strict';
import { zoomDays, dayNumber, dateText, cellText, tableRows, escapeHtml } from '../src/model.js';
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
