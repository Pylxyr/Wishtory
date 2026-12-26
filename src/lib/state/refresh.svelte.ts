import { asError, backend } from '../backend/client';
import type { ApiError, FetchSummary, GameId, Highlight, RefreshEvent, RefreshProgress } from '../backend/types.gen';
import { plural } from '../domain/format';
import { INFO } from '../domain/games';
import { accounts } from './accounts.svelte';
import { library } from './library.svelte';
import { accountKey, prefs } from './prefs.svelte';
import { session } from './session.svelte';
import { toasts } from './toasts.svelte';

/** `game` is the one being refreshed, which need not be the one on screen. */
export type RefreshState =
  | { phase: 'idle' }
  | { phase: 'running'; game: GameId; message: string; progress: RefreshProgress | null; cancelling: boolean }
  | { phase: 'done'; game: GameId; summary: FetchSummary }
  | { phase: 'failed'; game: GameId; error: ApiError };

/** "Genshin: " in front of a message about another game than the one on screen. */
const named = (game: GameId) => (game === session.game ? '' : `${INFO[game].short}: `);

/** What a message about stopping a refresh is about. */
const STOP = 'stop-refresh';

/** Reading new pulls from the game. One refresh runs at a time. How it ended is said in passing; what has to be read or settled stands above the page. */
class Refresh {
  state = $state.raw<RefreshState>({ phase: 'idle' });
  /** The 5★ the last refresh added, oldest first, until `clearHighlights()`. The new history is loaded before they appear. */
  highlights = $state.raw<readonly Highlight[]>([]);
  running = $derived(this.state.phase === 'running');
  /** The game a history link is being asked for, or null while the box for it is closed. */
  linkGame = $state<GameId | null>(null);

  /**
   * Refreshes a game, the open one unless another is named. `full` downloads the whole history again; `link` is a history
   * link the person pasted. It carries a login key, so it is passed on and never kept.
   */
  async start({ game = session.game, full = false, link }: { game?: GameId; full?: boolean; link?: string } = {}): Promise<void> {
    if (this.running) return;
    this.highlights = [];
    this.state = { phase: 'running', game, message: 'Looking for the history page you opened in the game…', progress: null, cancelling: false };
    const onEvent = (event: RefreshEvent) => this.#take(game, event);
    try {
      if (link) await backend.fetchHistory(game, link, full, onEvent);
      else await backend.refreshFromGame(game, full, onEvent);
    } catch (e) { this.#end({ phase: 'failed', game, error: asError(e) }); }
  }
  /** However it ended: that it could not be stopped has nothing more to say. */
  #end(state: RefreshState) {
    this.state = state;
    toasts.settled(STOP);
  }

  /** Asks the running refresh to stop, which it does once the page it is reading has arrived. */
  async cancel(): Promise<void> {
    if (this.state.phase !== 'running' || this.state.cancelling) return;
    this.state = { ...this.state, cancelling: true };
    try { await backend.cancelRefresh(); } catch (e) {
      if (this.state.phase === 'running') this.state = { ...this.state, cancelling: false };
      toasts.error(e, { about: STOP });
    }
  }

  /** Asks for a history link of a game, the open one unless another is named. */
  openLink(game: GameId = session.game): void { this.linkGame = game; }
  closeLink(): void { this.linkGame = null; }

  /** Puts the result away. */
  dismiss(): void { if (!this.running) this.state = { phase: 'idle' }; }
  clearHighlights(): void { this.highlights = []; }

  #take(game: GameId, event: RefreshEvent) {
    if (this.state.phase !== 'running') return;
    switch (event.kind) {
      case 'progress': this.state = { ...this.state, message: event.message, progress: event.progress }; break;
      case 'finished': void this.#finish(game, event.summary); break;
      case 'failed': this.#end({ phase: 'failed', game, error: event.error }); break;
      case 'cancelled':
        this.#end({ phase: 'idle' });
        toasts.info(`${named(game)}Refresh stopped. Everything saved before is still there.`);
        break;
      default: event satisfies never;
    }
  }

  async #finish(game: GameId, summary: FetchSummary) {
    prefs.lastRefresh[accountKey(summary)] = Date.now();
    await accounts.load().catch(() => {}); // the account may be new, and only one that is listed can be picked
    prefs.accountOf[game] = summary.uid; // whoever is signed in to the game is who the person wants to see
    await library.reload(); // and says itself when the new figures cannot be read
    this.#end({ phase: 'done', game, summary });
    this.highlights = summary.highlights;
    if (summary.added) toasts.ok(`${named(game)}${plural(summary.added, 'new pull')} saved.`);
    else toasts.info(`${named(game)}No new pulls since the last refresh.`);
  }
}
export const refresh = new Refresh();
