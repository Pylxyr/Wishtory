/** The core refuses nicknames longer than this, or with characters nobody can see. */
export const NICKNAME_MAX = 40;

/** Makes a nickname the core accepts out of anything an older version let through. */
export const tidyNickname = (raw: string): string =>
  [...raw.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, '').trim()].slice(0, NICKNAME_MAX).join('').trim();
