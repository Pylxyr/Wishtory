/**
 * One CSV cell. A cell that starts with = + - @ (or a tab or return) is a formula to a spreadsheet, so a leading quote
 * turns it into plain text; commas, quotes and line breaks are wrapped the usual way.
 */
export function csvCell(value: string | number): string {
  let s = String(value);
  if (/^[=+\-@\t\r]/.test(s)) s = `'${s}`;
  return /[",\n\r]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s;
}

export const csvRow = (cells: readonly (string | number)[]): string => cells.map(csvCell).join(',');
