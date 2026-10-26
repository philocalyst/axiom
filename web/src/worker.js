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
let ledger,
  analysis,
  analysisId = 0;
self.onmessage = async ({ data: { id, method, args, capture } }) => {
  try {
    await ready;
    if (method === 'initialize') {
      const candidate = new Ledger(args[0]);
      try {
        const revision = candidate.load(JSON.stringify(args[1]));
        ledger?.free();
        analysis?.free();
        analysis = null;
        analysisId++;
        ledger = candidate;
        self.postMessage({ id, value: revision });
      } catch (error) {
        candidate.free();
        throw error;
      }
      return;
    }
    let value;
    if (method === 'analyze') {
      const candidate = ledger.analyze(...args);
      analysis?.free();
      analysis = candidate;
      value = {
        id: ++analysisId,
        base_revision: analysis.base_revision(),
        revision: analysis.revision(),
        at: analysis.at(),
      };
    } else if (capture !== undefined) {
      if (!analysis || capture !== analysisId) throw new Error('Draft analysis has changed.');
      value = analysis[method](...args);
    } else {
      value = ledger[method](...args);
    }
    self.postMessage({ id, value });
  } catch (error) {
    self.postMessage({ id, error: String(error) });
  }
};
