// Compare complete serialized results from the release CLI and real WASM.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { initSync, Ledger } from '../pkg/axiom_web.js';
import { dayNumber } from '../src/model.js';
const root = new URL('../../', import.meta.url);
const binary = process.env.AXIOM_NATIVE_BIN || fileURLToPath(new URL('target/release/axiom', root));
let project = fileURLToPath(new URL('examples/household.ax', root));
let at = '2026-03-31';
let tables = 0;
initSync({ module: await readFile(new URL('../pkg/axiom_web_bg.wasm', import.meta.url)) });
let ledger = new Ledger(at);
try {
  ledger.load(JSON.stringify([{ path: 'household.ax', text: await readFile(project, 'utf8') }]));
  function native(command, ...args) {
    const result = spawnSync(binary, ['-C', project, '--today', at, '--json', command, ...args], {
      encoding: 'utf8',
    });
    const value = JSON.parse(result.stdout);
    const expectedExit = value.diagnostics?.some((diagnostic) => diagnostic.severity === 'error')
      ? 1
      : 0;
    assert.equal(result.status, expectedExit, `${command}: ${result.error || result.stderr}`);
    return value;
  }
  for (const [command, view] of [
    ['balance', 'balance'],
    ['register', 'register'],
    ['flow', 'flow'],
    ['lots', 'lots'],
    ['gains', 'gains'],
    ['claims', 'claims'],
    ['agenda', 'agenda'],
    ['contracts', 'contracts'],
    ['budget', 'budget'],
    ['streams', 'streams'],
    ['timeline', 'timeline'],
    ['tax', 'tax'],
    ['available', 'available'],
  ]) {
    assert.deepEqual(JSON.parse(ledger.query(JSON.stringify({ view }))), native(command), view);
    tables += 1;
  }
  const until = '2027-03-31';
  const forecast = JSON.parse(
    ledger.forecast(
      JSON.stringify({
        until: dayNumber(until),
        paths: 17,
        seed: 42,
        infer: true,
        scenarios: [],
      }),
    ),
  );
  assert.deepEqual(forecast, native('forecast', '--until', until, '--paths', '17', '--seed', '42'));
  project = fileURLToPath(new URL('examples/temporal.ax', root));
  at = '2026-05-31';
  ledger.free();
  ledger = new Ledger(at);
  ledger.load(JSON.stringify([{ path: 'temporal.ax', text: await readFile(project, 'utf8') }]));
  for (const recognition of ['cash', 'accrual', 'accrual-rounded']) {
    for (const [from, until] of [
      ['2026-01-01', '2026-01-31'],
      ['2026-02-01', '2026-02-28'],
      ['2026-01-31', '2026-02-01'],
    ]) {
      const query = { view: 'flow', recognition, from: dayNumber(from), until: dayNumber(until) };
      assert.deepEqual(
        JSON.parse(ledger.query(JSON.stringify(query))),
        native('flow', '--from', from, '--until', until, '--recognition', recognition),
        `${recognition}: ${from}..${until}`,
      );
      tables += 1;
    }
  }
  assert.deepEqual(
    JSON.parse(
      ledger.forecast(
        JSON.stringify({ until: dayNumber('2026-07-31'), paths: 4096, infer: false }),
      ),
    ),
    native('forecast', '--until', '2026-07-31', '--paths', '4096', '--no-infer'),
    'temporal forecast with identical path multiplicity',
  );
  for (const [fixture, date] of [
    ['realization', '2026-03-31'],
    ['wash-sale', '2026-02-28'],
    ['claims', '2026-01-15'],
    ['asset-parts', '2025-03-31'],
    ['field-projections', '2026-02-03'],
    ['debt-fields', '2026-01-02'],
    ['loan-funding', '2026-01-01'],
  ]) {
    project = fileURLToPath(new URL(`crates/kernel/tests/fixtures/${fixture}.ax`, root));
    at = date;
    ledger.free();
    ledger = new Ledger(at);
    ledger.load(JSON.stringify([{ path: `${fixture}.ax`, text: await readFile(project, 'utf8') }]));
    for (const view of [
      'balance',
      'register',
      'lots',
      'parts',
      'gains',
      'tax',
      'claims',
      'timeline',
      'available',
    ]) {
      assert.deepEqual(
        JSON.parse(ledger.query(JSON.stringify({ view }))),
        native(view),
        `${fixture}: ${view}`,
      );
      tables += 1;
    }
  }
  for (const fixture of [
    'zero-authored-opening',
    'partial-prepayment-no-keeps',
    'payoff-on-due-day',
    'payoff-then-new-draw',
  ]) {
    project = fileURLToPath(
      new URL(`crates/kernel/tests/fixtures/loan-reference/${fixture}.ax`, root),
    );
    at = '2026-01-15';
    ledger.free();
    ledger = new Ledger(at);
    ledger.load(JSON.stringify([{ path: `${fixture}.ax`, text: await readFile(project, 'utf8') }]));
    for (const view of ['balance', 'register', 'contracts', 'agenda']) {
      assert.deepEqual(
        JSON.parse(ledger.query(JSON.stringify({ view }))),
        native(view),
        `${fixture}: ${view}`,
      );
      tables += 1;
    }
    assert.deepEqual(
      JSON.parse(
        ledger.forecast(JSON.stringify({ until: dayNumber('2026-06-30'), paths: 7, infer: false })),
      ),
      native('forecast', '--until', '2026-06-30', '--paths', '7', '--no-infer'),
      `${fixture}: expected loan program`,
    );
  }
  console.log(
    `Native/WASM parity passed: ${tables} complete query tables, 17 varying paths, 4096 identical paths and four expected loan programs.`,
  );
} finally {
  ledger.free();
}
