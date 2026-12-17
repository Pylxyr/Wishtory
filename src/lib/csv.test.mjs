// Copying history as CSV must not hand a spreadsheet something it will run as a formula.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { csvCell, csvRow } from './csv.ts';

test('plain text and numbers are left alone', () => {
  assert.equal(csvCell('Xingqiu'), 'Xingqiu');
  assert.equal(csvCell(42), '42');
  assert.equal(csvCell(-1), "'-1");
});

test('a cell that starts like a formula is made plain text', () => {
  for (const f of ['=SUM(A1)', '+1', '-2+3', '@cmd', '\tx', '\rx']) assert.ok(csvCell(f).startsWith("'") || csvCell(f).startsWith('"\''), f);
  assert.equal(csvCell('=HYPERLINK("http://x")'), `"'=HYPERLINK(""http://x"")"`);
});

test('commas, quotes and line breaks are wrapped', () => {
  assert.equal(csvCell('a,b'), '"a,b"');
  assert.equal(csvCell('say "hi"'), '"say ""hi"""');
  assert.equal(csvCell('a\nb'), '"a\nb"');
});

test('a dash inside a name is not a formula', () => {
  assert.equal(csvCell('Kamisato Ayato - Alt'), 'Kamisato Ayato - Alt');
  assert.equal(csvRow(['2026-11-19 02:00:00', 'Lyney', '5★', 73, 'Myriad Patterns Unfold / Chanson of Many Waters']), '2026-11-19 02:00:00,Lyney,5★,73,Myriad Patterns Unfold / Chanson of Many Waters');
});
