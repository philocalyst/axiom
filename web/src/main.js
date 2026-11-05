import './style.css';
import { zipSync, strToU8 } from 'fflate';
import {
  views,
  zoomDays,
  dateText,
  dayNumber,
  timePosition,
  cellText,
  tableRows,
  sourcePath,
  appendSource,
  escapeHtml as esc,
} from './model.js';
import * as repository from './git.js';
import { createEditor } from './editor.js';
import { appendGoal, archiveSource, goalMarkup, goalMarkers } from './goals.js';
import { appendPlan, planAmendment, planningMarkup, fiSource, growthSource } from './planning.js';
const $ = (selector) => document.querySelector(selector);
let worker,
  sequence = 0,
  pending = new Map(),
  sources = [],
  directory = null,
  gitMode = false,
  view = 'available',
  forecastReturnView = 'available',
  center,
  revision = '',
  editTimer,
  bank = null,
  horizon = null,
  planTable = null,
  planContext = null,
  refreshGeneration = 0,
  lensGeneration = 0;
const today = new Date().toLocaleDateString('en-CA');
$('#today').value = today;
center = dayNumber(today);
function startWorker() {
  worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
  worker.onmessage = ({ data }) => {
    const request = pending.get(data.id);
    if (!request) return;
    pending.delete(data.id);
    data.error ? request.reject(new Error(data.error)) : request.resolve(data.value);
  };
  worker.onerror = (error) => {
    for (const request of pending.values()) request.reject(error);
    pending.clear();
    notice('The ledger worker could not start. Build the WASM package first.', true);
  };
}
function call(method, ...args) {
  return send({ method, args });
}
function callAnalysis(capture, method, ...args) {
  return send({ capture, method, args });
}
function send(request) {
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    pending.set(id, { resolve, reject });
    worker.postMessage({ id, ...request });
  });
}
function notice(text, error = false) {
  $('#notice').textContent = text;
  $('#notice').classList.toggle('error', error);
}
const editor = createEditor({
  call,
  analyzeCall: callAnalysis,
  revision: () => revision,
  date: () => $('#today').value,
  changed: async (message) => {
    revision = await call('revision');
    sources = JSON.parse(await call('sources'));
    await refresh();
    if (message) notice(message);
  },
  tableMarkup,
});
async function load(next, preserveDrafts = false) {
  $('#git-sync').hidden = !gitMode;
  horizon = null;
  planContext = null;
  $('#plan-dialog').close();
  $('#fi-dialog').close();
  if (preserveDrafts) editor.invalidate();
  else editor.reset();
  sources = next;
  revision = await call('initialize', $('#today').value, sources);
  $('#identity').textContent =
    `${gitMode ? 'Git repository' : directory ? 'Local folder' : 'Local files'} · ${sources.length} files`;
  await refresh();
}
function range() {
  const days = zoomDays($('#zoom').value);
  return { from: center - Math.floor(days / 2), until: center + Math.ceil(days / 2) };
}
function updateNavigation() {
  $('#views')
    .querySelectorAll('button')
    .forEach((button) => button.classList.toggle('active', button.dataset.view === view));
}
async function refresh() {
  await editor.refresh();
  lensGeneration++;
  $('#lens').close();
  const generation = ++refreshGeneration;
  if (horizon && (horizon.result.revision !== revision || horizon.at !== $('#today').value))
    horizon = null;
  $('#revision').textContent = `Revision ${revision.slice(0, 12)}`;
  const { from, until } = range();
  $('#range-label').textContent = `${dateText(from)} — ${dateText(until)}`;
  updateNavigation();
  $('#recognition-control').hidden = view !== 'flow';
  const query = {
    view: view === 'forecast' ? 'available' : view,
    target: $('#filter').value || null,
    recognition: $('#recognition').value,
  };
  if (['register', 'flow', 'gains'].includes(view)) {
    query.from = from;
    query.until = until;
  }
  const [tableText, diagnosticText, timelineText] = await Promise.all([
    call('query', JSON.stringify(query)),
    call('diagnostics'),
    call(
      'query',
      JSON.stringify({
        view: 'timeline',
        from,
        until: Math.min(until, dayNumber($('#today').value)),
        pixels: $('#chart').clientWidth || 1000,
      }),
    ),
  ]);
  if (generation !== refreshGeneration) return;
  const table = JSON.parse(tableText);
  const timeline = JSON.parse(timelineText);
  $('#view-title').textContent = table.title;
  renderTable(table);
  const diagnostics = [
    ...JSON.parse(diagnosticText),
    ...table.diagnostics,
    ...timeline.diagnostics,
  ].filter(
    (diagnostic, index, all) =>
      all.findIndex(
        (other) =>
          other.code === diagnostic.code &&
          other.message === diagnostic.message &&
          other.location.file === diagnostic.location.file &&
          other.location.span.start === diagnostic.location.span.start,
      ) === index,
  );
  $('#attention').innerHTML = diagnostics
    .slice(0, 12)
    .map(
      (d) =>
        `<button class="diagnostic ${esc(d.severity)}" data-file="${d.location.file}" data-start="${d.location.span.start}"><strong>${esc(d.code)}</strong><span>${esc(d.message)}</span></button>`,
    )
    .join('');
  draw(timeline);
  $('#goal-markers').innerHTML = '';
  if (view === 'forecast') {
    if (horizon) renderForecast(horizon.result);
    else {
      $('#view-title').textContent = 'Horizon';
      $('#results').innerHTML =
        '<p>Sources or date changed. Project again.</p><button id="forecast-reopen">Project again</button>';
    }
  }
}
function openForecast() {
  if (!$('#forecast-until').value)
    $('#forecast-until').value = dateText(dayNumber($('#today').value) + 365);
  $('#forecast-dialog').showModal();
}
function renderForecast(result) {
  const span = range();
  $('#view-title').textContent = 'Horizon';
  $('#results').innerHTML =
    `<button id="goal-open">Add goal</button><h3>Financial targets (${result.goals?.rows.length || 0})</h3>${goalMarkup(result, span) || '<p>No active financial targets.</p>'}${[...result.diagnostics, ...(result.goals?.diagnostics || [])].map((item) => `<button class="diagnostic ${esc(item.severity)}" ${item.path ? `data-source-path="${esc(item.path)}"` : `data-file="${item.location.file}"`} data-start="${item.location.span.start}"><strong>${esc(item.code)}</strong><span>${esc(item.message)}</span></button>`).join('')}<table><thead><tr><th>Through</th><th>Committed Liquid</th><th>Committed Worth</th><th>Liquid 10th percentile</th><th>Liquid median</th><th>Liquid 90th percentile</th></tr></thead><tbody>${result.bands
      .filter((band) => band.day >= span.from && band.day <= span.until)
      .map(
        (b) =>
          `<tr><td>${dateText(b.day)}</td><td>${esc(b.committed)} ${esc(result.unit)}</td><td>${esc(b.worth)} ${esc(result.unit)}</td><td>${esc(b.low)} ${esc(result.unit)}</td><td>${esc(b.median)} ${esc(result.unit)}</td><td>${esc(b.high)} ${esc(result.unit)}</td></tr>`,
      )
      .join('')}</tbody></table>`;
  $('#goal-markers').innerHTML = goalMarkers(result, span);
}
function renderTable(table) {
  planTable = view === 'planning' ? table : null;
  if (planTable) {
    $('#results').innerHTML = planningMarkup(table);
    return;
  }
  $('#results').innerHTML = tableMarkup(table);
}
function tableMarkup(table, linked = true) {
  return `<table><thead><tr>${table.columns.map((c) => `<th>${esc(c)}</th>`).join('')}</tr></thead><tbody>${tableRows(
    table,
  )
    .map(
      (row) =>
        `<tr ${row.location ? `data-file="${row.location.file}" data-start="${row.location.span.start}"` : ''}>${row.cells.map((c) => `<td class="${c.type === 'amount' ? 'numeric' : ''}">${cellMarkup(c, linked)}</td>`).join('')}</tr>`,
    )
    .join(
      '',
    )}</tbody></table>${table.rows.length ? '' : '<p class="empty">Nothing here yet. Your files tell the story.</p>'}`;
}
function cellMarkup(cell, linked) {
  const value = esc(cellText(cell));
  return linked && cell.link
    ? `<button type="button" class="noun" data-noun="${esc(cell.value)}" data-namespace="${esc(cell.link)}" title="${esc(cell.link)} ${esc(cell.value)}">${value}</button>`
    : value;
}
async function openLens(namespace, name) {
  const generation = ++lensGeneration;
  const expected = revision;
  const requestedDate = $('#today').value;
  if (!requestedDate) throw new Error('Choose a financial date first.');
  const table = JSON.parse(
    await call(
      'query',
      JSON.stringify({
        view: 'why',
        at: dayNumber(requestedDate),
        target: name,
        target_namespace: namespace,
      }),
    ),
  );
  if (
    generation !== lensGeneration ||
    revision !== expected ||
    table.revision !== expected ||
    $('#today').value !== requestedDate
  )
    return;
  $('#lens-title').textContent = `${namespace} · ${name}`;
  $('#lens-results').innerHTML = tableMarkup(table);
  if (!$('#lens').open) $('#lens').showModal();
}
$('#lens').addEventListener('close', () => lensGeneration++);
function draw(table) {
  if (table.diagnostics.length) {
    $('#chart').textContent =
      'Valuation unavailable for part of this span. See Attention for details.';
    return;
  }
  const rows = tableRows(table).filter((row) =>
    Number.isFinite(Number(row.cells[2]?.value?.value)),
  );
  const values = rows.map((row) => Number(row.cells[2].value.value));
  if (!values.length) {
    $('#chart').innerHTML = '';
    return;
  }
  const low = Math.min(...values),
    high = Math.max(...values),
    span = high - low || 1;
  const selected = range();
  const points = rows
    .map(
      (row, i) =>
        `${timePosition(dayNumber(row.cells[1].value), selected) * 1000},${140 - ((values[i] - low) / span) * 110}`,
    )
    .join(' ');
  $('#chart').innerHTML =
    `<svg viewBox="0 0 1000 160" preserveAspectRatio="none" role="img" aria-label="Net worth over the selected span"><line x1="0" y1="150" x2="1000" y2="150"/><polyline points="${points}"/></svg><div class="chart-label"><span>NET WORTH</span><strong>${esc(values.at(-1).toLocaleString(undefined, { maximumFractionDigits: 2 }))}</strong><span>${esc(rows.at(-1).cells[2].value.unit)}</span></div>`;
}
async function save() {
  sources = JSON.parse(await call('sources'));
  if (gitMode) {
    await repository.writeSources(sources);
    notice('Saved to the browser repository. Commit and push from Git repository.');
    return;
  }
  if (directory) {
    for (const source of sources) {
      const parts = source.path.split('/');
      let parent = directory;
      for (const part of parts.slice(0, -1))
        parent = await parent.getDirectoryHandle(part, { create: true });
      const handle = await parent.getFileHandle(parts.at(-1), { create: true });
      const stream = await handle.createWritable();
      await stream.write(source.text);
      await stream.close();
    }
    notice('Saved to your folder.');
  } else {
    const bytes = zipSync(Object.fromEntries(sources.map((s) => [s.path, strToU8(s.text)])));
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([bytes], { type: 'application/zip' }));
    link.download = 'axiom-book.zip';
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
    notice('Exported your source files.');
  }
}
async function readDirectory(handle, prefix = '') {
  const out = [];
  for await (const [name, entry] of handle.entries()) {
    if (['.git', 'target', 'node_modules'].includes(name)) continue;
    if (entry.kind === 'directory') out.push(...(await readDirectory(entry, `${prefix}${name}/`)));
    else if (name.endsWith('.ax'))
      out.push({ path: `${prefix}${name}`, text: await (await entry.getFile()).text() });
  }
  return out;
}
function action(fn) {
  return async (event) => {
    try {
      await fn(event);
    } catch (error) {
      notice(error.message || String(error), true);
    }
  };
}
$('#views').innerHTML = views
  .map(([id, label]) => `<button data-view="${id}">${esc(label)}</button>`)
  .join('');
$('#views').onclick = action(async (event) => {
  const next = event.target.dataset.view;
  if (!next) return;
  forecastReturnView = view;
  view = next;
  updateNavigation();
  if (view === 'forecast') {
    openForecast();
  } else await refresh();
});
$('#zoom').oninput = action(refresh);
$('#recognition').onchange = action(refresh);
$('#earlier').onclick = action(async () => {
  center -= Math.round(zoomDays($('#zoom').value) / 3);
  await refresh();
});
$('#later').onclick = action(async () => {
  center += Math.round(zoomDays($('#zoom').value) / 3);
  await refresh();
});
$('#today').onchange = action(async () => {
  await call('set_date', $('#today').value);
  await refresh();
});
$('#filter').oninput = () => {
  clearTimeout(editTimer);
  editTimer = setTimeout(action(refresh), 150);
};
$('#open').onclick = () => $('#files').click();
$('#files').onchange = action(async (event) => {
  gitMode = false;
  localStorage.removeItem('axiomLastProject');
  directory = null;
  await load(
    await Promise.all(
      [...event.target.files].map(async (f) => ({
        path: f.webkitRelativePath || f.name,
        text: await f.text(),
      })),
    ),
  );
  notice('Opened your files. Changes stay in this browser until you save or export.');
});
$('#directory').hidden = !window.showDirectoryPicker;
$('#directory').onclick = action(async () => {
  directory = await showDirectoryPicker({ mode: 'readwrite' });
  gitMode = false;
  localStorage.removeItem('axiomLastProject');
  await load(await readDirectory(directory));
});
$('#bank-open').onclick = () => $('#bank-file').click();
$('#bank-file').onchange = action(async (event) => {
  const file = event.target.files[0];
  if (!file) return;
  const [text, optionsText] = await Promise.all([file.text(), call('import_options')]);
  const options = JSON.parse(optionsText);
  bank = { text, generation: 0, draft: null };
  $('#bank-name').textContent = file.name;
  $('#bank-format').innerHTML = options.formats
    .map((format) => `<option value="${esc(format)}">${esc(format)}</option>`)
    .join('');
  const extension = file.name.split('.').at(-1).toLowerCase();
  $('#bank-format').value = ['ofx', 'qfx'].includes(extension)
    ? 'ofx'
    : extension === 'xml'
      ? 'camt053'
      : 'csv';
  $('#bank-account').innerHTML =
    '<option value="">Use the file’s account column</option>' +
    options.accounts
      .map((account) => `<option value="${esc(account)}">${esc(account)}</option>`)
      .join('');
  if (options.accounts.length === 1) $('#bank-account').value = options.accounts[0];
  $('#bank-destination').value =
    `imports/${file.name.replace(/\.[^.]*$/, '').replace(/[\\/]/g, '-')}.ax`;
  $('#bank-dialog').showModal();
  event.target.value = '';
  await previewStatement();
});
async function previewStatement() {
  const state = bank;
  if (!state) return;
  const generation = ++state.generation;
  state.draft = null;
  $('#bank-apply').disabled = true;
  $('#bank-source').value = '';
  $('#bank-records').innerHTML = '';
  $('#bank-summary').textContent = 'Reading the statement…';
  $('#bank-summary').classList.remove('error');
  try {
    const before = await call('revision');
    const [resultText, sourceText] = await Promise.all([
      call(
        'import_preview',
        state.text,
        $('#bank-format').value,
        $('#bank-account').value || undefined,
      ),
      call('sources'),
    ]);
    const after = await call('revision');
    if (state !== bank || generation !== state.generation) return;
    if (before !== after)
      throw new Error('The book changed. Refresh the preview before adding entries.');
    const result = JSON.parse(resultText);
    const files = JSON.parse(sourceText);
    state.draft = { result, files, revision: before };
    $('#bank-summary').textContent =
      `${result.added} new ${result.added === 1 ? 'entry' : 'entries'} · ${result.duplicates} already recorded`;
    $('#bank-source').value = result.text;
    $('#bank-destinations').innerHTML = files
      .map((file) => `<option value="${esc(file.path)}"></option>`)
      .join('');
    $('#bank-records').innerHTML =
      `<table><thead><tr><th>Date</th><th>Amount supplied</th><th>Counterparty</th><th>Memo</th></tr></thead><tbody>${result.records
        .slice(0, 100)
        .map(
          (record) =>
            `<tr><td>${dateText(record.date)}</td><td class="numeric">${esc(record.amount)} ${esc(record.unit || '')}</td><td>${esc(record.party || 'Unknown')}</td><td>${esc(record.memo)}</td></tr>`,
        )
        .join(
          '',
        )}</tbody></table>${result.records.length > 100 ? '<p>Showing the first 100 observations. All source entries appear below.</p>' : ''}`;
    $('#bank-apply').disabled = result.added === 0;
  } catch (error) {
    if (state !== bank || generation !== state.generation) return;
    $('#bank-summary').textContent = error.message || String(error);
    $('#bank-summary').classList.add('error');
  }
}
$('#bank-format').onchange =
  $('#bank-account').onchange =
  $('#bank-refresh').onclick =
    previewStatement;
$('#bank-dialog').onclose = () => {
  bank = null;
};
$('#bank-dialog').oncancel = (event) => {
  if (bank?.applying) event.preventDefault();
};
$('#bank-apply').onclick = action(async () => {
  const state = bank;
  const draft = state?.draft;
  if (!draft?.result.added || state.applying) return;
  state.applying = true;
  const controls = $('#bank-dialog').querySelectorAll('button, input, select');
  for (const control of controls) control.disabled = true;
  try {
    const path = sourcePath($('#bank-destination').value);
    const previous = draft.files.find((file) => file.path === path)?.text || '';
    const change = JSON.parse(
      await call(
        'replace_checked',
        draft.revision,
        path,
        appendSource(previous, draft.result.text),
      ),
    );
    revision = change.after;
    sources = JSON.parse(await call('sources'));
    view = 'register';
    $('#filter').value = '';
    const last = draft.result.records.at(-1);
    if (last) center = last.date;
    $('#bank-dialog').close();
    await refresh();
    notice(
      `${draft.result.added} ${draft.result.added === 1 ? 'entry' : 'entries'} added. Save or export to persist.`,
    );
  } catch (error) {
    const current = await call('revision').catch(() => '');
    if (state !== bank) throw error;
    if (current !== draft.revision) state.draft = null;
    $('#bank-summary').textContent =
      current && current !== draft.revision
        ? 'The book changed. Refresh the preview before adding entries.'
        : error.message || String(error);
    $('#bank-summary').classList.add('error');
  } finally {
    state.applying = false;
    for (const control of controls) control.disabled = false;
    $('#bank-apply').disabled = !bank?.draft?.result.added;
  }
});
$('#save').onclick = action(save);
$('#theme').onclick = () => document.documentElement.classList.toggle('dark');
$('#edit-open').onclick = action(() => editor.open());
$('#results').onclick =
  $('#goal-markers').onclick =
  $('#attention').onclick =
  $('#lens-results').onclick =
    action(async (event) => {
      if (event.target.closest('#forecast-reopen')) {
        openForecast();
        return;
      }
      if (event.target.closest('#goal-open')) {
        const options = JSON.parse(await call('import_options'));
        $('#goal-account').innerHTML =
          '<option value="">All owned stock</option>' +
          options.accounts.map((account) => `<option>${esc(account)}</option>`).join('');
        $('#goal-path').innerHTML = sources
          .map((source) => `<option>${esc(source.path)}</option>`)
          .join('');
        $('#goal-unit').textContent = horizon.result.unit;
        $('#goal-due').value = dateText(
          horizon.result.bands.at(-1)?.day || dayNumber($('#today').value),
        );
        $('#goal-dialog').showModal();
        return;
      }
      if (event.target.closest('#plan-open')) {
        const expected = revision,
          at = $('#today').value;
        const options = JSON.parse(await call('import_options'));
        if (revision !== expected || $('#today').value !== at || !planTable) return;
        $('#plan-holding').innerHTML = options.accounts
          .map((account) => `<option>${esc(account)}</option>`)
          .join('');
        $('#plan-path').innerHTML = sources
          .map((source) => `<option>${esc(source.path)}</option>`)
          .join('');
        $('#plan-from').value = dateText(dayNumber($('#today').value) + 1);
        $('#plan-unit').textContent =
          tableRows(planTable).find((row) => row.cells[3].type === 'amount')?.cells[3].value.unit ||
          '';
        $('#plan-dialog').showModal();
        planContext = { revision: expected, at };
        return;
      }
      if (event.target.closest('#fi-open')) {
        const expected = revision,
          at = $('#today').value;
        const options = JSON.parse(await call('import_options'));
        if (revision !== expected || $('#today').value !== at || !planTable) return;
        $('#fi-account').innerHTML =
          '<option value="">All owned securities</option>' +
          options.accounts.map((account) => `<option>${esc(account)}</option>`).join('');
        $('#fi-path').innerHTML = sources
          .map((source) => `<option>${esc(source.path)}</option>`)
          .join('');
        $('#fi-due').value = dateText(dayNumber(at) + 365 * 30);
        planContext = { revision: expected, at };
        $('#fi-dialog').showModal();
        return;
      }
      if (event.target.closest('#plan-project')) {
        forecastReturnView = view;
        view = 'forecast';
        updateNavigation();
        $('#forecast-infer').value = 'explicit';
        openForecast();
        return;
      }
      const goal = event.target.closest('[data-goal-inspect], [data-goal-archive]');
      if (goal) {
        const index = goal.dataset.goalInspect ?? goal.dataset.goalArchive;
        const row = horizon.result.goals.rows[Number(index)];
        if (goal.dataset.goalArchive !== undefined)
          await editor.propose(row.path, (before) =>
            appendSource(before, archiveSource(row, $('#today').value)),
          );
        else await editor.open(row.path, row.location.span.start);
        return;
      }
      const noun = event.target.closest('[data-noun]');
      if (noun) {
        await openLens(noun.dataset.namespace, noun.dataset.noun);
        return;
      }
      const row = event.target.closest('[data-file]');
      if (row) await editor.open(Number(row.dataset.file), Number(row.dataset.start));
      const source = event.target.closest('[data-source-path]');
      if (source) await editor.open(source.dataset.sourcePath, Number(source.dataset.start));
    });
$('#results').onsubmit = action(async (event) => {
  const form = event.target.closest('[data-plan-edit], [data-growth-edit]');
  if (!form || !planTable) return;
  event.preventDefault();
  const row = tableRows(planTable)[Number(form.dataset.planEdit ?? form.dataset.growthEdit)];
  const path = sources[row.location.file]?.path;
  if (!path) throw new Error('The plan source has changed. Refresh the view.');
  if (planTable.revision !== revision)
    throw new Error('The plan source changed. Refresh the view.');
  if (form.dataset.growthEdit !== undefined) {
    const yearly = new FormData(form).get('yearly');
    const committed = sources[row.location.file].text;
    await editor.propose(path, (before) => growthSource(before, row, yearly, committed));
    return;
  }
  const addition = planAmendment(row, Object.fromEntries(new FormData(form)), $('#today').value);
  await editor.propose(path, (before) => appendSource(before, addition));
});
$('#plan-form').onsubmit = action(async (event) => {
  event.preventDefault();
  if (!planContext || planContext.revision !== revision || planContext.at !== $('#today').value)
    throw new Error('The book or financial date changed. Open the plan form again.');
  const fields = Object.fromEntries(new FormData(event.target));
  fields.unit = $('#plan-unit').textContent;
  const path = $('#plan-path').value;
  const id = crypto.randomUUID();
  // Validate before closing the form; source admission then uses all drafts.
  const addition = appendPlan('', fields, id);
  $('#plan-dialog').close();
  await editor.propose(path, (before) => appendSource(before, addition));
});
$('#fi-form').onsubmit = action(async (event) => {
  event.preventDefault();
  if (!planContext || planContext.revision !== revision || planContext.at !== $('#today').value)
    throw new Error('The book or financial date changed. Open the FI form again.');
  const addition = fiSource(Object.fromEntries(new FormData(event.target)), crypto.randomUUID());
  const path = $('#fi-path').value;
  $('#fi-dialog').close();
  await editor.propose(path, (before) => appendSource(before, addition));
});
$('#git-open').onclick = () => $('#git-dialog').showModal();
$('#git-close').onclick = () => $('#git-dialog').close();
$('#git-reopen').onclick = action(async () => {
  const next = await repository.readSources();
  gitMode = true;
  localStorage.setItem('axiomLastProject', 'git');
  directory = null;
  await load(next);
  notice('Opened the repository saved in this browser.');
});
$('#git-form').onsubmit = action(async (event) => {
  event.preventDefault();
  notice('Cloning repository…');
  const fields = Object.fromEntries(new FormData(event.target));
  const next = await repository.clone(fields);
  event.target.elements.token.value = '';
  gitMode = true;
  localStorage.setItem('axiomLastProject', 'git');
  directory = null;
  await load(next);
  $('#git-state').textContent = 'Cloned into browser storage.';
  notice('Repository opened.');
});
$('#commit').onclick = action(async () => {
  requireRepository();
  const oid = await repository.commit(JSON.parse(await call('sources')), {
    name: $('#author').value,
    email: $('#email').value,
  });
  $('#git-state').textContent = `Committed ${oid.slice(0, 12)}`;
});
$('#pull').onclick = action(async () => {
  configureRepository();
  await repository.writeSources(JSON.parse(await call('sources')));
  await load(await repository.pull());
  $('#git-state').textContent = 'Fetched and fast-forwarded.';
});
$('#push').onclick = action(async () => {
  configureRepository();
  await repository.push();
  $('#git-state').textContent = 'Pushed commits.';
});
function requireRepository() {
  if (!gitMode) throw new Error('Open the browser repository before synchronizing.');
}
function configureRepository() {
  requireRepository();
  const form = $('#git-form');
  repository.configure(Object.fromEntries(new FormData(form)));
  form.elements.token.value = '';
}
$('#goal-form').onsubmit = action(async (event) => {
  event.preventDefault();
  const fields = {
    caption: $('#goal-caption').value,
    target: $('#goal-target').value,
    due: $('#goal-due').value,
    metric: $('#goal-metric').value,
    account: $('#goal-account').value,
    unit: horizon.result.unit,
  };
  const path = $('#goal-path').value;
  $('#goal-dialog').close();
  await editor.propose(path, (before) => appendGoal(before, fields, crypto.randomUUID()));
});
$('#forecast-form').onsubmit = action(async (event) => {
  event.preventDefault();
  notice('Projecting independent paths…');
  const submit = event.submitter;
  const at = $('#today').value;
  const expected = revision;
  submit.disabled = true;
  try {
    const result = JSON.parse(
      await call(
        'forecast',
        JSON.stringify({
          until: dayNumber($('#forecast-until').value),
          paths: Number($('#paths').value),
          seed: 0,
          infer: $('#forecast-infer').value === 'history',
          scenarios: [],
        }),
      ),
    );
    if (revision !== expected || $('#today').value !== at)
      throw new Error('The book or financial date changed. Project again.');
    horizon = { result, at };
    renderForecast(result);
    $('#forecast-dialog').close();
    const errors = [...result.diagnostics, ...(result.goals?.diagnostics || [])].filter(
      (d) => d.severity === 'error',
    );
    notice(
      errors.length
        ? errors.map((d) => d.message).join(' · ')
        : `Forecast path count: ${result.paths} · bootstrap ranges describe this model, not a guarantee.`,
      errors.length > 0,
    );
  } finally {
    submit.disabled = false;
  }
});
async function cancelProjection(returnView) {
  $('#forecast-dialog').close();
  if (returnView) view = forecastReturnView;
  worker.terminate();
  for (const request of pending.values()) request.reject(new Error('Projection cancelled'));
  pending.clear();
  startWorker();
  await load(sources, true);
  notice('Projection cancelled.');
}
$('#cancel-forecast').onclick = action(() => cancelProjection(true));
$('#cancel-draft-forecast').onclick = action(async () => {
  await cancelProjection(false);
  $('#draft-forecast').textContent = 'Projection cancelled. Source drafts retained.';
});
startWorker();
const example = `base USD\nuse std\naccount checking : bank\naccount savings : bank\nentity acme : employer\nentity market #groceries\nopening 2026-01-01\n  checking 4200 USD\n  savings 1800 USD\nbudget groceries 400 USD monthly\n2026-01-05 checking <- acme 3200 USD #wages\n2026-01-08 checking -> market 84.20 USD\n2026-01-10 checking -> savings 500 USD\n`;
action(async () => {
  if (localStorage.getItem('axiomLastProject') === 'git') {
    gitMode = true;
    await load(await repository.readSources());
    notice('Opened the repository saved in this browser.');
  } else {
    await load([{ path: 'axiom.ax', text: example }]);
    notice('Example book · open your files to begin.');
  }
})();
