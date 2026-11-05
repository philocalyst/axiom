// Complete pure/native/WASM import results; only native filesystem provenance differs.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { initSync, Ledger } from '../pkg/axiom_web.js';

const root = new URL('../../', import.meta.url);
const binary = process.env.AXIOM_NATIVE_BIN || fileURLToPath(new URL('target/debug/axiom', root));
const pure =
  process.env.AXIOM_PURE_IMPORT_BIN ||
  fileURLToPath(new URL('target/debug/examples/preview', root));
initSync({ module: await readFile(new URL('../pkg/axiom_web_bg.wasm', import.meta.url)) });
function run(command, args) {
  const output = spawnSync(command, args, { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  assert.equal(output.status, 0, String(output.error || output.stderr));
  return JSON.parse(output.stdout);
}

test('real WASM exposes declared import options and equals every pure/native preview field', async () => {
  const project = await mkdtemp(join(tmpdir(), 'axiom-import-web-'));
  const ledger = new Ledger('2026-01-31');
  try {
    const source =
      'account checking : bank\naccount savings : bank\nentity client\ncommodity EUR\nformat bankcsv\n  date date\n  amount amount\n  memo memo\n' +
      'format percent\n  date date "YYYY%MM%DD"\n  amount amount\n  memo memo\n' +
      'format short\n  date date "YY/M/D"\n  amount amount\n  memo memo\n' +
      'format temporal\n  date date "strptime:%Y-%jT%H:%M:%SZ"\n  amount amount\n  memo memo\n' +
      'purpose sales : income\nformat processor\n  date date\n  amount net\n  gross gross\n  fee fee\n  category category\n  category "Sales" is #sales\n  object object\n  party party\n  id id\n  balance balance\n';
    const book = join(project, 'book.ax');
    await writeFile(book, source);
    const revision = ledger.load(JSON.stringify([{ path: 'book.ax', text: source }]));
    assert.deepEqual(JSON.parse(ledger.import_options()), run(pure, [book, '--options']));
    assert.deepEqual(JSON.parse(ledger.import_options()), {
      accounts: ['checking', 'savings'],
      formats: ['bankcsv', 'camt053', 'csv', 'ofx', 'percent', 'processor', 'short', 'temporal'],
    });
    let csv = 'id,date,payee,amount,unit,account,memo\n';
    for (let row = 0; row < 10000; row += 1) {
      csv += `fit-${row},2026-01-05,Client,-1.25,USD,checking,Invoice ${row}\n`;
    }
    const fixtures = new URL('../../crates/host/tests/fixtures/statements/', import.meta.url);
    const cases = [
      ['ten-thousand.csv', 'csv', undefined, csv],
      ['bank.ofx', 'ofx', 'checking', await readFile(new URL('bank.ofx', fixtures), 'utf8')],
      ['bank.xml', 'ofx', 'checking', await readFile(new URL('bank.xml', fixtures), 'utf8')],
      [
        'camt053.xml',
        'camt053',
        'checking',
        await readFile(new URL('camt053.xml', fixtures), 'utf8'),
      ],
      [
        'camt053-memo-lines.xml',
        'camt053',
        'checking',
        await readFile(new URL('camt053-memo-lines.xml', fixtures), 'utf8'),
      ],
      ['custom.csv', 'bankcsv', 'checking', 'date,amount,memo\n2026-01-05,12.34,Custom adapter\n'],
      [
        'processor.csv',
        'processor',
        'checking',
        'date,net,gross,fee,category,object,party,id,balance\n2026-01-05,96.80,100,3.20,Sales,invoice,client,payout,96.80\n',
      ],
      [
        'percent.csv',
        'percent',
        'checking',
        'date,amount,memo\n2026%01%05,12.34,Literal percent\n',
      ],
      ['short.csv', 'short', 'checking', 'date,amount,memo\n26/1/5,12.34,Variable date\n'],
      [
        'ordinal.csv',
        'temporal',
        'checking',
        'date,amount,memo\n2026-005T00:30:00Z,12.34,Native date parser\n',
      ],
    ];
    const comparisons = [];
    for (const [filename, format, account, text] of cases) {
      const input = join(project, filename);
      await writeFile(input, text);
      const expected = run(pure, [book, input, format, account || '']);
      const native = run(binary, [
        '-C',
        project,
        '--today',
        '2026-01-31',
        '--json',
        'import',
        input,
        '--format',
        format,
        ...(account ? ['--account', account] : []),
      ]);
      assert.equal(native.inputs.length, 1);
      assert.equal(native.inputs[0].path, input);
      // Host file provenance is explicit; pure and embedded callers supply text.
      native.inputs[0].path = null;
      assert.deepEqual(native, expected, `native/pure ${filename}`);
      const embedded = ledger.import_preview(text, format, account);
      assert.deepEqual(JSON.parse(embedded), expected, `WASM/pure ${filename}`);
      assert.equal(embedded, JSON.stringify(expected), `WASM/pure JSON bytes ${filename}`);
      assert.equal(
        JSON.stringify(native),
        embedded,
        `native/WASM normalized JSON bytes ${filename}`,
      );
      if (format === 'processor') {
        assert.equal(expected.added, 2);
        assert.match(expected.text, /checking <- client 100 USD #sales of invoice/);
        assert.match(expected.text, /\n  - 3.20 USD #fees\n/);
        assert.match(expected.text, /2026-01-05 checking = 96.80 USD\n$/);
        const draft = JSON.parse(ledger.preview('import.ax', expected.text));
        assert.deepEqual(draft.diagnostics, []);
        assert.equal(
          draft.balance.cells.find((cell) => cell.type === 'amount').value.value,
          '96.80',
        );
        const committed = new Ledger('2026-01-31');
        try {
          committed.load(
            JSON.stringify([
              { path: 'book.ax', text: source },
              { path: 'import.ax', text: expected.text },
            ]),
          );
          const again = JSON.parse(committed.import_preview(text, format, account));
          assert.equal(again.added, 0);
          assert.equal(again.duplicates, 1);
          assert.equal(again.text, '');
        } finally {
          committed.free();
        }
      }
      comparisons.push({
        filename,
        records: expected.records.length,
        completeJSONEqual: true,
        nativePathChecked: true,
        normalizedJSONSha256: createHash('sha256').update(embedded).digest('hex'),
      });
      assert.equal(ledger.revision(), revision, 'preview cannot mutate the book');
    }
    if (process.env.AXIOM_IMPORT_PROOF) {
      await writeFile(process.env.AXIOM_IMPORT_PROOF, JSON.stringify({ comparisons }, null, 2));
    }
    const batch = await readFile(new URL('camt053-batch.xml', fixtures), 'utf8');
    assert.throws(() => ledger.import_preview(batch, 'camt053', 'checking'), /multiple TxDtls/);
    assert.equal(ledger.revision(), revision);
    assert.throws(
      () => ledger.import_preview('date,amount\n2026-01-05,1\n', 'missing', 'checking'),
      /unknown statement format/,
    );
    assert.equal(ledger.revision(), revision);
  } finally {
    ledger.free();
    await rm(project, { recursive: true, force: true });
  }
});
