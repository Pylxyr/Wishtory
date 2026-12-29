// What a tester can choose in the address, for example `?pulls=220&seed=3&slow=1`.
import type { CloudState } from '../types.gen';

const CLOUD: readonly CloudState[] = ['ready', 'expired', 'passphrase_mismatch', 'passphrase_undecided'];

export interface MockOptions {
  /** Another number gives other, equally believable pulls; the same number always gives the same ones. */
  seed: number;
  /** Pulls saved on each game's first account. */
  pulls: number;
  /** Answers arrive late and out of order, the way a busy PC gives them. */
  slow: boolean;
  /** `fails` once, with the longest thing the Rust side can have to say; trying again works. */
  start: 'works' | 'fails';
  /** `none` is the first start: no account at all. */
  accounts: 'some' | 'none';
  /** Which state of cloud backup to begin in. */
  cloud: CloudState;
  /** The day of the published banner schedule that is today. On 2026-09-01 a collaboration and a rerun period are open. */
  day: string;
  /** Pulls an upgrade found saved twice, which the notice above the page tells about; 0 for no notice. */
  upgraded: number;
  /** Pulls a file has added twice, which the next refresh removes. */
  repeats: number;
}

export function readOptions(search: string): MockOptions {
  const q = new URLSearchParams(search);
  const count = (name: string, fallback: number) => {
    const n = Number(q.get(name) ?? fallback);
    return Number.isInteger(n) && n >= 0 ? n : fallback;
  };
  const day = q.get('day') ?? '';
  return {
    seed: count('seed', 7), pulls: count('pulls', 1200), slow: q.get('slow') === '1',
    start: q.get('start') === 'fails' ? 'fails' : 'works', accounts: q.get('accounts') === '0' ? 'none' : 'some',
    cloud: CLOUD.find((state) => state === q.get('cloud')) ?? 'signed_out',
    day: /^\d{4}-\d\d-\d\d$/.test(day) ? day : '2026-12-21', upgraded: count('upgraded', 0), repeats: count('repeats', 0)
  };
}
