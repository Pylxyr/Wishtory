import type { GameId, ItemKind } from '../backend/types.gen';

export const GAMES: readonly GameId[] = ['genshin', 'star_rail', 'zenless'];

/** The words and numbers that differ per game, in one place, so every screen says "S-Rank" for Zenless and "5★" elsewhere. */
export interface GameInfo {
  id: GameId;
  /** How the catalog names the game (`CatalogItem.game`). */
  key: 'hk4e' | 'hkrpg' | 'nap';
  name: string; short: string;
  /** Where the game shows its history, and what to do there before a refresh. */
  historyPage: string; howTo: string;
  /** What pulling is called: "Wish". One pull is a pull in every game. */
  wish: string;
  r5: string; r4: string; r3: string;
  /** What each kind of item is called, for more than one of them and in the middle of a sentence. */
  kinds: Record<ItemKind, string>;
  /**
   * What more than one copy is good for: the first copy of a character is C0, that of a weapon R1. Zenless has no letter for
   * its W-Engines: the game shows stars, which mean copies there and not a rank, so they never stand alone in a text.
   */
  copies: Record<'character' | 'weapon', { name: string; letter: string | null }>;
  currency: string; pullCost: number;
  /** The colour theme "Follow the game" stands for. */
  themeId: string;
}

export const INFO: Readonly<Record<GameId, GameInfo>> = {
  genshin: {
    id: 'genshin', key: 'hk4e', name: 'Genshin Impact', short: 'Genshin',
    historyPage: 'Wish, then History', howTo: 'Open the Paimon menu, then Wish, then History, and flick through a banner tab.',
    kinds: { character: 'characters', weapon: 'weapons', bangboo: 'Bangboo' },
    wish: 'Wish', r5: '5★', r4: '4★', r3: '3★', currency: 'Primogems', pullCost: 160, themeId: 'teyvat',
    copies: { character: { name: 'Constellation', letter: 'C' }, weapon: { name: 'Refinement', letter: 'R' } }
  },
  star_rail: {
    id: 'star_rail', key: 'hkrpg', name: 'Honkai: Star Rail', short: 'Star Rail',
    historyPage: 'Warp, then Records', howTo: 'Open Warp, then Records, and let the list load.',
    kinds: { character: 'characters', weapon: 'Light Cones', bangboo: 'Bangboo' },
    wish: 'Warp', r5: '5★', r4: '4★', r3: '3★', currency: 'Stellar Jade', pullCost: 160, themeId: 'astral',
    copies: { character: { name: 'Eidolon', letter: 'E' }, weapon: { name: 'Superimposition', letter: 'S' } }
  },
  zenless: {
    id: 'zenless', key: 'nap', name: 'Zenless Zone Zero', short: 'Zenless',
    historyPage: 'Signal Search, then History', howTo: 'Open Signal Search, then History, and let the list load.',
    kinds: { character: 'Agents', weapon: 'W-Engines', bangboo: 'Bangboo' },
    wish: 'Signal Search', r5: 'S-Rank', r4: 'A-Rank', r3: 'B-Rank', currency: 'Polychromes', pullCost: 160, themeId: 'eridu',
    copies: { character: { name: 'Mindscape', letter: 'M' }, weapon: { name: 'Overclock', letter: null } }
  }
};

/** "5★" or "S-Rank": how a game calls a rank of 5, 4 or 3. */
export const rankLabel = (game: GameId, rank: number): string => (rank === 5 ? INFO[game].r5 : rank === 4 ? INFO[game].r4 : INFO[game].r3);

/** "a 5★", "an S-Rank". */
export const aRank = (rank: string): string => (/^[AS]-/.test(rank) ? `an ${rank}` : `a ${rank}`);

/** What a number of copies is worth. */
export interface CopyLevel {
  /** "C2", "R5"; "Overclock 2" where the game has no letter for it. */
  short: string;
  /** "Constellation 2". */
  name: string;
  /** 2 of 6 for a character, 2 of 5 for a weapon, whose first copy counts. */
  level: number; most: number;
  /** Copies that raise nothing any more. */
  spare: number;
}

/** 3 of a character are "C2", 6 of a weapon "R5" and 1 to spare. null for a Bangboo. */
export function copyLabel(game: GameId, kind: ItemKind, count: number): CopyLevel | null {
  if (kind === 'bangboo') return null;
  const { name, letter } = INFO[game].copies[kind], [first, most] = kind === 'character' ? [0, 6] : [1, 5];
  const level = Math.min(most, first + count - 1), full = `${name} ${level}`;
  return { short: letter === null ? full : `${letter}${level}`, name: full, level, most, spare: count - 1 - (level - first) };
}

/** "Character Event Wish" as "Character": every pool of a game is a wish, a warp or a channel. The rerun pools of Zenless have a word of their own. */
export const shortPool = (label: string): string => label.replace(/(?<=.) (Event )?(Wish|Warp|Channel)$/, '').replace(/^.* (?=(Rescreening|Reverberation)$)/, '');
