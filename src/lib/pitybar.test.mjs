// The History pity bar follows the pool a pull was made in, not one set of numbers for every pool.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pityBar } from './pitybar.ts';

const pools = [
  { banner: 'character', hard_pity: 90, soft_pity: 74 },
  { banner: 'weapon', hard_pity: 80, soft_pity: 63 },
  { banner: 'beginner', hard_pity: 50, soft_pity: null },
];
const pull = (rank, pity, banner_key) => ({ rank, pity, banner_key });

test('a weapon pool fills against its own hard pity of 80, not 90', () => {
  assert.deepEqual(pityBar(pull(5, 72, 'weapon'), pools), { pct: 90, soft: true });
  assert.equal(pityBar(pull(5, 80, 'weapon'), pools).pct, 100);
});

test('the soft marker uses the pool\'s own soft pity', () => {
  assert.equal(pityBar(pull(5, 63, 'weapon'), pools).soft, true);
  assert.equal(pityBar(pull(5, 62, 'weapon'), pools).soft, false);
  assert.equal(pityBar(pull(5, 74, 'character'), pools).soft, true);
  assert.equal(pityBar(pull(5, 73, 'character'), pools).soft, false);
});

test('a pool without a soft pity never shows one', () => {
  assert.deepEqual(pityBar(pull(5, 45, 'beginner'), pools), { pct: 90, soft: false });
});

test('a 4-star is out of 10 in every pool and never soft', () => {
  assert.deepEqual(pityBar(pull(4, 5, 'weapon'), pools), { pct: 50, soft: false });
  assert.deepEqual(pityBar(pull(4, 10, 'character'), pools), { pct: 100, soft: false });
});

test('an unknown pool falls back to 90 and 74', () => {
  assert.deepEqual(pityBar(pull(5, 74, ''), pools), { pct: (74 / 90) * 100, soft: true });
  assert.deepEqual(pityBar(pull(5, 74, 'collab'), []), { pct: (74 / 90) * 100, soft: true });
});

test('no bar without a pity figure or below 4-star', () => {
  assert.equal(pityBar(pull(5, null, 'weapon'), pools), null);
  assert.equal(pityBar(pull(3, 4, 'weapon'), pools), null);
});

test('the bar never runs past full', () => {
  assert.equal(pityBar(pull(5, 95, 'character'), pools).pct, 100);
});
