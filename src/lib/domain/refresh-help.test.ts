import { expect, test } from 'vitest';
import type { ErrorCode } from '../backend/types.gen';
import { GAMES, INFO } from './games';
import { refreshFailure } from './refresh-help';

const KNOWN: readonly ErrorCode[] = ['auth_expired', 'history_page_not_opened', 'game_not_found', 'network', 'rate_limited', 'invalid_url'];

test('a failed refresh names the game that failed, and never says the same thing twice', () => {
  for (const game of GAMES) for (const code of KNOWN) {
    const { title, text } = refreshFailure({ code, message: 'In the game, open the Wish / Warp / Signal Search history page, then click Refresh.' }, game);
    expect(title).toContain(INFO[game].short);
    expect(text, 'the core gives the same advice, for all three games at once').not.toContain('Signal Search history page');
    expect(Math.max(title.length, text.length), `${game}, ${code}: one line each`).toBeLessThanOrEqual(68);
  }
  expect(refreshFailure({ code: 'auth_expired', message: '' }, 'star_rail').text).toBe('In Star Rail, open Warp, then Records. Refresh once it loads.');
});

test('what the interface cannot know is told in the words of the core', () => {
  expect(refreshFailure({ code: 'api', message: 'The server returned an error: visit too frequently' }, 'zenless'))
    .toEqual({ title: 'Zenless could not be refreshed', text: 'The server returned an error: visit too frequently' });
});
