import type { GameId } from '../backend/types.gen';

export const GAMES: readonly GameId[] = ['genshin', 'star_rail', 'zenless'];

/** The words and numbers that differ per game, in one place, so every screen says "S-rank" for Zenless and "5★" elsewhere. */
export interface GameInfo {
  id: GameId;
  /** How the catalog names the game (`CatalogItem.game`). */
  key: 'hk4e' | 'hkrpg' | 'nap';
  name: string; short: string; abbr: string;
  /** Where the game shows its history, and what to do there before a refresh. */
  historyPage: string; howTo: string;
  r5: string; r4: string; r3: string;
  currency: string; pullCost: number;
  /** The colour theme "Follow the game" stands for. */
  themeId: string;
}

export const INFO: Readonly<Record<GameId, GameInfo>> = {
  genshin: {
    id: 'genshin', key: 'hk4e', name: 'Genshin Impact', short: 'Genshin', abbr: 'GI',
    historyPage: 'Wish, then History', howTo: 'Open the Paimon menu, then Wish, then History, and flick through a banner tab.',
    r5: '5★', r4: '4★', r3: '3★', currency: 'Primogems', pullCost: 160, themeId: 'teyvat'
  },
  star_rail: {
    id: 'star_rail', key: 'hkrpg', name: 'Honkai: Star Rail', short: 'Star Rail', abbr: 'SR',
    historyPage: 'Warp, then Records', howTo: 'Open Warp, then Records, and let the list load.',
    r5: '5★', r4: '4★', r3: '3★', currency: 'Stellar Jade', pullCost: 160, themeId: 'astral'
  },
  zenless: {
    id: 'zenless', key: 'nap', name: 'Zenless Zone Zero', short: 'Zenless', abbr: 'ZZ',
    historyPage: 'Signal Search, then History', howTo: 'Open Signal Search, then History, and let the list load.',
    r5: 'S-rank', r4: 'A-rank', r3: 'B-rank', currency: 'Polychromes', pullCost: 160, themeId: 'eridu'
  }
};

/** "5★" or "S-rank": how a game calls a rank of 5, 4 or 3. */
export const rankLabel = (game: GameId, rank: number): string => (rank === 5 ? INFO[game].r5 : rank === 4 ? INFO[game].r4 : INFO[game].r3);
