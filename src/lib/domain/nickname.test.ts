import { describe, expect, it } from 'vitest';
import type { Account } from '../backend/types.gen';
import { accountName } from './nickname';

const account = (game: Account['game'], uid: string, nickname: string | null = null) => ({ game, uid, nickname }) as Account;

describe('the name of an account', () => {
  const all = [account('star_rail', '700000001'), account('genshin', '800000001', 'Lumine'), account('genshin', '800000002')];
  it('is its nickname', () => expect(accountName(all[1], all)).toBe('Lumine'));
  it('counts within its own game when it has none, and never gives the UID away', () => {
    expect(all.map((a) => accountName(a, all))).toEqual(['Account 1', 'Lumine', 'Account 2']);
  });
});
