import { expect, test } from 'vitest';
import type { GameId, PullPlan } from '../backend/types.gen';
import { planNotes } from './plan';

const notes = (game: GameId, over: Partial<PullPlan>) =>
  planNotes(game, { pool: 'character', copies: 1, most_copies: 7, pity: 20, at_least: false, incomplete: false, guaranteed: false, featured: true, ...over }).join(' ');

test('a plan from a whole history needs no explaining', () => {
  expect(notes('star_rail', {})).toBe('');
  expect(notes('genshin', { guaranteed: true })).toBe('');
});

test('what is not known makes a plan careful, and it says so', () => {
  expect(notes('zenless', { at_least: true, guaranteed: null })).toBe(
    'It starts from the pulls that are certain. You may be further, so it may take fewer. It is not known whether your next S-Rank is guaranteed, so this does not count on it.');
  // Pulls that are missing change nothing about that: it starts from the counter, and never from 0.
  expect(notes('star_rail', { at_least: true, incomplete: true, guaranteed: null })).toBe(notes('star_rail', { at_least: true, guaranteed: null }));
});

test('what the games keep to themselves is named', () => {
  expect(notes('genshin', {})).toMatch(/Capturing Radiance/);
  expect(notes('genshin', { pool: 'weapon' })).toMatch(/Epitomized Path/);
  expect(notes('star_rail', { pool: 'weapon' })).toBe('');
  expect(notes('genshin', { pool: 'chronicled', featured: false, guaranteed: null })).toMatch(/^Any 5★ counts here.*course/);
  expect(notes('zenless', { pool: 'standard', featured: false, guaranteed: null })).toBe('Any S-Rank counts here, because none is featured.');
});
