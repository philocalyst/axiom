// Compare complete serialized results from the release CLI and real WASM.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { initSync, Ledger as EngineLedger } from '../pkg/axiom_web.js';
import { dayNumber } from '../src/model.js';
const Ledger = process.env.AXIOM_TRACE_PATH
  ? (await import('./trace-ledger.mjs')).traceLedger(EngineLedger, process.env.AXIOM_TRACE_PATH)
  : EngineLedger;
const root = new URL('../../', import.meta.url);
const binary = process.env.AXIOM_NATIVE_BIN || fileURLToPath(new URL('target/release/axiom', root));
let project = fileURLToPath(new URL('examples/household.ax', root));
let at = '2026-03-31';
let tables = 0;
let workflows = 0;
const observedStatuses = new Map();
initSync({ module: await readFile(new URL('../pkg/axiom_web_bg.wasm', import.meta.url)) });
let ledger = new Ledger(at);
try {
  ledger.load(JSON.stringify([{ path: 'household.ax', text: await readFile(project, 'utf8') }]));
  function native(command, ...args) {
    return nativeWithOwner(undefined, command, ...args);
  }
  function nativeWithOwner(owner, command, ...args) {
    const context = ['-C', project, '--today', at, '--json'];
    if (owner) context.push('--for', owner);
    const key = `${project}:${at}:${owner ?? ''}`;
    if (command !== 'forecast' && !observedStatuses.has(key)) {
      const checked = spawnSync(binary, [...context, 'check'], { encoding: 'utf8' });
      assert.ok([0, 1].includes(checked.status), checked.error || checked.stderr);
      JSON.parse(checked.stdout);
      observedStatuses.set(key, checked.status);
    }
    const result = spawnSync(binary, [...context, command, ...args], { encoding: 'utf8' });
    assert.ok([0, 1].includes(result.status), `${command}: ${result.error || result.stderr}`);
    const value = JSON.parse(result.stdout);
    const expectedExit =
      (command !== 'forecast' && observedStatuses.get(key) === 1) ||
      value.diagnostics?.some((diagnostic) => diagnostic.severity === 'error') ||
      value.goals?.diagnostics.some((diagnostic) => diagnostic.severity === 'error')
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
    ['semantic-contracts/dynamic-kind-shadow', '2026-01-31'],
    ['semantic-contracts/tagged-purpose', '2026-01-31'],
    ['semantic-contracts/dated-selector', '2026-02-28'],
    ['capital-boundary/current', '2026-01-31'],
    ['stock-split/disposal', '2026-01-31'],
    ['stock-split/claim', '2026-01-31'],
    ['stock-split/sixth', '2026-01-31'],
    ['member-projection/member', '2026-01-31'],
    ['member-projection/transitive', '2026-01-31'],
    ['member-projection/dated', '2026-02-28'],
    ['overdue/invoice', '2026-02-02'],
    ['overdue/return', '2026-02-02'],
    ['measure-laws', '2026-02-02'],
    ['outside-pending-void', '2026-01-24'],
    ['outside-pending-void', '2026-01-26'],
    ['contract-post-flow-outside', '2026-01-31'],
    ['ownership-core/mixed', '2026-02-04'],
    ['ownership-core/mixed', '2026-02-06'],
    ['ownership-core/returned-reward', '2027-01-19'],
    ['ownership-core/returned-reward', '2027-01-21'],
    ['ownership-core/precision', '2026-01-31'],
    ['ownership-core/self-derived', '2026-01-06'],
    ['source-programs/acquisition-and-coverage', '2026-02-02'],
    ['source-programs/acquisition-and-coverage', '2026-02-03'],
    ['source-programs/acquisition-and-coverage', '2026-02-06'],
    ['source-programs/acquisition-and-coverage', '2026-02-20'],
    ['calendar-coarse', '2026-01-01'],
    ['calendar-coarse', '2026-02-20'],
    ['amount-normalization', '2026-01-04'],
    ['amount-normalization', '2026-01-16'],
    ['unit-selection/unit-lifo', '2026-01-31'],
    ['keyed-parameters/named', '2026-01-31'],
    ['keyed-parameters/two-names', '2026-01-31'],
    ['keyed-parameters/dated-names', '2026-01-31'],
    ['keyed-parameters/dated-before-change', '2026-01-31'],
    ['keyed-parameters/undated-schedule', '2026-01-31'],
    ['against/hsa-linked', '2025-12-31'],
    ['planned-cashflow', '2026-01-31'],
    ['frontier-extrema', '2026-01-15'],
    ['frontier-extrema', '2026-02-15'],
    ['frontier-extrema', '2027-01-31'],
    ['forecast-goals', '2026-01-31'],
    ['forecast-goals-invalid-unit', '2026-01-31'],
    ['forecast-goals-sampled', '2026-05-15'],
    ['lots/valuation', '2026-02-28'],
  ]) {
    project = fileURLToPath(new URL(`crates/kernel/tests/fixtures/${fixture}.ax`, root));
    at = date;
    ledger.free();
    ledger = new Ledger(at);
    ledger.load(
      JSON.stringify([
        { path: `${fixture.split('/').at(-1)}.ax`, text: await readFile(project, 'utf8') },
      ]),
    );
    for (const view of [
      'balance',
      'register',
      'flow',
      'lots',
      'parts',
      'gains',
      'tax',
      'claims',
      'timeline',
      'available',
      'contracts',
      'agenda',
      'budget',
      'streams',
    ]) {
      assert.deepEqual(
        JSON.parse(ledger.query(JSON.stringify({ view }))),
        native(view),
        `${fixture}: ${view}`,
      );
      tables += 1;
    }
    if (['planned-cashflow', 'forecast-goals', 'forecast-goals-invalid-unit'].includes(fixture)) {
      const result = JSON.parse(
        ledger.forecast(
          JSON.stringify({ until: dayNumber('2026-03-31'), paths: 17, infer: false }),
        ),
      );
      assert.deepEqual(
        result,
        native('forecast', '--until', '2026-03-31', '--paths', '17', '--no-infer'),
        `${fixture}: complete forecast`,
      );
      if (fixture === 'planned-cashflow')
        assert.deepEqual(
          result.bands.map((band) => band.worth),
          ['1000', '3100', '5200'],
        );
    }
    if (fixture === 'forecast-goals-sampled') {
      for (const [requested, evaluated] of [
        [17, 24],
        [4096, 4096],
      ]) {
        const result = JSON.parse(
          ledger.forecast(
            JSON.stringify({ until: dayNumber('2026-08-31'), paths: requested, seed: 42 }),
          ),
        );
        assert.deepEqual(
          result,
          native('forecast', '--until', '2026-08-31', '--paths', String(requested), '--seed', '42'),
          `sampled goals: ${requested} requested paths`,
        );
        assert.deepEqual(result.goals.rows.find((row) => row.metric === 'liquid').samples, {
          attained: 0,
          ever_observed: evaluated,
          evaluated,
        });
        assert.equal(result.goals.rows.find((row) => row.metric === 'worth').samples, null);
      }
    }
    if (fixture === 'lots/valuation') {
      for (const owner of ['me', 'jordan']) {
        for (const target of ['broker', 'client']) {
          for (const date of ['2025-12-31', '2026-01-31', '2026-02-28']) {
            const query = { view: 'lots', owner, target, at: dayNumber(date) };
            assert.deepEqual(
              JSON.parse(ledger.query(JSON.stringify(query))),
              nativeWithOwner(owner, 'lots', target, '--at', date),
              `${fixture}: ${owner} ${target} at ${date}`,
            );
            tables += 1;
          }
        }
      }
    }
    if (fixture === 'ownership-core/mixed') {
      for (const owner of ['me', 'jordan']) {
        for (const view of ['balance', 'register', 'flow', 'claims', 'tax', 'available']) {
          assert.deepEqual(
            JSON.parse(ledger.query(JSON.stringify({ view, owner }))),
            nativeWithOwner(owner, view),
            `${fixture} at ${at}: ${owner} ${view}`,
          );
          tables += 1;
        }
      }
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
    ledger.load(
      JSON.stringify([
        { path: `${fixture.split('/').at(-1)}.ax`, text: await readFile(project, 'utf8') },
      ]),
    );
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
  for (const [fixture, date, until] of [
    ['available-tax', '2026-12-31', '2027-04-15'],
    ['overdue/invoice', '2026-02-02', '2026-03-31'],
    ['stock-split/disposal', '2026-01-09', '2026-01-31'],
    ['stock-split/claim', '2026-01-09', '2026-01-31'],
    ['forecast-category-order', '2026-04-01', '2026-05-31'],
    ['future-checks/unknown-covered-motion', '2026-01-31', '2026-02-28'],
    ['watch-subscriptions/captured-switch-property/axiom', '2026-01-02', '2026-04-30'],
    ['ownership-core/mixed', '2026-02-04', '2026-03-31'],
    ['ownership-core/self-derived', '2026-01-03', '2026-02-28'],
    ['outside-pending-void', '2026-01-24', '2026-02-28'],
    ['source-programs/acquisition-and-coverage', '2026-02-02', '2026-03-31'],
    ['calendar-coarse', '2026-01-01', '2026-04-30'],
    ['amount-normalization', '2026-01-04', '2026-03-31'],
    ['unit-selection/unit-lifo', '2026-01-02', '2026-02-28'],
    ['keyed-parameters/undated-schedule', '2026-01-02', '2026-03-31'],
    ['frontier-extrema', '2026-02-15', '2026-03-31'],
  ]) {
    project = fileURLToPath(new URL(`crates/kernel/tests/fixtures/${fixture}.ax`, root));
    at = date;
    const source = {
      path: `${fixture.split('/').at(-1)}.ax`,
      text: await readFile(project, 'utf8'),
    };
    const expectedForecast = native('forecast', '--until', until, '--paths', '7', '--seed', '42');
    const expected = new Map(
      ['available', 'balance', 'tax', 'register'].map((view) => [view, native(view)]),
    );
    for (const first of ['available', 'forecast', 'balance']) {
      ledger.free();
      ledger = new Ledger(at);
      ledger.load(JSON.stringify([source]));
      const forecast = () =>
        JSON.parse(
          ledger.forecast(
            JSON.stringify({ until: dayNumber(until), paths: 7, seed: 42, infer: true }),
          ),
        );
      if (first === 'forecast') assert.deepEqual(forecast(), expectedForecast, fixture);
      else {
        assert.deepEqual(
          JSON.parse(ledger.query(JSON.stringify({ view: first }))),
          expected.get(first),
          fixture,
        );
      }
      for (const [view, table] of expected) {
        assert.deepEqual(
          JSON.parse(ledger.query(JSON.stringify({ view }))),
          table,
          `${fixture}: ${first} then ${view}`,
        );
        tables += 1;
      }
      assert.deepEqual(forecast(), expectedForecast, `${fixture}: ${first} then forecast`);
      workflows += 1;
    }
  }
  project = fileURLToPath(new URL('crates/kernel/tests/fixtures/forecast-category-order.ax', root));
  at = '2026-04-01';
  ledger.free();
  ledger = new Ledger(at);
  ledger.load(
    JSON.stringify([{ path: 'forecast-category-order.ax', text: await readFile(project, 'utf8') }]),
  );
  const seeded = [];
  for (const seed of ['9007199254740993', '9007199254740994']) {
    // Pass JSON text directly: a JavaScript Number cannot represent the first seed.
    const actual = JSON.parse(
      ledger.forecast(
        `{"until":${dayNumber('2026-05-31')},"paths":32,"seed":${seed},"infer":true}`,
      ),
    );
    assert.deepEqual(
      actual,
      native('forecast', '--until', '2026-05-31', '--paths', '32', '--seed', seed),
      `full-width seed ${seed}`,
    );
    seeded.push(actual.bands);
  }
  assert.notDeepEqual(seeded[0], seeded[1], 'distinct u64 seeds retain their low bits');
  console.log(
    `Native/WASM parity passed: ${tables} complete query tables, 17 varying paths, 4096 identical paths, four expected loan programs, ${workflows} query-order workflows and two full-width seeds.`,
  );
} finally {
  ledger.free();
}
