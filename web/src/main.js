import './style.css';
import { zipSync, strToU8 } from 'fflate';
import {
  views,
  zoomDays,
  dateText,
  dayNumber,
  cellText,
  tableRows,
  sourcePath,
  appendSource,
  escapeHtml as esc,
} from './model.js';
import * as repository from './git.js';
const $ = (selector) => document.querySelector(selector);
let worker,
  sequence = 0,
  pending = new Map(),
  sources = [],
  documents = [],
  directory = null,
  gitMode = false,
  view = 'available',
  forecastReturnView = 'available',
  center,
  revision = '',
  editTimer,
  bank = null,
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
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    pending.set(id, { resolve, reject });
    worker.postMessage({ id, method, args });
  });
}
function notice(text, error = false) {
  $('#notice').textContent = text;
  $('#notice').classList.toggle('error', error);
}
async function load(next) {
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
  lensGeneration++;
  $('#lens').close();
  const generation = ++refreshGeneration;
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
}
function renderTable(table) {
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
  const values = tableRows(table)
    .map((row) => Number(row.cells[2]?.value?.value))
    .filter(Number.isFinite);
  if (!values.length) {
    $('#chart').innerHTML = '';
    return;
  }
  const low = Math.min(...values),
    high = Math.max(...values),
    span = high - low || 1;
  const points = values
    .map(
      (n, i) =>
        `${values.length === 1 ? 0 : (i / (values.length - 1)) * 1000},${140 - ((n - low) / span) * 110}`,
    )
    .join(' ');
  $('#chart').innerHTML =
    `<svg viewBox="0 0 1000 160" role="img" aria-label="Net worth over the selected span"><line x1="0" y1="150" x2="1000" y2="150"/><polyline points="${points}"/></svg><div class="chart-label"><span>NET WORTH</span><strong>${esc(values.at(-1).toLocaleString(undefined, { maximumFractionDigits: 2 }))}</strong><span>${esc(tableRows(table).at(-1)?.cells[2]?.value?.unit || '')}</span></div>`;
}
async function openEditor(file = 0, start = 0) {
  documents = JSON.parse(await call('documents'));
  $('#source-file').innerHTML = documents
    .map(
      (s, i) => `<option value="${i}">${esc(s.path)}${s.readOnly ? ' (read-only)' : ''}</option>`,
    )
    .join('');
  $('#source-file').value = String(file);
  selectDocument();
  if (!$('#editor').open) $('#editor').showModal();
  const bytePrefix = new TextEncoder().encode($('#source').value).slice(0, start);
  const caret = new TextDecoder().decode(bytePrefix).length;
  $('#source').setSelectionRange(caret, caret);
  $('#source').focus();
}
function selectDocument() {
  clearTimeout(editTimer);
  const source = documents[Number($('#source-file').value)];
  $('#source').value = source?.text || '';
  $('#source').readOnly = Boolean(source?.readOnly);
  $('#apply').disabled = !source || source.readOnly;
  $('#format-source').disabled = !source || source.readOnly;
  $('#preview').textContent = source?.readOnly ? 'Shipped system module · read-only' : '';
  $('#consequences').hidden = true;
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
    $('#forecast-until').value = dateText(dayNumber($('#today').value) + 365);
    $('#forecast-dialog').showModal();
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
$('#edit-open').onclick = action(() => openEditor());
$('#source-file').onchange = selectDocument;
$('#source').oninput = () => {
  clearTimeout(editTimer);
  $('#consequences').hidden = true;
  const source = documents[Number($('#source-file').value)];
  if (!source || source.readOnly) return;
  const text = $('#source').value;
  $('#preview').textContent = 'Checking draft…';
  editTimer = setTimeout(
    action(async () => {
      const result = JSON.parse(await call('preview', source.path, text));
      if (
        source !== documents[Number($('#source-file').value)] ||
        text !== $('#source').value ||
        result.base_revision !== revision
      )
        return;
      $('#preview').textContent =
        result.diagnostics.map((d) => `${d.code}: ${d.message}`).join('\n') ||
        'This draft has no diagnostics.';
      $('#current-balance').innerHTML = tableMarkup(result.before, false);
      $('#draft-balance').innerHTML = tableMarkup(result.balance, false);
      $('#draft-balance-title').textContent = result.diagnostics.some(
        (diagnostic) => diagnostic.severity === 'error',
      )
        ? 'Draft balances · contains errors'
        : 'Draft balances';
      $('#consequences').hidden = false;
    }),
    250,
  );
};
$('#format-source').onclick = action(async () => {
  const source = documents[Number($('#source-file').value)];
  if (!source || source.readOnly) return;
  const text = $('#source').value;
  const formatted = await call('format', source.path, text);
  if (source !== documents[Number($('#source-file').value)] || text !== $('#source').value) return;
  $('#source').value = formatted;
  $('#source').oninput();
  $('#source').focus();
});
$('#apply').onclick = action(async () => {
  const file = Number($('#source-file').value);
  const source = documents[file];
  if (!source || source.readOnly) return;
  const edits = [
    {
      file,
      span: { start: 0, end: new TextEncoder().encode(source.text).length },
      text: $('#source').value,
    },
  ];
  const result = JSON.parse(await call('apply', revision, JSON.stringify(edits)));
  revision = result.after;
  sources = JSON.parse(await call('sources'));
  await openEditor(file);
  await refresh();
  notice('Edit applied. Save or export to persist it.');
});
for (const method of ['undo', 'redo'])
  $(`#${method}`).onclick = action(async () => {
    if (await call(method)) {
      revision = await call('revision');
      sources = JSON.parse(await call('sources'));
      await openEditor(Number($('#source-file').value));
      await refresh();
    }
  });
$('#results').onclick =
  $('#attention').onclick =
  $('#lens-results').onclick =
    action(async (event) => {
      const noun = event.target.closest('[data-noun]');
      if (noun) {
        await openLens(noun.dataset.namespace, noun.dataset.noun);
        return;
      }
      const row = event.target.closest('[data-file]');
      if (row) await openEditor(Number(row.dataset.file), Number(row.dataset.start));
    });
$('#git-open').onclick = () => $('#git-dialog').showModal();
$('#git-close').onclick = () => $('#git-dialog').close();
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
  $('#git-sync').hidden = false;
  $('#git-state').textContent = 'Cloned into browser storage.';
  notice('Repository opened.');
});
$('#commit').onclick = action(async () => {
  const oid = await repository.commit(JSON.parse(await call('sources')), {
    name: $('#author').value,
    email: $('#email').value,
  });
  $('#git-state').textContent = `Committed ${oid.slice(0, 12)}`;
});
$('#pull').onclick = action(async () => {
  repository.configure(Object.fromEntries(new FormData($('#git-form'))));
  await repository.writeSources(JSON.parse(await call('sources')));
  await load(await repository.pull());
  $('#git-state').textContent = 'Fetched and fast-forwarded.';
});
$('#push').onclick = action(async () => {
  repository.configure(Object.fromEntries(new FormData($('#git-form'))));
  await repository.push();
  $('#git-state').textContent = 'Pushed commits.';
});
$('#forecast-form').onsubmit = action(async (event) => {
  event.preventDefault();
  notice('Projecting independent paths…');
  const submit = event.submitter;
  submit.disabled = true;
  try {
    const result = JSON.parse(
      await call(
        'forecast',
        JSON.stringify({
          until: dayNumber($('#forecast-until').value),
          paths: Number($('#paths').value),
          seed: 0,
          infer: true,
          scenarios: [],
        }),
      ),
    );
    $('#view-title').textContent = 'Horizon';
    $('#results').innerHTML =
      `<table><thead><tr><th>Through</th><th>10th percentile</th><th>Median</th><th>90th percentile</th></tr></thead><tbody>${result.bands.map((b) => `<tr><td>${dateText(b.day)}</td><td>${esc(b.low)} ${esc(result.unit)}</td><td>${esc(b.median)} ${esc(result.unit)}</td><td>${esc(b.high)} ${esc(result.unit)}</td></tr>`).join('')}</tbody></table>`;
    $('#forecast-dialog').close();
    const errors = result.diagnostics.filter((d) => d.severity === 'error');
    notice(
      errors.length
        ? errors.map((d) => d.message).join(' · ')
        : `${result.paths} simulated paths · bootstrap ranges describe this model, not a guarantee.`,
      errors.length > 0,
    );
  } finally {
    submit.disabled = false;
  }
});
$('#cancel-forecast').onclick = action(async () => {
  $('#forecast-dialog').close();
  view = forecastReturnView;
  worker.terminate();
  for (const request of pending.values()) request.reject(new Error('Projection cancelled'));
  pending.clear();
  startWorker();
  await load(sources);
  notice('Projection cancelled.');
});
startWorker();
const example = `base USD\nuse std\naccount checking : bank\naccount savings : bank\nentity acme : employer\nentity market #groceries\nopening 2026-01-01\n  checking 4200 USD\n  savings 1800 USD\nbudget groceries 400 USD monthly\n2026-01-05 checking <- acme 3200 USD #wages\n2026-01-08 checking -> market 84.20 USD\n2026-01-10 checking -> savings 500 USD\n`;
action(async () => {
  if (localStorage.getItem('axiomLastProject') === 'git') {
    gitMode = true;
    $('#git-sync').hidden = false;
    await load(await repository.readSources());
    notice('Opened the repository saved in this browser.');
  } else {
    await load([{ path: 'axiom.ax', text: example }]);
    notice('Example book · open your files to begin.');
  }
})();
