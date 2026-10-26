// Opt-in capture for replaying every native-checked operation in real browser workers.
import { writeFileSync } from 'node:fs';

export function traceLedger(EngineLedger, tracePath) {
  const calls = [];
  process.once('exit', () => writeFileSync(tracePath, JSON.stringify(calls)));
  return class Ledger {
    constructor(...args) {
      const ledger = new EngineLedger(...args);
      calls.push({ method: 'new', args });
      return new Proxy(ledger, {
        get(target, name) {
          const member = Reflect.get(target, name);
          if (typeof member !== 'function') return member;
          return (...args) => {
            const result = member.apply(target, args);
            calls.push({ method: name, args, result });
            return result;
          };
        },
      });
    }
  };
}
