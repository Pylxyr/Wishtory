import { expect, test } from 'vitest';
import type { ErrorCode } from '../backend/types.gen';
import { GAMES, INFO } from './games';
import { refreshFailure, refreshWarning } from './refresh-help';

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

test('a warning of a finished refresh has a title that names what it is about', () => {
  const told = (warning: string) => refreshWarning(warning, 'genshin');
  const link = "An older link from the game's cache was used, which may be of another account, because the newest one did not work: The server did not answer.";
  const missing = 'The server did not answer. Saved 3 of 5 wishes. Refresh again to fetch the rest.', unread = '12 pulls could not be read and were not saved.';
  const rerun = 'Exclusive Rescreening could not be read (visit too frequently).', apart = 'Exclusive Rescreening could not be told apart from the ordinary channel, so it was not saved.';
  expect(told(link)).toEqual({ title: 'These pulls may belong to another account', text: "An older link from the game's cache was used because the newest one did not work: The server did not answer." });
  expect(told(missing)).toEqual({ title: 'Not all pulls could be read', text: missing });
  expect(told('Too many requests. Saved 2 of 4 banners; click Refresh again to fetch the rest.').title).toBe('Not all pulls could be read');
  expect(told(rerun)).toEqual({ title: 'Exclusive Rescreening could not be read', text: rerun });
  expect(told(apart)).toEqual({ title: 'Exclusive Rescreening was not saved', text: apart });
  expect(told(unread), 'one short sentence says it all').toEqual({ title: '12 pulls could not be read and were not saved' });
  expect(told('1 pull could not be read and was not saved.')).toEqual({ title: '1 pull could not be read and was not saved' });
  // Several at once come as one text: nothing of it is lost, and the most important one names it.
  expect(told(`${link} ${missing} ${unread}`).title).toBe('These pulls may belong to another account');
  expect(told(`${missing} ${rerun} ${unread}`)).toEqual({ title: 'Not all pulls could be read', text: `${missing} ${rerun} ${unread}` });
  expect(told(`${rerun} ${unread}`)).toEqual({ title: 'Exclusive Rescreening could not be read', text: `${rerun} ${unread}` });
  expect(told(`${rerun} W-Engine Reverberation could not be told apart from the ordinary channel, so it was not saved.`).title).toBe('W-Engine Reverberation was not saved');
  const other = 'Something happened that this version does not know. It has two sentences.';
  expect(told(other)).toEqual({ title: 'Genshin was refreshed, but not everything went well', text: other });
});
