import type { Account, GameId, PoolKey } from '../backend/types.gen';
import type { CollectionChoice } from '../domain/collection';
import { GAMES, INFO, type GameInfo } from '../domain/games';
import { accountName } from '../domain/nickname';
import { isForward, isGamePage, isPage, type GamePage, type PageId } from '../domain/pages';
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

/** What History is narrowed down to; `tossed` leaves only the 5★ that were won or lost. Which ranks it shows is a lasting choice, in `prefs`. */
export interface HistoryFilter { pool: PoolKey | null; query: string; tossed: boolean }
const noFilter = (): HistoryFilter => ({ pool: null, query: '', tossed: false });

/** What Collection leaves out, and whom somebody has brought onto its stage, by account. How it is sorted is a lasting choice, in `prefs`. */
export interface CollectionFilter extends Omit<CollectionChoice, 'sort'> { onStage: Record<string, string> }
const wholeWall = (): CollectionFilter => ({ kind: 'all', rank: 'all', query: '', onStage: {} });

/** Where the person is: which game, page and account. Changing one plays a view transition. */
class Session {
  #game = $state<GameId>(savedGame());
  #page = $state<PageId>(savedPage());
  /**
   * Where the person is heading. A view transition makes its change a frame or more later, and a second click in
   * between has to be compared with the first one's goal, not with what is still on screen.
   */
  #goal = { game: this.#game, page: this.#page };
  /** The same for accounts: the one just picked in a game, until it is shown. */
  #picked: Partial<Record<GameId, string>> = {};
  /** Where the games were left, so that their buttons lead back there. */
  #lastGamePage: GamePage = isGamePage(this.#page) ? this.#page : 'overview';
  #visit = $state(0);
  #historyFilters = $state<Record<GameId, HistoryFilter>>({ genshin: noFilter(), star_rail: noFilter(), zenless: noFilter() });
  #collectionFilters = $state<Record<GameId, CollectionFilter>>({ genshin: wholeWall(), star_rail: wholeWall(), zenless: wholeWall() });

  get game(): GameId { return this.#game; }
  get page(): PageId { return this.#page; }
  /** The words and numbers of the open game. */
  get info(): GameInfo { return INFO[this.#game]; }

  /** The accounts saved for the open game, and the one being looked at; null when there is none yet. */
  gameAccounts = $derived(accounts.list.filter((a) => a.game === this.#game));
  account = $derived<Account | null>(this.accountIn(this.#game));
  /** What the open account is called on screen. Its UID does not belong on a page that people share pictures of. */
  accountName = $derived(this.account && accountName(this.account, this.gameAccounts));
  /** The hours ahead of UTC to count this game's banners in. */
  timezone = $derived(this.timezoneIn(this.#game));
  /** The account that a game shows when it is opened, and the hours its banners are counted in. */
  accountIn(game: GameId): Account | null {
    const own = accounts.list.filter((a) => a.game === game);
    return own.find((a) => a.uid === prefs.accountOf[game]) ?? own[0] ?? null;
  }
  timezoneIn(game: GameId): number { return this.accountIn(game)?.timezone ?? likelyServerZone(); }

  /**
   * Names what a page is showing. A page is built anew for every game and account, so nothing it keeps in its own
   * variables, not even a number that is counting up, can carry over from one account to another.
   */
  view = $derived(isGamePage(this.#page) ? `${this.#page}|${this.#game}|${this.account?.uid ?? ''}` : this.#page);

  /** Counts up whenever another page, game or account is opened, so coming back to a page is not the same visit. */
  get visit(): number { return this.#visit; }

  /** History's filters for the open game. Assign its fields directly; they last until the window closes. */
  get historyFilter(): HistoryFilter { return this.#historyFilters[this.#game]; }
  /** The same for Collection. */
  get collectionFilter(): CollectionFilter { return this.#collectionFilters[this.#game]; }

  /** Opens a game on the page it was last looked at. Resolves when the page shows it. */
  openGame(game: GameId): Promise<void> { return this.#go(game === this.#goal.game ? 'back' : 'game', game, this.#lastGamePage); }

  /** Opens a page of the open game or of the app. Resolves when it is shown. */
  openPage(page: PageId): Promise<void> { return this.#go(isForward(this.#goal.page, page) ? 'forward' : 'back', this.#goal.game, page); }

  /** Switches the game on screen to another of its accounts, and remembers it for the next start. */
  pickAccount(uid: string): Promise<void> {
    const game = this.#game; // whose accounts were offered; another one may already be on its way
    if (uid === (this.#picked[game] ?? this.account?.uid)) return Promise.resolve();
    this.#picked[game] = uid;
    return navigate(() => {
      prefs.accountOf[game] = uid; this.#visit++;
      if (this.#picked[game] === uid) delete this.#picked[game];
    });
  }

  async #go(move: Move, game: GameId, page: PageId): Promise<void> {
    if (game === this.#goal.game && page === this.#goal.page) return;
    this.#goal = { game, page };
    if (isGamePage(page)) this.#lastGamePage = page;
    writeStored(GAME_KEY, game);
    writeStored(PAGE_KEY, page);
    await navigate(() => { this.#game = game; this.#page = page; this.#visit++; }, move);
  }
}
export const session = new Session();
