import type * as T from './types.gen';

/** What the app does with the events of a running refresh. The last one is always `finished`, `failed` or `cancelled`. */
export interface RefreshChannel { onmessage: (event: T.RefreshEvent) => void }
export interface ImportChannel { onmessage: (event: T.ImportProgress) => void }

type Of = { game: T.GameId; uid: string };

/**
 * Every command of the Rust side: its arguments and its answer. The client and the mock are both checked against this
 * list, so a command that one of them forgets does not compile. `commands.test.ts` compares it with the Rust side, one
 * command to a line.
 */
export interface Commands {
  window_ready: { args: { background: string | null }; result: void };
  startup_error: { args: void; result: T.ApiError | null };
  get_copy_for_damaged_history: { args: void; result: T.SafetyCopy | null };
  replace_damaged_history: { args: { id: string }; result: void };
  game_meta: { args: void; result: T.GameMeta[] };

  list_accounts: { args: void; result: T.Account[] };
  set_account_nickname: { args: Of & { nickname: string }; result: void };
  delete_account: { args: Of; result: void };
  clear_all_history: { args: void; result: number };
  create_safety_copy: { args: void; result: T.SafetyCopy };
  list_safety_copies: { args: void; result: T.SafetyCopy[] };
  restore_safety_copy: { args: { id: string }; result: void };
  open_safety_folder: { args: void; result: void };
  get_upgrade_notice: { args: void; result: T.UpgradeNotice | null };
  dismiss_upgrade_notice: { args: void; result: void };

  get_pity: { args: Of; result: T.PoolPity[] };
  answer_gap: { args: Of & { from: string | null; to: string; missing: T.Missing | null }; result: void };
  get_pool_stars: { args: Of & { pool: T.PoolKey; rank: 4 | 5 }; result: T.PoolStars };
  get_history: { args: Of; result: T.HistoryTable };
  get_insights: { args: Of; result: T.Insights };
  plan_pulls: { args: Of & { pool: T.PoolKey; copies: number }; result: T.PullPlan };

  refresh_from_game: { args: { game: T.GameId; full: boolean; onEvent: RefreshChannel }; result: void };
  fetch_history: { args: { game: T.GameId; url: string; full: boolean; onEvent: RefreshChannel }; result: void };
  cancel_refresh: { args: void; result: void };

  discover_games: { args: void; result: T.GameInstall[] };
  get_game_locations: { args: void; result: T.GameLocations };
  set_game_locations: { args: { locations: string[] }; result: T.GameLocations };

  get_catalog: { args: void; result: T.GameCatalog };
  get_banners: { args: { game: T.GameId; timezone: number }; result: T.BannerList };
  get_catalog_status: { args: void; result: T.CatalogStatus };
  check_catalog: { args: { force: boolean }; result: T.CatalogCheck };
  get_catalog_review: { args: void; result: T.CatalogReview | null };
  get_impact_page: { args: Of & { offset: number; limit: number }; result: T.AffectedPull[] };
  apply_catalog: { args: { version: number; fingerprint: string }; result: T.ApplyResult };
  dismiss_catalog: { args: void; result: void };
  get_catalog_history: { args: void; result: T.CatalogHistoryEntry[] };
  set_catalog_auto_apply: { args: { enabled: boolean }; result: boolean };

  import_file: { args: void; result: T.ImportSummary | null };
  import_with_progress: { args: { onProgress: ImportChannel }; result: T.ImportSummary | null };
  cancel_import: { args: { id: number }; result: boolean };
  get_last_import: { args: void; result: T.LastImport | null };
  undo_import: { args: { id: string }; result: void };
  export_file: { args: { format: T.ExportFormat; game: T.GameId | null; uid: string | null }; result: T.ExportSummary | null };

  cloud_status: { args: void; result: T.CloudStatus };
  cloud_sign_in: { args: { passphrase: string }; result: T.CloudStatus };
  cloud_cancel: { args: void; result: void };
  cloud_set_passphrase: { args: { passphrase: string; startOver: boolean }; result: T.CloudStatus };
  cloud_sign_out: { args: { deleteBackups: boolean }; result: T.CloudStatus };
  cloud_set_auto_backup: { args: { enabled: boolean }; result: T.CloudStatus };
  cloud_backup_now: { args: void; result: T.CloudBackup };
  cloud_backup_if_due: { args: void; result: T.CloudBackup | null };
  cloud_list_backups: { args: void; result: T.CloudBackup[] };
  cloud_restore: { args: { id: string; passphrase: string | null }; result: T.ImportSummary };

  get_about: { args: void; result: T.AboutInfo };
  check_app_update: { args: void; result: T.AppUpdate };
  open_external: { args: { url: string }; result: void };
  set_logging_enabled: { args: { enabled: boolean }; result: void };
  get_logs: { args: void; result: T.LogEntry[] };
  clear_logs: { args: void; result: void };
}

export type Command = keyof Commands;
export type Args<C extends Command> = Commands[C]['args'];
export type Result<C extends Command> = Commands[C]['result'];
/** Something that answers every command: the Rust side, or the mock. */
export type Invoke = <C extends Command>(command: C, args: Args<C>) => Promise<Result<C>>;
