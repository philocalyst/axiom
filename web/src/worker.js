import init, { Ledger } from '../pkg/axiom_web.js';
const ready = init();
let ledger;
self.onmessage = async ({ data: { id, method, args } }) => {
  try {
    await ready;
    if (method === 'initialize') {
      const candidate = new Ledger(args[0]);
      try {
        const revision = candidate.load(JSON.stringify(args[1]));
        ledger?.free();
        ledger = candidate;
        self.postMessage({ id, value: revision });
      } catch (error) {
        candidate.free();
        throw error;
      }
      return;
    }
    const value = ledger[method](...args);
    self.postMessage({ id, value });
  } catch (error) {
    self.postMessage({ id, error: String(error) });
  }
};
