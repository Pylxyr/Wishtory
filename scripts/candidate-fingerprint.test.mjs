import test from 'node:test';
import assert from 'node:assert/strict';
import { changedEntries } from './candidate-fingerprint.mjs';

const catalog = (version, ...items) => ({ schema_version: 1, catalog_version: version, generated_at: `t${version}`, items });
const item = (id, name = 'n') => ({ game: 'nap', id, name });

test('versions and timestamps are not part of what is proposed', () => {
  assert.deepEqual(changedEntries(catalog(1, item('1')), catalog(2, item('1'))), []);
  assert.deepEqual(changedEntries(catalog(1, item('1')), catalog(2, item('1'), item('2'))), changedEntries(catalog(8, item('1')), catalog(9, item('1'), item('2'))));
});

test('an unrelated change on main leaves the proposed changes the same', () => {
  const first = changedEntries(catalog(1, item('1')), catalog(2, item('1'), item('2')));
  assert.deepEqual(changedEntries(catalog(3, item('1', 'renamed')), catalog(4, item('1', 'renamed'), item('2'))), first);
});

test('new, changed and removed entries all count', () => {
  assert.equal(changedEntries(catalog(1, item('1'), item('2')), catalog(1, item('1', 'x'), item('3'))).length, 3);
  assert.equal(changedEntries({ genshin_icons: { 1: 'a' } }, { genshin_icons: { 1: 'a', 2: 'b' } }).length, 1);
});
