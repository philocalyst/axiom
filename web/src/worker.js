import init, { Ledger as SerialLedger } from '../pkg/axiom_web.js';
import { threads } from 'wasm-feature-detect';
let Ledger = SerialLedger;
const ready = (async () => {
  if (
    import.meta.env.VITE_AXIOM_THREADS === '1' &&
    self.crossOriginIsolated &&
    (navigator.hardwareConcurrency || 2) > 1 &&
    (await threads())
  ) {
    const url = new URL('../pkg-threads/axiom_web.js', self.location.href);
    const engine = await import(/* @vite-ignore */ url.href);
    await engine.default();
    await engine.initThreadPool(Math.min(4, navigator.hardwareConcurrency || 2));
    Ledger = engine.Ledger;
  } else {
    await init();
  }
})();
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
