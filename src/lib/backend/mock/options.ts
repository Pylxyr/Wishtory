// What a tester can choose in the address, for example `?pulls=220&seed=3&slow=1`.
export interface MockOptions {
  /** Another number gives other, equally believable pulls; the same number always gives the same ones. */
  seed: number;
  /** Pulls saved on each game's first account. */
  pulls: number;
  /** Answers arrive late and out of order, the way a busy PC gives them. */
  slow: boolean;
  /** `none` is the first start: no account at all. */
  accounts: 'some' | 'none';
  /** Which state of cloud backup to begin in. */
  cloud: 'signed_out' | 'ready' | 'expired' | 'passphrase_mismatch';
}

export function readOptions(search: string): MockOptions {
  const q = new URLSearchParams(search);
  const count = (name: string, fallback: number) => {
    const n = Number(q.get(name) ?? fallback);
    return Number.isInteger(n) && n >= 0 ? n : fallback;
  };
  const cloud = q.get('cloud');
  return {
    seed: count('seed', 7), pulls: count('pulls', 1200), slow: q.get('slow') === '1',
    accounts: q.get('accounts') === '0' ? 'none' : 'some',
    cloud: cloud === 'ready' || cloud === 'expired' || cloud === 'passphrase_mismatch' ? cloud : 'signed_out'
  };
}
