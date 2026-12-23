import type { Account } from '../backend/types.gen';

/**
 * What an account is called on screen: its nickname, or "Account 2" for the second one of its game. People share pictures of
 * the pages of a game, so a UID is only shown where accounts are told apart: in the account menu and on Accounts.
 */
export const accountName = (account: Account, all: readonly Account[]): string =>
  account.nickname || `Account ${all.filter((a) => a.game === account.game).findIndex((a) => a.uid === account.uid) + 1}`;

/** The core refuses nicknames longer than this, or with characters nobody can see. */
export const NICKNAME_MAX = 40;

/** Makes a nickname the core accepts out of anything an older version let through. */
export const tidyNickname = (raw: string): string =>
  [...raw.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, '').trim()].slice(0, NICKNAME_MAX).join('').trim();
