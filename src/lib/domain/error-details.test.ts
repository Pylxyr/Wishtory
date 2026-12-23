import { expect, test } from 'vitest';
import { errorDetails } from './error-details';

const about = { version: '1.2.3', page: 'history', game: 'genshin' };

test('says where it happened and what it was', () => {
  expect(errorDetails({ code: 'database', message: 'The history file is damaged.' }, about))
    .toBe('Wishtory 1.2.3\nPage: history, genshin\nError: database\nThe history file is damaged.');
  expect(errorDetails(new TypeError('x is undefined'), about)).toContain('Error: TypeError\nx is undefined');
  expect(errorDetails(null, about)).toContain('Error: unknown\nnull');
});

test('never carries a link, a login key or an account number', () => {
  for (const message of ['No answer from https://example.com/log?authkey=SECRET&x=1.', 'Bad query authkey=SECRET', 'http://127.0.0.1/?a=SECRET failed', 'No pulls for 700SECRET'.replace('SECRET', '123456')])
    expect(errorDetails({ code: 'api', message }, about)).not.toMatch(/SECRET|700123456/);
});
