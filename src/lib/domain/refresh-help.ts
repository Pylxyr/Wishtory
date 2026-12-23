import type { ErrorCode, GameId } from '../backend/types.gen';
import { INFO } from './games';

/** What to do next after a refresh failed, in the words of the game that was refreshed; null when the error says it all. */
export function refreshHelp(code: ErrorCode, game: GameId): string | null {
  const { short, historyPage } = INFO[game];
  switch (code) {
    case 'history_page_not_opened': case 'auth_expired': return `In ${short}, open ${historyPage}, let the list load, then refresh again.`;
    case 'game_not_found': return `Start ${short} once on this PC, or add its folder in Settings.`;
    case 'network': return 'Check your connection, then refresh again. Everything saved so far is kept.';
    case 'rate_limited': return 'The game’s server asks for a pause. Wait a few minutes, then refresh again.';
    default: return null;
  }
}
