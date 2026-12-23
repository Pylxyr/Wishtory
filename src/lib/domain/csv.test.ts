import { expect, test } from 'vitest';
import { csvCell, csvRow } from './csv';

test('plain text and numbers are left alone', () => {
  expect([csvCell('Xingqiu'), csvCell(42), csvCell('Kamisato Ayato - Alt')]).toEqual(['Xingqiu', '42', 'Kamisato Ayato - Alt']);
});

test('a cell that starts like a formula becomes plain text', () => {
  for (const formula of ['=SUM(A1)', '+1', '-2+3', '@cmd', '\tx', '\rx']) expect(csvCell(formula)).toMatch(/^"?'/);
  expect(csvCell(-1)).toBe("'-1");
  expect(csvCell('=HYPERLINK("http://x")')).toBe(`"'=HYPERLINK(""http://x"")"`);
});

test('commas, quotes and line breaks are wrapped', () => {
  expect(csvRow(['a,b', 'say "hi"', 'a\nb', 5])).toBe('"a,b","say ""hi""","a\nb",5');
});
