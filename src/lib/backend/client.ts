import { Channel, convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import type { Args, Command, Invoke, Result } from './commands';
import type { ApiError, ExportFormat, GameId, Gap, ImportProgress, Missing, PoolKey, RefreshEvent } from './types.gen';

// In the app every call goes to a Rust command. In a plain browser started with VITE_MOCK=1 the mock answers instead;
// a normal build does not contain it.
const answer: Invoke = import.meta.env.VITE_MOCK === '1'
  ? async (command, args) => (await import('./mock')).invoke(command, args)
  : (command, args) => invoke(command, (args ?? undefined) as Record<string, unknown> | undefined);

/** Calls that take nothing are written without a second argument. */
const call = <C extends Command>(command: C, ...[args]: Args<C> extends void ? [] : [Args<C>]): Promise<Result<C>> =>
  answer(command, args as Args<C>);

type OnRefresh = (event: RefreshEvent) => void;
/** A Tauri channel in the app; in a browser the mock only needs the function. */
const channel = <T>(onmessage: (event: T) => void) => (isTauri() ? new Channel<T>(onmessage) : { onmessage });

/** One function per command of the Rust side. Each rejects with an `ApiError`; read a caught value through `asError`. */
export const backend = {
  /** Shows the window, which is hidden until then, filled with a colour ("#rrggbb") until the page is drawn. Only `shell/show-window` calls it. */
  windowReady: (background: string) => call('window_ready', { background }),
  /** Why Wishtory could not open its data, or null. Ask this first: every other call fails when it is set. */
  startupError: () => call('startup_error'),
  /** After a failed start: the safety copy that can take the place of a damaged history. null when something else is wrong, and when no copy helps. */
  getCopyForDamagedHistory: () => call('get_copy_for_damaged_history'),
  /** Puts that copy in its place; the damaged file is kept beside the copies. Then ask for `startupError` again. */
  replaceDamagedHistory: (id: string) => call('replace_damaged_history', { id }),
  gameMeta: () => call('game_meta'),

  listAccounts: () => call('list_accounts'),
  /** An empty nickname clears it. Refused over 40 characters and with invisible characters. */
  setAccountNickname: (game: GameId, uid: string, nickname: string) => call('set_account_nickname', { game, uid, nickname }),
  deleteAccount: (game: GameId, uid: string) => call('delete_account', { game, uid }),
  /** Answers how many pulls were deleted. */
  clearAllHistory: () => call('clear_all_history'),
  /** Keeps all accounts and nicknames on this PC. Manual copies stay through automatic rotation. */
  createSafetyCopy: () => call('create_safety_copy'),
  listSafetyCopies: () => call('list_safety_copies'),
  restoreSafetyCopy: (id: string) => call('restore_safety_copy', { id }),
  /** Shows the folder of the safety copies in the file manager. Every copy is a file named after its id. */
  openSafetyFolder: () => call('open_safety_folder'),
  /** What an upgrade did that the person has not put away yet, or null. The shell shows it; see `shell/UpgradeNotice`. */
  getUpgradeNotice: () => call('get_upgrade_notice'),
  dismissUpgradeNotice: () => call('dismiss_upgrade_notice'),

  // The next six belong to one account. Read them through `library`, which never mixes two accounts up.
  getPity: (game: GameId, uid: string) => call('get_pity', { game, uid }),
  /** What the person says about one of the `gaps` of `getPity`. It holds for every pool of the account; null takes it back. */
  answerGap: (game: GameId, uid: string, { from, to }: Pick<Gap, 'from' | 'to'>, missing: Missing | null) => call('answer_gap', { game, uid, from, to, missing }),
  getPoolStars: (game: GameId, uid: string, pool: PoolKey, rank: 4 | 5) => call('get_pool_stars', { game, uid, pool, rank }),
  getHistory: (game: GameId, uid: string) => call('get_history', { game, uid }),
  getInsights: (game: GameId, uid: string) => call('get_insights', { game, uid }),
  planPulls: (game: GameId, uid: string, pool: PoolKey, copies: number) => call('plan_pulls', { game, uid, pool, copies }),

  // Use the `refresh` store rather than these three: it keeps a second click from starting a second refresh.
  refreshFromGame: (game: GameId, full: boolean, onEvent: OnRefresh) => call('refresh_from_game', { game, full, onEvent: channel(onEvent) }),
  /** `url` carries a login key: never log it, show it or keep it. */
  fetchHistory: (game: GameId, url: string, full: boolean, onEvent: OnRefresh) => call('fetch_history', { game, url, full, onEvent: channel(onEvent) }),
  cancelRefresh: () => call('cancel_refresh'),

  discoverGames: () => call('discover_games'),
  getGameLocations: () => call('get_game_locations'),
  setGameLocations: (locations: string[]) => call('set_game_locations', { locations }),

  getCatalog: () => call('get_catalog'),
  /** The banners of one game, with the moments they open and close for a server `timezone` hours ahead of UTC. Read them through `catalog`. */
  getBanners: (game: GameId, timezone: number) => call('get_banners', { game, timezone }),
  getCatalogStatus: () => call('get_catalog_status'),
  /** Without `force` the core asks the network at most once a day. */
  checkCatalog: (force: boolean) => call('check_catalog', { force }),
  getCatalogReview: () => call('get_catalog_review'),
  getImpactPage: (game: GameId, uid: string, offset: number, limit: number) => call('get_impact_page', { game, uid, offset, limit }),
  applyCatalog: (version: number, fingerprint: string) => call('apply_catalog', { version, fingerprint }),
  dismissCatalog: () => call('dismiss_catalog'),
  getCatalogHistory: () => call('get_catalog_history'),
  setCatalogAutoApply: (enabled: boolean) => call('set_catalog_auto_apply', { enabled }),

  /** null on dismissal or cancellation. Ignore any progress still in transit after the command returns. */
  importFile: async (onProgress?: (event: ImportProgress) => void) => {
    if (!onProgress) return call('import_file');
    let active = true;
    const progress = channel<ImportProgress>(event => { if (active) onProgress(event); });
    try {
      return await call('import_with_progress', { onProgress: progress });
    } finally {
      active = false;
    }
  },
  /** Only a reading event can be cancelled. Always wait for importFile to settle before retrying. */
  cancelImport: (id: ImportProgress['id']) => call('cancel_import', { id }),
  /** The last import, also one of a cloud backup, for as long as nothing else has been saved; null then. */
  getLastImport: () => call('get_last_import'),
  /** `id` is the `safety_copy_id` of the last import. The history with the import in it becomes a safety copy itself. */
  undoImport: (id: string) => call('undo_import', { id }),
  /** Opens the file dialog. null when it was closed without saving. Without an account every account is exported. */
  exportFile: (format: ExportFormat, game: GameId | null = null, uid: string | null = null) => call('export_file', { format, game, uid }),

  cloudStatus: () => call('cloud_status'),
  cloudSignIn: (passphrase: string) => call('cloud_sign_in', { passphrase }),
  /** Stops what the cloud backup is doing: a sign-in that waits for the browser, a backup, a restore. */
  cloudCancel: () => call('cloud_cancel'),
  /**
   * `startOver` keeps the old backups and begins a new set with this passphrase. In the state `passphrase_undecided` it takes the
   * passphrase that was typed at sign-in, and an empty one without it keeps the saved one.
   */
  cloudSetPassphrase: (passphrase: string, startOver: boolean) => call('cloud_set_passphrase', { passphrase, startOver }),
  cloudSignOut: (deleteBackups: boolean) => call('cloud_sign_out', { deleteBackups }),
  cloudSetAutoBackup: (enabled: boolean) => call('cloud_set_auto_backup', { enabled }),
  cloudBackupNow: () => call('cloud_backup_now'),
  cloudBackupIfDue: () => call('cloud_backup_if_due'),
  cloudListBackups: () => call('cloud_list_backups'),
  /** `passphrase` is only needed for a backup made with another one than the saved. */
  cloudRestore: (id: string, passphrase: string | null = null) => call('cloud_restore', { id, passphrase }),

  getAbout: () => call('get_about'),
  checkAppUpdate: () => call('check_app_update'),
  /** Opens a web address in the person's own browser. */
  openExternal: (url: string) => call('open_external', { url }),
  setLoggingEnabled: (enabled: boolean) => call('set_logging_enabled', { enabled }),
  getLogs: () => call('get_logs'),
  clearLogs: () => call('clear_logs')
};

/** Any caught value as an `ApiError`, so there is always a `code` to branch on and a `message` to show. */
export function asError(e: unknown): ApiError {
  if (e && typeof e === 'object' && 'code' in e && 'message' in e) return e as ApiError;
  return { code: 'other', message: typeof e === 'string' && e ? e : e instanceof Error && e.message ? e.message : 'Something went wrong. Try again.' };
}

/** The app's own address for pictures, "art://localhost/" on Linux and "http://art.localhost/" on Windows. In a browser null, or the one the checks give. */
const artBase = isTauri() ? convertFileSrc('', 'art')
  : import.meta.env.VITE_MOCK === '1' ? (globalThis as { __wishtoryPictures?: string }).__wishtoryPictures ?? null : null;

/**
 * A picture's address as the page should load it: through the disk cache behind the `art` scheme in the app, unchanged
 * in a browser. "https://enka.network/ui/x.png" becomes "art://localhost/enka.network/ui/x.png".
 */
export const artSrc = (url: string): string => (artBase && url.startsWith('https://') ? artBase + url.slice('https://'.length) : url);
