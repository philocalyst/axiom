// A dedicated actor, matching production's worker -> Rayon worker arrangement.
self.onmessage = async ({ data: { calls, threads, engineURL } }) => {
  try {
    const engine = await import(engineURL);
    const exports = await engine.default();
    await engine.initThreadPool(threads);
    if (!(exports.memory.buffer instanceof SharedArrayBuffer)) throw new Error('unshared memory');
    let ledger;
    let checked = 0;
    const normalize = (value) =>
      typeof value === 'string' && /^[\[{]/.test(value) ? JSON.stringify(JSON.parse(value)) : value;
    try {
      for (const [index, { method, args, result }] of calls.entries()) {
        if (method === 'new') {
          if (ledger) throw new Error(`operation ${index}: previous ledger was not freed`);
          ledger = new engine.Ledger(...args);
        } else if (method === 'free') {
          ledger.free();
          ledger = undefined;
        } else {
          const actual = ledger[method](...args);
          if (normalize(actual) !== normalize(result)) {
            throw new Error(JSON.stringify({ index, method, args, actual, expected: result }));
          }
          checked++;
        }
      }
    } finally {
      ledger?.free();
    }
    self.postMessage({
      threads,
      checked,
      operations: calls.length,
      exact: true,
    });
  } catch (error) {
    self.postMessage({ error: String(error), stack: error.stack });
  }
};
