// The accounts the mock knows, and what a refresh adds to them.
import { toMoment, toServerTime } from '../../domain/time';
import type { Account, FetchSummary, GameId, Gap, Missing } from '../types.gen';
import { Analysis } from './analysis';
import { bannersAround, isOpen, itemKind, pools } from './game-data';
import type { MockOptions } from './options';
import { Dealer, playHistory, type MockPull, type PoolPlan } from './pulls';
import { Random } from './random';

const DAY = 86_400_000;

interface Profile { game: GameId; uid: string; nickname: string; timezone: number; share: number; pools: PoolPlan[]; late?: boolean; silence?: boolean }

/**
 * Between them: a guaranteed featured 5★, a pool in soft pity, one without a nickname and one without a single pull. Three
 * have histories that do not tell everything: Aether's, on another server, was saved from the middle on (`late`), Caelus' comes from
 * two files with half a year between them (`silence`), and Wise has made pulls that were never saved. The README of the interface says
 * which case is where.
 */
const PROFILES: readonly Profile[] = [
  { game: 'genshin', uid: '812345678', nickname: 'Lumine', timezone: 8, share: 1, pools: [
    { pool: 'character', share: 0.5, open: 61, guaranteed: true }, { pool: 'weapon', share: 0.2, open: 33 },
    { pool: 'chronicled', share: 0.08, open: 12 }, { pool: 'standard', share: 0.22, open: 45 }] },
  { game: 'genshin', uid: '700246813', nickname: 'Aether', timezone: 1, share: 0.3, late: true, pools: [
    { pool: 'character', share: 0.6, open: 5 }, { pool: 'weapon', share: 0.04, open: 14 }, { pool: 'standard', share: 0.36, open: 22 }] },
  { game: 'star_rail', uid: '702468135', nickname: 'Stelle', timezone: 8, share: 1, pools: [
    { pool: 'character', share: 0.55, open: 78 }, { pool: 'weapon', share: 0.25, open: 29, guaranteed: true }, { pool: 'standard', share: 0.2, open: 7 }] },
  { game: 'star_rail', uid: '801357924', nickname: '', timezone: 8, share: 0, pools: [] },
  { game: 'star_rail', uid: '600135792', nickname: 'Caelus', timezone: -5, share: 0.5, silence: true, pools: [
    { pool: 'character', share: 0.6, open: 41, guaranteed: true }, { pool: 'weapon', share: 0.2, open: 12 }, { pool: 'standard', share: 0.2, open: 9 }] },
  { game: 'zenless', uid: '1300975312', nickname: 'Belle', timezone: 8, share: 1, pools: [
    { pool: 'character', share: 0.4, open: 12 }, { pool: 'weapon', share: 0.2, open: 51 },
    { pool: 'standard', share: 0.25, open: 30 }, { pool: 'bangboo', share: 0.15, open: 8 }] },
  { game: 'zenless', uid: '1500864209', nickname: 'Wise', timezone: 1, share: 0.4, pools: [
    { pool: 'character', share: 0.5, open: 12, gap: 'open' }, { pool: 'weapon', share: 0.35, open: 20, gap: 'settled' }, { pool: 'standard', share: 0.15, open: 9 }] }
];

/** One saved account. Its pulls are played only when somebody asks for them, so 50,000 of them do not slow the start. */
export class MockAccount {
  nickname: string;
  #pulls: MockPull[] | null = null;
  #analysis: Analysis | null = null;
  #count: number;
  /** What the person has said, by the end of the time it is about. */
  #said = new Map<string, Missing | null>();

  constructor(private profile: Profile, private world: World) {
    this.nickname = profile.nickname;
    this.#count = Math.round(world.options.pulls * profile.share);
  }
  get game() { return this.profile.game; }
  get uid() { return this.profile.uid; }
  /** Refresh replaces the pull array, so a copy can share it without playing a history nobody has opened. */
  copy(): MockAccount {
    const saved = new MockAccount(this.profile, this.world);
    saved.nickname = this.nickname;
    saved.#pulls = this.#pulls;
    saved.#said = new Map(this.#said);
    return saved;
  }
  get summary(): Account {
    const { game, uid, timezone } = this.profile;
    return { game, uid, nickname: this.nickname, timezone, pull_count: this.#pulls?.length ?? this.#count };
  }
  get pulls(): MockPull[] {
    const { game, timezone, pools } = this.profile;
    return (this.#pulls ??= playHistory(game, timezone, this.#count, pools, this.world.banners, this.world.now, this.world.options.seed, this.profile.silence));
  }
  get analysis(): Analysis {
    const { banners, now } = this.world, here = toServerTime(now, this.profile.timezone);
    return (this.#analysis ??= new Analysis(this.game, this.pulls, (pool) => isOpen(banners, this.game, pool, here), this.#gaps));
  }
  /** What a history leaves open: whether there were pulls before it, or in the long time between its two halves. */
  get #gaps(): Gap[] {
    const { pulls } = this, { late, silence } = this.profile;
    const at = (i: number, seconds: number) => toServerTime(toMoment(pulls[i].time, 0) + seconds * 1000, 0);
    const gap = (from: string | null, to: string): Gap => ({ from, to, missing: this.#said.get(to) ?? null });
    if (late && pulls.length) return [gap(null, at(0, -1))];
    const half = silence ? pulls.findIndex(({ time }, i) => i > 0 && toMoment(time, 0) - toMoment(pulls[i - 1].time, 0) > 100 * DAY) : -1;
    return half < 0 ? [] : [gap(at(half - 1, 1), at(half, -1))];
  }
  /** Takes the answer about a time, and says whether anybody asked about it. */
  answerGap({ from, to }: Pick<Gap, 'from' | 'to'>, missing: Missing | null): boolean {
    if (!this.#gaps.some((gap) => gap.from === from && gap.to === to)) return false;
    this.#said.set(to, missing);
    this.#analysis = null;
    return true;
  }

  /** What a refresh brings: a ten-pull on the character banner with a 5★ in it, and with `?repeats=12` the end of 12 pulls a file had added twice. */
  makeTenPull(): FetchSummary {
    const { game, uid, timezone } = this.profile;
    const { pity, hard_pity } = this.analysis.pity().find((p) => p.pool === 'character')!;
    const rules = pools[game].find((r) => r.key === 'character')!;
    const random = new Random(this.world.options.seed + this.pulls.length);
    const dealer = new Dealer(game, rules, this.world.banners, random);
    const hit = Math.min(7, Math.max(1, hard_pity - pity)); // the place of the 5★ within the ten
    const time = toServerTime(Date.now() - 60_000, timezone);
    const added = Array.from({ length: 10 }, (_, i): MockPull => {
      const pull = dealer.deal(time, i + 1 === hit ? 5 : i === 3 ? 4 : 3, 'featured');
      return { id: String(1_700_000_000_000_000 + this.pulls.length + i), ...pull };
    });
    let repeats = this.world.repeats;
    this.world.repeats = 0;
    const saved = this.pulls.filter((p) => !(repeats > 0 && p.item.rarity === 3 && repeats--));
    const repeats_removed = this.pulls.length - saved.length;
    this.#pulls = [...saved, ...added];
    this.#analysis = null;
    const star = this.analysis.pity().find((p) => p.pool === 'character')!.recent_fives[0];
    return {
      game, uid, fetched: 200, added: added.length, repeats_removed, warning: null, safety_copy_id: null,
      highlights: [{ ...star, kind: itemKind(added[hit - 1].item), rank: 5, pool: 'character' }]
    };
  }
}

export class World {
  readonly now = Date.now();
  readonly banners;
  accounts: MockAccount[];
  /** Pulls a file has added twice, which the next refresh finds out and removes. */
  repeats: number;

  constructor(readonly options: MockOptions) {
    this.banners = bannersAround(this.now, options.day);
    this.repeats = options.repeats;
    this.accounts = options.accounts === 'none' ? [] : PROFILES.map((p) => new MockAccount(p, this));
  }
  account(game: GameId, uid: string): MockAccount | undefined { return this.accounts.find((a) => a.game === game && a.uid === uid); }

  /** The account a refresh of this game reads: its first one, which appears if nothing was saved yet. */
  refreshed(game: GameId): MockAccount {
    const known = this.accounts.find((a) => a.game === game);
    if (known) return known;
    const fresh = new MockAccount({ ...PROFILES.find((p) => p.game === game)!, share: 0, nickname: '' }, this);
    this.accounts = [...this.accounts, fresh];
    return fresh;
  }
}
