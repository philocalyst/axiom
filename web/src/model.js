// Money stays text all the way to the table. Conversion to Number is confined
// to drawing axes, whose rounded coordinates are never written to the ledger.
export const views = [
  ['available', 'Pulse'],
  ['register', 'Ledger'],
  ['planning', 'Spend / Keep'],
  ['budget', 'Allowances'],
  ['limits', 'Limits'],
  ['balance', 'Positions'],
  ['lots', 'Holdings'],
  ['parts', 'Cost components'],
  ['gains', 'Realized gains'],
  ['claims', 'Docket'],
  ['agenda', 'Agenda'],
  ['contracts', 'Promises'],
  ['flow', 'Flow'],
  ['tax', 'Tax'],
  ['streams', 'Recurring'],
  ['forecast', 'Horizon'],
  ['diagnostics', 'Attention'],
];
export function zoomDays(value) {
  return Math.max(2, Math.round(2 * Math.exp((Number(value) / 1000) * Math.log(36525 / 2))));
}
export function dateText(day) {
  return new Date(day * 86400000).toISOString().slice(0, 10);
}
export function dayNumber(text) {
  return Math.floor(Date.parse(`${text}T00:00:00Z`) / 86400000);
}
export function timePosition(day, { from, until }) {
  return (day - from) / (until - from || 1);
}
export function cellText(cell) {
  if (cell.type === 'amount') return `${cell.value.value} ${cell.value.unit}`;
  if (cell.type === 'duration') {
    const { months, days } = cell.value;
    return (
      [
        [Math.trunc(months / 12), 'y'],
        [months % 12, 'm'],
        [days, 'd'],
      ]
        .filter(([value]) => value !== 0)
        .map(([value, unit]) => `${value}${unit}`)
        .join('') || '0d'
    );
  }
  if (cell.type === 'empty') return '—';
  return String(cell.value ?? '');
}
export function tableRows(table) {
  return table.rows.map((row) => ({
    ...row,
    cells: table.cells.slice(row.cells.start, row.cells.end),
  }));
}
export function escapeHtml(text) {
  return String(text).replace(
    /[&<>"']/g,
    (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch],
  );
}
export function sourcePath(text) {
  const path = text.trim().replaceAll('\\', '/');
  if (
    !path.endsWith('.ax') ||
    path.startsWith('/') ||
    /^[a-z]:/i.test(path) ||
    path.split('/').some((part) => !part || ['.', '..', '.git'].includes(part))
  )
    throw new Error('Choose a relative .ax file inside this book.');
  return path;
}
export function appendSource(before, addition) {
  const newline = before.includes('\r\n') ? '\r\n' : '\n';
  const separator = before && !before.endsWith('\n') ? newline : '';
  return before + separator + addition.replace(/\r?\n/g, newline);
}
