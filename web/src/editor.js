import { dateText, dayNumber, escapeHtml as esc } from './model.js';
import { forecastComparison } from './planning.js';

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

// Textareas use UTF-16 positions; source locations use UTF-8 byte boundaries.
export function byteOffset(text, caret) {
  if (!Number.isInteger(caret) || caret < 0 || caret > text.length)
    throw new Error('Caret is outside the document.');
  if (
    caret > 0 &&
    caret < text.length &&
    /[\uD800-\uDBFF]/.test(text[caret - 1]) &&
    /[\uDC00-\uDFFF]/.test(text[caret])
  )
    throw new Error('Caret splits a Unicode character.');
  return encoder.encode(text.slice(0, caret)).length;
}

export function caretOffset(text, offset) {
  const bytes = encoder.encode(text);
  if (!Number.isInteger(offset) || offset < 0 || offset > bytes.length)
    throw new Error('Source location is outside the document.');
  return decoder.decode(bytes.subarray(0, offset)).length;
}

// The textarea normalizes CRLF even when the captured document preserves it.
export function textareaByteOffset(text, caret) {
  byteOffset(text.replace(/\r\n?/g, '\n'), caret);
  let at = 0;
  for (let visible = 0; visible < caret; visible++, at++)
    if (text[at] === '\r' && text[at + 1] === '\n') at++;
  return byteOffset(text, at);
}

function textareaCaret(text, offset) {
  return text.slice(0, caretOffset(text, offset)).replace(/\r\n?/g, '\n').length;
}

export function createEditor({ call, analyzeCall, revision, date, changed, tableMarkup }) {
  const $ = (selector) => document.querySelector(selector);
  const dialog = $('#editor');
  const input = $('#source');
  const files = $('#source-file');
  let committed = new Map();
  let documents = [];
  const drafts = new Map();
  let loadedRevision;
  let loadedDate;
  let version = 0;
  let generation = 0;
  let timer;
  let capture;
  let refreshRequest = 0;
  let project = 0;
  let mutating = false;
  let caret = '';
  let projecting = false;

  const current = () => documents[Number(files.value)];
  const textFor = (source) => drafts.get(source.path) ?? source.text;
  function invalidate() {
    version++;
    capture = null;
    generation++;
    clearTimeout(timer);
    $('#draft-forecast').textContent = '';
  }
  function stamp() {
    return {
      generation,
      version,
      revision: revision(),
      date: date(),
      path: current()?.path,
      text: input.value,
      caret: input.selectionStart,
      end: input.selectionEnd,
    };
  }
  function fresh(request) {
    const now = stamp();
    return dialog.open && Object.keys(request).every((key) => request[key] === now[key]);
  }
  function showError(error) {
    $('#preview').textContent = error.message || String(error);
  }
  function options(path) {
    files.innerHTML = documents
      .map(
        (source, file) =>
          `<option value="${file}">${esc(source.path)}${source.readOnly ? ' (read-only)' : ''}</option>`,
      )
      .join('');
    const file = documents.findIndex((source) => source.path === path);
    files.value = String(Math.max(0, file));
  }
  function selectDocument(start = 0, end = start) {
    generation++;
    clearTimeout(timer);
    const source = current();
    input.value = source ? textFor(source) : '';
    input.readOnly = !source || Boolean(source.readOnly);
    $('#apply').disabled = input.readOnly || mutating;
    $('#format-source').disabled = input.readOnly;
    $('#definition').disabled = !source || mutating;
    $('#preview').textContent = source?.readOnly ? 'Shipped system module · read-only' : '';
    $('#consequences').hidden = true;
    $('#definition-targets').replaceChildren();
    $('#signature').replaceChildren();
    input.setSelectionRange(
      source ? textareaCaret(textFor(source), start) : 0,
      source ? textareaCaret(textFor(source), end) : 0,
    );
    schedule();
    if (!$('#draft-until').value) $('#draft-until').value = dateText(dayNumber(date()) + 365);
  }
  async function refresh() {
    const expected = revision();
    const expectedDate = date();
    if (loadedRevision === expected) {
      if (loadedDate !== expectedDate) {
        loadedDate = expectedDate;
        invalidate();
        $('#consequences').hidden = true;
        $('#definition-targets').replaceChildren();
        schedule();
      }
      return;
    }
    const request = ++refreshRequest;
    const next = JSON.parse(await call('documents'));
    if (request !== refreshRequest || revision() !== expected || date() !== expectedDate) return;
    const path = current()?.path;
    const nextCommitted = new Map(next.map((source) => [source.path, source]));
    for (const [path] of drafts) {
      const before = committed.get(path);
      const after = nextCommitted.get(path);
      if (!before || !after || after.readOnly || before.text !== after.text) drafts.delete(path);
    }
    committed = nextCommitted;
    documents = next;
    loadedRevision = expected;
    loadedDate = expectedDate;
    invalidate();
    options(path);
    if (dialog.open) selectDocument();
  }
  function reset() {
    project++;
    refreshRequest++;
    drafts.clear();
    committed.clear();
    documents = [];
    loadedRevision = undefined;
    loadedDate = undefined;
    invalidate();
    if (dialog.open) dialog.close();
  }
  async function open(file = 0, start = 0) {
    await refresh();
    // Overview locations belong to the committed document list.
    const source = typeof file === 'string' ? committed.get(file) : [...committed.values()][file];
    if (!source) throw new Error('The source document is no longer available.');
    options(source?.path);
    if (!dialog.open) dialog.showModal();
    // A committed offset can only select the matching committed text exactly.
    selectDocument(drafts.has(source?.path) ? 0 : start);
    input.focus();
  }
  // Product actions stage ordinary source in the same all-draft editor capture.
  async function propose(path, transform) {
    const expected = { project, revision: revision(), date: date() };
    await refresh();
    if (
      expected.project !== project ||
      expected.revision !== revision() ||
      expected.date !== date()
    )
      throw new Error('The book or financial date changed. Review the action again.');
    const source = committed.get(path);
    if (!source || source.readOnly) throw new Error('Choose an authored source file.');
    const text = transform(textFor(source));
    drafts.set(path, text);
    invalidate();
    options(path);
    if (!dialog.open) dialog.showModal();
    selectDocument(encoder.encode(text).length);
    input.focus();
    await admitted(await analysis());
  }
  async function admitted(snapshot) {
    const preview = JSON.parse(await snapshot.preview());
    const errors = preview.source_diagnostics.filter(
      (diagnostic) => diagnostic.severity === 'error',
    );
    if (errors.length) throw new Error(errors.map((diagnostic) => diagnostic.message).join('\n'));
  }
  async function analysis() {
    const expected = revision();
    const expectedDate = date();
    if (capture?.version === version && capture.base === expected && capture.date === expectedDate)
      return capture.promise;
    const state = { version, base: expected, date: expectedDate };
    capture = state;
    state.promise = (async () => {
      const info = await call(
        'analyze',
        JSON.stringify([...drafts].map(([path, text]) => ({ path, text }))),
      );
      if (
        capture !== state ||
        revision() !== expected ||
        date() !== expectedDate ||
        info.base_revision !== expected ||
        info.at !== expectedDate
      )
        throw new Error('Draft analysis has changed.');
      const docs = JSON.parse(await analyzeCall(info.id, 'documents'));
      return {
        ...info,
        documents: docs,
        preview: () => (state.preview ??= analyzeCall(info.id, 'preview')),
      };
    })();
    return state.promise;
  }
  function renderSignature(help) {
    $('#signature').innerHTML = help
      ? help.signatures
          .map((signature, index) => {
            const active = signature.parameters[signature.active_parameter];
            return `<section class="${index === help.active_signature ? 'active-signature' : ''}"><code>${esc(signature.label)}</code><p>${esc(signature.documentation)}</p>${active ? `<p class="active-parameter"><strong>${esc(active.label)}</strong>${active.documentation ? ` · ${esc(active.documentation)}` : ''}</p>` : ''}</section>`;
          })
          .join('')
      : '';
  }
  async function update(request) {
    try {
      if (mutating || !fresh(request) || !request.path) return;
      const at = textareaByteOffset(textFor(current()), request.caret);
      const snapshot = await analysis();
      if (!fresh(request)) return;
      const [preview, signature] = await Promise.all([
        current().readOnly ? null : snapshot.preview(),
        analyzeCall(snapshot.id, 'signature_help', request.path, at),
      ]);
      if (!fresh(request)) return;
      renderSignature(JSON.parse(signature));
      if (preview !== null) {
        const result = JSON.parse(preview);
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
      }
    } catch (error) {
      if (fresh(request)) showError(error);
    }
  }
  function schedule(delay = 150) {
    clearTimeout(timer);
    if (!dialog.open) return;
    const position = JSON.stringify([current()?.path, input.selectionStart, input.selectionEnd]);
    if (position !== caret) {
      caret = position;
      generation++;
    }
    const request = stamp();
    timer = setTimeout(() => update(request), delay);
  }
  function edited() {
    const source = current();
    if (!source || source.readOnly) return;
    if (input.value === committed.get(source.path)?.text) drafts.delete(source.path);
    else drafts.set(source.path, input.value);
    invalidate();
    $('#consequences').hidden = true;
    $('#signature').replaceChildren();
    $('#definition-targets').replaceChildren();
    $('#preview').textContent = 'Checking draft…';
    schedule(250);
  }
  function jump(snapshot, location) {
    const target = snapshot.documents[location.file];
    if (!target) throw new Error('Definition document is missing.');
    // Keep this exact capture's file order and text for its locations.
    documents = snapshot.documents;
    options(target.path);
    selectDocument(location.span.start, location.span.end);
    input.focus();
  }
  async function definition() {
    if (mutating) return;
    const request = stamp();
    try {
      const at = textareaByteOffset(textFor(current()), request.caret);
      const snapshot = await analysis();
      if (!fresh(request)) return;
      const targets = JSON.parse(await analyzeCall(snapshot.id, 'definition', request.path, at));
      if (!fresh(request)) return;
      if (targets.length === 1) jump(snapshot, targets[0]);
      else {
        const container = $('#definition-targets');
        container.replaceChildren();
        if (!targets.length) container.textContent = 'No definition at this position.';
        for (const target of targets) {
          const source = snapshot.documents[target.file];
          const caret = caretOffset(source.text, target.span.start);
          const line = source.text.slice(0, caret).split('\n').length;
          const button = document.createElement('button');
          button.type = 'button';
          button.textContent = `${source.path}:${line} · ${source.text.slice(caret).split('\n')[0]}`;
          button.onclick = () => {
            if (fresh(request)) jump(snapshot, target);
          };
          container.append(button);
        }
      }
    } catch (error) {
      if (fresh(request)) showError(error);
    }
  }
  async function mutation(method) {
    if (mutating) return;
    const request = stamp();
    const expectedProject = project;
    mutating = true;
    for (const method of ['apply', 'undo', 'redo', 'definition']) $(`#${method}`).disabled = true;
    try {
      if (method === 'apply') {
        const source = current();
        if (!source || source.readOnly) return;
        const submitted = [...drafts];
        if (!submitted.length) return;
        await admitted(await analysis());
        if (
          project !== expectedProject ||
          version !== request.version ||
          revision() !== request.revision ||
          date() !== request.date ||
          current()?.path !== request.path
        )
          throw new Error('The draft changed. Review it before applying.');
        const paths = [...committed.keys()];
        await call(
          'apply',
          revision(),
          JSON.stringify(
            submitted.map(([path, text]) => ({
              file: paths.indexOf(path),
              span: { start: 0, end: encoder.encode(committed.get(path).text).length },
              text,
            })),
          ),
        );
        if (project !== expectedProject) return;
        // Applying commits the submitted version. Typing may have continued
        // while the worker answered, including reverting to the old base text.
        for (const [path, text] of submitted) {
          const base = committed.get(path);
          const latest = drafts.get(path) ?? base.text;
          committed.set(path, { ...base, text });
          if (latest === text) drafts.delete(path);
          else drafts.set(path, latest);
        }
      } else if (!(await call(method))) return;
      if (project !== expectedProject) return;
      await changed(method === 'apply' ? 'Edit applied. Save or export to persist it.' : '');
      await refresh();
    } catch (error) {
      if (fresh(request)) showError(error);
    } finally {
      mutating = false;
      $('#apply').disabled = input.readOnly;
      $('#undo').disabled = false;
      $('#redo').disabled = false;
      $('#definition').disabled = !current();
      schedule();
    }
  }
  async function projectDrafts() {
    if (projecting || mutating) return;
    const request = stamp();
    projecting = true;
    $('#project-drafts').disabled = true;
    $('#cancel-draft-forecast').hidden = false;
    $('#draft-forecast').textContent = 'Projecting the captured sources…';
    try {
      const until = $('#draft-until').value;
      if (!until || dayNumber(until) <= dayNumber(date()))
        throw new Error('Choose a horizon after the financial date.');
      const infer = $('#draft-infer').value === 'history';
      const spec = { until: dayNumber(until), infer, paths: 128, seed: 0, scenarios: [] };
      const snapshot = await analysis();
      await admitted(snapshot);
      if (!fresh(request)) return;
      const [before, draft] = await Promise.all([
        call('forecast', JSON.stringify(spec)),
        call(
          'forecast',
          JSON.stringify({
            ...spec,
            scenarios: snapshot.documents
              .filter((source) => !source.readOnly)
              .map(({ path, text }) => ({ path, text })),
          }),
        ),
      ]);
      if (!fresh(request)) return;
      $('#draft-forecast').innerHTML = forecastComparison(JSON.parse(before), JSON.parse(draft));
    } catch (error) {
      if (fresh(request)) $('#draft-forecast').textContent = error.message || String(error);
    } finally {
      projecting = false;
      $('#project-drafts').disabled = false;
      $('#cancel-draft-forecast').hidden = true;
    }
  }
  $('#project-drafts').onclick = projectDrafts;
  for (const id of ['draft-until', 'draft-infer'])
    $(`#${id}`).oninput = () => {
      generation++;
      $('#draft-forecast').textContent = '';
    };
  files.onchange = () => selectDocument();
  input.oninput = edited;
  for (const event of ['click', 'keyup', 'select']) input.addEventListener(event, () => schedule());
  input.addEventListener('keydown', (event) => {
    if (event.key === 'F12') {
      event.preventDefault();
      definition();
    }
  });
  dialog.addEventListener('close', () => {
    generation++;
    clearTimeout(timer);
  });
  $('#definition').onclick = definition;
  $('#format-source').onclick = async () => {
    const request = stamp();
    if (input.readOnly) return;
    try {
      const formatted = await call('format', request.path, request.text);
      if (!fresh(request)) return;
      input.value = formatted;
      edited();
      input.focus();
    } catch (error) {
      if (fresh(request)) showError(error);
    }
  };
  for (const method of ['apply', 'undo', 'redo']) $(`#${method}`).onclick = () => mutation(method);
  return { open, propose, refresh, reset, invalidate };
}
