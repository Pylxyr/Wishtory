import type { Account, GameId, PoolKey } from '../backend/types.gen';
import { GAMES, INFO, type GameInfo } from '../domain/games';
import { isForward, isGamePage, isPage, type AppPage, type GamePage, type PageId } from '../domain/pages';
import { likelyServerZone } from '../domain/time';
import { navigate, type Move } from '../motion/navigate';
import { accounts } from './accounts.svelte';
import { prefs } from './prefs.svelte';
import { readStored, writeStored } from './storage';

const GAME_KEY = 'wishtory.game', PAGE_KEY = 'wishtory.page';

function savedGame(): GameId {
  const saved = readStored(GAME_KEY);
  return GAMES.find((g) => g === saved || INFO[g].key === saved) ?? 'genshin';
}
function savedPage(): PageId {
  const saved = readStored(PAGE_KEY);
  return isPage(saved) ? saved : saved === 'import' ? 'transfer' : 'overview'; // "import" was the old name
}

/** What History is narrowed down to. How it is sorted and which ranks it shows is a lasting choice, in `prefs`. */
export interface HistoryFilter { pool: PoolKey | null; query: string }

/** Where the person is: which game, page and account. Changing one plays a view transition. */
class Session {
  #game = $state<GameId>(savedGame());
  #page = $state<PageId>(savedPage());
  /**
   * Where the person is heading. A view transition makes its change a frame or more later, and a second click in
   * between has to be compared with the first one's goal, not with what is still on screen.
   */
  #goal = { game: this.#game, page: this.#page };
  /** Where each half of the app was left, so its button leads back there. */
  #lastGamePage: GamePage = isGamePage(this.#page) ? this.#page : 'overview';
  #lastAppPage: AppPage = isGamePage(this.#page) ? 'settings' : this.#page;
  #historyFilters = $state<Record<GameId, HistoryFilter>>({
    genshin: { pool: null, query: '' }, star_rail: { pool: null, query: '' }, zenless: { pool: null, query: '' }
  });

  get game(): GameId { return this.#game; }
  get page(): PageId { return this.#page; }
  /** The words and numbers of the open game. */
  get info(): GameInfo { return INFO[this.#game]; }

  /** The accounts saved for the open game, and the one being looked at; null when there is none yet. */
  gameAccounts = $derived(accounts.list.filter((a) => a.game === this.#game));
  account = $derived<Account | null>(this.gameAccounts.find((a) => a.uid === prefs.accountOf[this.#game]) ?? this.gameAccounts[0] ?? null);
  /** The hours ahead of UTC to count this game's banners in. */
  timezone = $derived(this.account?.timezone ?? likelyServerZone());

  /**
   * Names what a page is showing. A page is built anew for every game and account, so nothing it keeps in its own
   * variables, not even a number that is counting up, can carry over from one account to another.
   */
  view = $derived(isGamePage(this.#page) ? `${this.#page}|${this.#game}|${this.account?.uid ?? ''}` : this.#page);

  /** History's filters for the open game. Assign its fields directly; they last until the window closes. */
  get historyFilter(): HistoryFilter { return this.#historyFilters[this.#game]; }

  /** Opens a game on the page it was last looked at. Resolves when the page shows it. */
  openGame(game: GameId): Promise<void> { return this.#go(game === this.#goal.game ? 'back' : 'game', game, this.#lastGamePage); }

  /** Opens a page of the open game or of the app. Resolves when it is shown. */
  openPage(page: PageId): Promise<void> { return this.#go(isForward(this.#goal.page, page) ? 'forward' : 'back', this.#goal.game, page); }

  /** Opens the pages about Wishtory itself, at the one looked at last. */
  openApp(): Promise<void> { return this.openPage(this.#lastAppPage); }

  /** Switches the open game to another of its accounts, and remembers it for the next start. */
  pickAccount(uid: string): Promise<void> {
    if (uid === this.account?.uid) return Promise.resolve();
    return navigate('forward', () => { prefs.accountOf[this.#game] = uid; });
  }

  async #go(move: Move, game: GameId, page: PageId): Promise<void> {
    if (game === this.#goal.game && page === this.#goal.page) return;
    this.#goal = { game, page };
    if (isGamePage(page)) this.#lastGamePage = page; else this.#lastAppPage = page;
    writeStored(GAME_KEY, game);
    writeStored(PAGE_KEY, page);
    await navigate(move, () => { this.#game = game; this.#page = page; });
  }
}
export const session = new Session();
