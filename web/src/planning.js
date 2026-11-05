import {
  appendSource,
  dateText,
  dayNumber,
  tableRows,
  cellText,
  escapeHtml as esc,
} from './model.js';
import { goalSummary } from './goals.js';

const lanes = ['income', 'spend', 'keep', 'match'];
const name = (text) => {
  if (!/^[\p{L}_][\p{L}\p{N}_/-]*$/u.test(text)) throw new Error('Choose a declared source name.');
  return text;
};
const amount = (text) => {
  if (!/^\d+(?:\.\d+)?$/.test(text)) throw new Error('Enter a nonnegative decimal amount.');
  return text;
};
const date = (text) => {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(text) || dateText(dayNumber(text)) !== text)
    throw new Error('Choose a valid date.');
  return text;
};

// This is an ordinary source proposal. The compiler admits names and units;
// the existing contract scheduler and fold decide every financial consequence.
export function planSource(fields, id) {
  if (!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id))
    throw new Error('A plan needs a qualified machine name.');
  if (!lanes.includes(fields.lane)) throw new Error('Choose Income, Spend, Keep or Match.');
  const policy = fields.policy || 'fixed';
  if (!['fixed', 'emergency', 'residual'].includes(policy))
    throw new Error('Choose a routing policy.');
  if (policy !== 'fixed' && fields.lane !== 'keep')
    throw new Error('Emergency and residual routing belong to Keep.');
  if (policy === 'fixed' && !/^(?:[1-9]|1\d|2[0-6])$/.test(fields.on))
    throw new Error(
      'Choose a monthly payment day from 1 to 26. Routing follows on days 27 and 28.',
    );
  if (fields.security && (fields.lane !== 'keep' || policy === 'emergency'))
    throw new Error('Security purchases belong to fixed or residual Keep.');
  const qualified = `plans/p-${id}`;
  const direction = ['income', 'match'].includes(fields.lane) ? 'into' : 'from';
  const purpose = fields.purpose ? ` #${name(fields.purpose)}` : '';
  const unit = name(fields.unit),
    holding = name(fields.holding),
    party = name(fields.party);
  const security = fields.security ? name(fields.security) : '';
  const monthly = policy === 'residual' ? '0' : amount(fields.monthly);
  let properties = `  policy ${policy}\n`;
  let payment = `${qualified}.monthly`;
  let on = fields.on;
  if (policy !== 'fixed') {
    properties += `  floor ${amount(fields.floor)} ${unit}\n`;
    payment = `max(stock(${holding}, ${unit}) - value(${qualified}.floor, ${unit}), empty)`;
    on = '28';
  }
  if (policy === 'emergency') {
    properties += `  threshold ${amount(fields.threshold)} ${unit}\n`;
    payment = `min(value(${qualified}.monthly, ${unit}), max(value(${qualified}.threshold, ${unit}) - stock(${party}, ${unit}), empty), ${payment})`;
    on = '27';
  }
  if (security) properties += `  security ${security}\n`;
  const buy = security ? `buy ${security} for ` : '';
  const rising =
    policy === 'fixed' && fields.rising ? `  rising ${amount(fields.rising)}% yearly\n` : '';
  return `use planning\nentity ${qualified} : forecast-plan-line\n  name ${JSON.stringify(fields.caption)}\n  lane ${fields.lane}\n  monthly ${monthly} ${unit}\n${properties}contract ${qualified}/payment with ${party}\n  ${buy}(${payment}) monthly on ${on} ${direction} ${holding}${purpose}\n${rising}  from ${date(fields.from)}\n`;
}

export function growthSource(before, row, yearly, committed = before) {
  if (!/^-?\d+(?:\.\d+)?$/.test(yearly)) throw new Error('Enter an annual percentage.');
  const bytes = new TextEncoder().encode(before);
  const decode = (bytes) => new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  let { start, end } = row.location.span;
  const original = new TextEncoder().encode(committed);
  if (before !== committed) {
    let prefix = 0,
      suffix = 0;
    while (prefix < original.length && prefix < bytes.length && original[prefix] === bytes[prefix])
      prefix++;
    while (
      suffix < original.length - prefix &&
      suffix < bytes.length - prefix &&
      original[original.length - 1 - suffix] === bytes[bytes.length - 1 - suffix]
    )
      suffix++;
    if (start >= original.length - suffix) {
      start += bytes.length - original.length;
      end += bytes.length - original.length;
    } else if (end > prefix)
      throw new Error(
        'This growth declaration has draft edits. Review it in source before changing the rate.',
      );
  }
  if (end > bytes.length) throw new Error('The growth source changed. Refresh the view.');
  const current = decode(bytes.subarray(start, end));
  if (current !== decode(original.subarray(row.location.span.start, row.location.span.end)))
    throw new Error('The growth declaration changed. Review its source.');
  let replacement;
  if (row.cells[8].value === 'growth-present') {
    if (!/^\s*grows\b/.test(current))
      throw new Error('The growth source changed. Refresh the view.');
    replacement = `${current.match(/^\s*/)[0]}grows ${yearly}% yearly${current.match(/\s*$/)[0]}`;
  } else {
    const newline = before.includes('\r\n') ? '\r\n' : '\n';
    replacement = `${current}${current.endsWith('\n') ? '' : newline}  grows ${yearly}% yearly${newline}`;
  }
  return decode(bytes.subarray(0, start)) + replacement + decode(bytes.subarray(end));
}

export function planAmendment(row, fields, day) {
  const policy = row.cells[8]?.value || 'fixed';
  const keys =
    policy === 'residual'
      ? ['floor']
      : policy === 'emergency'
        ? ['monthly', 'threshold', 'floor']
        : ['monthly'];
  return keys
    .map(
      (key) =>
        `${date(day)} ${name(row.cells[0].value)} now ${key} ${amount(fields[key])} ${name(row.cells[3].value.unit)}\n`,
    )
    .join('');
}

export function fiSource({ caption, withdrawal, due, account }, id) {
  if (!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id))
    throw new Error('An FI target needs a qualified machine name.');
  const selected = account ? `  account ${name(account)}\n` : '';
  return `use planning\nentity goals/fi-${id} : forecast-fi-goal\n  name ${JSON.stringify(caption)}\n  withdrawal ${amount(withdrawal)}%\n  due ${date(due)}\n${selected}`;
}

export function appendPlan(before, fields, id) {
  return appendSource(before, planSource(fields, id));
}

export function planningMarkup(table) {
  const rows = tableRows(table);
  const summaries = rows.filter((row) => row.cells[2].value === 'summary');
  const growth = rows
    .map((row, index) =>
      row.cells[2].value !== 'growth' || row.cells[3].type !== 'amount'
        ? ''
        : `<form data-growth-edit="${index}" class="plan-line"><label>${esc(row.cells[1].value)} expected yearly growth<input name="yearly" inputmode="decimal" value="${esc(row.cells[3].value.value)}" aria-label="${esc(row.cells[1].value)} expected yearly growth" /></label><span>% · nominal annual rate, compounded monthly · scenario assumption</span><button type="submit">Review growth</button></form>`,
    )
    .join('');
  return `<p>Plan monthly income, spending, savings and match contributions. These payments affect your forecast; budget allowances remain separate limits.</p><button id="plan-open">Add monthly plan</button><button id="fi-open">Add FI target</button><button id="plan-project">Project this plan</button><div class="plan-totals">${summaries.map((row) => `<p>${esc(row.cells[1].value)}<strong>${esc(cellText(row.cells[3]))}</strong></p>`).join('')}</div>${lanes
    .map(
      (lane) =>
        `<section class="plan-lane"><h3>${{ income: 'Income', spend: 'Spend', keep: 'Keep', match: 'Match contributions' }[lane]}</h3>${
          rows
            .map((row, index) => {
              if (row.cells[2].value !== lane) return '';
              const policy = row.cells[8]?.value || 'fixed';
              const input = (key, label, cell) =>
                `<label>${label}<input name="${key}" inputmode="decimal" value="${esc(cell.value.value)}" required aria-label="${esc(row.cells[1].value)} ${label}" /></label>`;
              const controls =
                (policy !== 'residual'
                  ? input(
                      'monthly',
                      policy === 'emergency' ? 'Monthly cap' : 'Monthly amount',
                      row.cells[3],
                    )
                  : '') +
                (policy === 'emergency' ? input('threshold', 'Savings target', row.cells[9]) : '') +
                (policy !== 'fixed' ? input('floor', 'Cash to retain', row.cells[10]) : '');
              const arrow = lane === 'income' || lane === 'match' ? '←' : '→';
              return `<form data-plan-edit="${index}" class="plan-line"><h4>${esc(row.cells[1].value)}</h4>${controls}<span>${esc(row.cells[3].value.unit)} · ${esc(policy)} · ${esc(cellText(row.cells[4]))} ${arrow} ${esc(cellText(row.cells[5]))} · from ${esc(cellText(row.cells[6]))}</span><button type="submit">Review amount</button><button type="button" data-file="${row.location.file}" data-start="${row.location.span.start}">Inspect source</button></form>`;
            })
            .join('') || '<p>No configured lines.</p>'
        }</section>`,
    )
    .join(
      '',
    )}${growth ? `<section class="plan-lane"><h3>Growth assumptions</h3>${growth}</section>` : ''}<p>Fixed payments run on days 1–26. Emergency saving on day 27 stops exactly at its cash target. Remaining cash above its floor routes on day 28. Keep totals show configured fixed amounts and emergency caps; actual movements follow the source and available cash. A security purchase moves acquired units into the saving destination. Internal saving transfers preserve owned worth.</p>`;
}

export function forecastComparison(before, draft) {
  const original = new Map(before.bands.map((band) => [band.day, band]));
  const diagnostics = [
    ...before.diagnostics,
    ...draft.diagnostics,
    ...(draft.goals?.diagnostics || []),
  ];
  return `<h4>Current source and captured drafts</h4><p>Liquid and Worth come from the same financial model. Projection assumptions and source diagnostics still apply.</p>${diagnostics.map((diagnostic) => `<p class="error">${esc(diagnostic.code)}: ${esc(diagnostic.message)}</p>`).join('')}<table><thead><tr><th>Through</th><th>Current Liquid</th><th>Draft Liquid</th><th>Current Worth</th><th>Draft Worth</th></tr></thead><tbody>${draft.bands
    .map((band) => {
      const previous = original.get(band.day);
      return `<tr><td>${dateText(band.day)}</td><td>${esc(previous?.committed ?? 'unavailable')} ${esc(before.unit)}</td><td>${esc(band.committed)} ${esc(draft.unit)}</td><td>${esc(previous?.worth ?? 'unavailable')} ${esc(before.unit)}</td><td>${esc(band.worth)} ${esc(draft.unit)}</td></tr>`;
    })
    .join('')}</tbody></table>${(draft.goals?.rows || [])
    .map(
      (goal) =>
        `<p><strong>${esc(goal.caption || goal.name)}</strong> · ${esc(goal.target)} ${esc(draft.unit)}</p>${goalSummary(
          goal,
          draft.unit,
        )
          .map((line) => `<p>${esc(line)}</p>`)
          .join('')}`,
    )
    .join('')}`;
}
