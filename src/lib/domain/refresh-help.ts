import type { ApiError, GameId } from '../backend/types.gen';
import { INFO } from './games';

/**
 * How a failed refresh is told: what went wrong, and what to do next. For everything that is known by its code these are
 * our own words, in those of the game that was refreshed, and short enough for one line each. The core's sentence is written
 * for any place and any game; it stands where there is nothing better.
 */
export function refreshFailure({ code, message }: ApiError, game: GameId): { title: string; text: string } {
  const { short, historyPage } = INFO[game], failed = `${short} could not be refreshed`;
  const open = `In ${short}, open ${historyPage}. Refresh once it loads.`;
  switch (code) {
    case 'auth_expired': return { title: `${failed}: the sign-in has ended`, text: open };
    case 'history_page_not_opened': return { title: `${failed}: open its history first`, text: open };
    case 'game_not_found': return { title: `${short} was not found on this PC`, text: 'Start it once, or add its folder in Settings, then refresh again.' };
    case 'network': return { title: `${failed}: its server did not answer`, text: 'Nothing is lost. Check your connection or VPN, then refresh.' };
    case 'rate_limited': return { title: `${failed}: its server asks for a pause`, text: 'Nothing is lost. Wait a few minutes, then refresh again.' };
    case 'invalid_url': return { title: `This is not a history link for ${short}`, text: 'The whole address starts with https:// and contains authkey=.' };
    default: return { title: failed, text: message };
  }
}
