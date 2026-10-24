// Money stays text all the way to the table. Conversion to Number is confined
// to drawing axes, whose rounded coordinates are never written to the ledger.
export const views = [
  ['available', 'Pulse'],
  ['register', 'Ledger'],
  ['budget', 'Plan'],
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
export function cellText(cell) {
  if (cell.type === 'amount') return `${cell.value.value} ${cell.value.unit}`;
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
