import { appendSource, dateText, dayNumber, timePosition, escapeHtml as esc } from './model.js';

// Source is the record. Captions never become financially meaningful suffixes.
export function goalSource({ caption, target, due, metric, unit, account }, id) {
  if (!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id))
    throw new Error('A goal needs a qualified machine name.');
  if (!/^-?\d+(?:\.\d+)?$/.test(target)) throw new Error('Enter a decimal target amount.');
  if (!['liquid', 'worth', 'account', 'invested'].includes(metric))
    throw new Error('Choose a forecast stock metric.');
  if (
    (account && !/^[\p{L}_][\p{L}\p{N}_/-]*$/u.test(account)) ||
    (metric === 'account' && !account)
  )
    throw new Error('Choose a declared asset account.');
  if (!/^\d{4}-\d{2}-\d{2}$/.test(due) || dateText(dayNumber(due)) !== due)
    throw new Error('Choose a valid deadline.');
  return `use planning\nentity goals/g-${id} : forecast-goal\n  name ${JSON.stringify(caption)}\n  target ${target} ${unit}\n  due ${due}\n  metric ${metric}\n${account ? `  account ${account}\n` : ''}`;
}

export function archiveSource(row, day) {
  return `${day} ${row.name} now active false\n`;
}

export function goalSummary(row, unit) {
  const observed = row.observed;
  const at = observed ? dateText(observed.day) : 'no covered checkpoint';
  const value = observed?.value == null ? 'unavailable' : `${observed.value} ${unit}`;
  let status;
  if (row.coverage === 'deadline')
    status = row.attained ? 'Threshold met at deadline' : 'Below threshold at deadline';
  else if (row.coverage === 'off_grid')
    status = 'Deadline between checkpoints · no exact deadline result';
  else if (row.coverage === 'horizon') status = 'Deadline not yet covered';
  else if (row.coverage === 'cancelled') status = 'Projection cancelled';
  else status = `Valuation unavailable (${row.coverage.unavailable})`;
  const lines = [`${status}. Committed ${value} · ${at}.`];
  if (row.samples) {
    const sample = row.samples;
    lines.push(
      `${sample.attained}/${sample.evaluated} sampled paths meet the threshold on ${at}; ${sample.ever_observed}/${sample.evaluated} crossed at an observed checkpoint by then.`,
    );
  } else if (row.metric === 'worth')
    lines.push('Worth follows the committed forecast; no sampled Worth probability.');
  else lines.push('No sampled paths.');
  if (['account', 'invested'].includes(row.metric))
    lines.push(
      'Selected stock follows the committed source forecast; no sampled investment or account probability.',
    );
  if (row.withdrawal != null)
    lines.push(
      `FI scenario: configured monthly Spend ${row.planned_monthly} ${unit}, annualized at 12 months, divided by authored withdrawal fraction ${row.withdrawal}. This is an assumption, not a safe-withdrawal result.`,
    );
  if (row.first_observed != null)
    lines.push(
      `Committed stock first met the threshold at an observed checkpoint on ${dateText(row.first_observed)}; it may later fall.`,
    );
  return lines;
}

export function goalMarkup(result, { from, until }) {
  const rows = result.goals?.rows || [];
  return rows
    .map((row, index) => {
      const label = row.caption || 'Financial target';
      const metric = {
        liquid: 'Liquid · cash available after obligations',
        worth: 'Worth · net worth',
        account: `Account · ${row.account}`,
        invested: `Securities · ${row.account || 'owned financial scope'}`,
      }[row.metric];
      const body = `<h3>${esc(label)}</h3><p>${metric} ≥ ${esc(row.target)} ${esc(result.unit)} · due ${dateText(row.due)}</p>${goalSummary(
        row,
        result.unit,
      )
        .map((line) => `<p>${esc(line)}</p>`)
        .join(
          '',
        )}<small>${esc(row.path)}</small><div><button data-goal-inspect="${index}">Inspect source</button><button data-goal-archive="${index}">Archive at origin</button></div>`;
      return row.due < from || row.due > until
        ? `<details class="goal"><summary>${esc(label)} · due ${dateText(row.due)} · outside selected span</summary>${body}</details>`
        : `<article class="goal">${body}</article>`;
    })
    .join('');
}

export function goalMarkers(result, { from, until }) {
  return (result.goals?.rows || [])
    .map((row, index) => {
      if (row.due < from || row.due > until) return '';
      const position = timePosition(row.due, { from, until }) * 100;
      return `<button class="goal-marker" style="left:${position}%" data-goal-inspect="${index}" title="${esc(row.caption || 'Financial target')} · ${dateText(row.due)}" aria-label="Inspect ${esc(row.caption || 'Financial target')} deadline ${dateText(row.due)}">◆</button>`;
    })
    .join('');
}

export function appendGoal(before, fields, id) {
  return appendSource(before, goalSource(fields, id));
}
