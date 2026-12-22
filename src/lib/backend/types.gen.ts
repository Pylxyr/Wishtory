// The contract between the Rust core and the interface: every type a command takes or returns.
// Generated from the Rust types by `npm run types:gen`. Do not edit by hand: change the Rust type and run it again.
// CI runs `npm run types:check`, which fails when this file and the Rust types disagree.

export type GameId = "genshin" | "star_rail" | "zenless";
/** A pity counter. Every wish type of a game belongs to exactly one pool. */
export type PoolKey = "character" | "weapon" | "standard" | "chronicled" | "beginner" | "collab" | "collab_weapon" | "bangboo" | "rescreening" | "reverberation";
export type PullOutcome = "win" | "loss" | "guaranteed";
/** A Light Cone or W-Engine is a "weapon". */
export type ItemKind = "character" | "weapon" | "bangboo";

// ---- Accounts and pity ----
export interface Account { game: GameId; uid: string; nickname: string; timezone: number; pull_count: number }
export interface PoolInfo { key: PoolKey; label: string }
export interface GameMeta { game: GameId; pools: PoolInfo[] }

export interface FiveStar {
  /** Catalog id, "" when the item is not in the catalog. */
  item_id: string; name: string;
  /** Pulls it took, this one included. */
  pity: number; time: string;
  /** null when the pool has no featured item, or when nothing is known about what was featured. */
  outcome: PullOutcome | null;
}
export interface FourStar { item_id: string; name: string; pity: number; time: string; is_character: boolean }
export interface PoolPity {
  pool: PoolKey; label: string;
  /** Pulls since the last 5★. */
  pity: number; hard_pity: number; soft_pity: number | null;
  /** Pulls since the last 4★ or better. */
  four_pity: number;
  /** Positions (1-based) in the current run of `pity` pulls that gave a 4★. */
  current_fours: number[];
  /** Chance of a 5★ on pull 1, 2, … hard_pity of a run. Length is hard_pity and the last entry is 1. */
  rates: number[];
  guaranteed: boolean | null;
  /** Chance in percent that the next 5★ is the featured one when nothing is guaranteed; null for pools without one. */
  featured_odds: number | null;
  total: number; five_stars: number; four_stars: number;
  avg_five_pity: number | null; avg_four_pity: number | null;
  /** Pulls are missing from the saved history of this pool, so counts across the gap are left out of averages. */
  incomplete: boolean;
  /** Newest first: at most 50 and 20. `get_pool_stars` returns the rest. */
  recent_fives: FiveStar[]; recent_fours: FourStar[];
}
export interface PoolStars { fives: FiveStar[]; fours: FourStar[] }

// ---- History, as columns: one entry per pull at the same index of every array, newest first ----
/** `rank` is 5, 4 or 3 in every game (Zenless S, A and B). */
export interface HistoryItem { item_id: string; name: string; kind: ItemKind; rank: number }
export interface HistoryBanner { pool: PoolKey | null; pool_label: string; name: string | null }
export interface HistoryTable {
  /** Each distinct item and banner once; `item` and `banner` below are indexes into these. */
  items: HistoryItem[]; banners: HistoryBanner[];
  id: string[]; time: string[]; item: number[]; banner: number[];
  /** Pity at which a 4★ or 5★ landed; null for 3★. */
  pity: (number | null)[];
  outcome: (PullOutcome | null)[];
}

// ---- Insights ----
export interface Luck {
  /** Share (0 to 1) of players with the same number of pulls who would have fewer 5★ than this, by the published rates. */
  percentile: number;
  expected_fives: number;
}
export interface FeaturedRecord {
  /** The chance in percent the wins are measured against. */
  odds: number;
  wins: number; losses: number; guaranteed: number;
  streak: { kind: "win" | "loss"; length: number } | null;
  /** Every decided 5★, oldest first. */
  record: PullOutcome[];
}
export interface PoolInsight {
  pool: PoolKey; label: string; total: number; five_stars: number; hard_pity: number; soft_pity: number | null;
  /** Same meaning as in PoolPity. */
  rates: number[];
  /** How many 5★ landed on pull 1, 2, … hard_pity. */
  histogram: number[];
  avg_five_pity: number | null;
  /** Average pulls per 5★ by the published rates. */
  expected_pity: number;
  luck: Luck | null; featured: FeaturedRecord | null;
  earliest: FiveStar | null; latest: FiveStar | null;
}
export interface MonthCount { month: string; pulls: number; five_stars: number; four_stars: number }
export interface OwnedItem { item_id: string; name: string; kind: ItemKind; rank: number; count: number; first: string; last: string }
export interface Insights {
  total: number; five_stars: number; four_stars: number; first: string | null; last: string | null;
  /** Most pulls made on one server day. */
  busiest_day: { day: string; pulls: number } | null;
  pools: PoolInsight[];
  /** Every month from the first pull to the last, empty months included. */
  months: MonthCount[];
  /** Every 4★ and 5★ in the saved history, best rank first, then most copies. */
  collection: OwnedItem[];
}
export interface PullPlan {
  pool: PoolKey; copies: number;
  /** Where the plan starts from: the account's own counter. */
  pity: number; guaranteed: boolean;
  /** cdf[n] is the chance (0 to 1) of having all copies within n pulls; cdf[0] is 0 and the last entry is 1. */
  cdf: number[];
  /** False when the pool has no featured item: the plan is then about any 5★. */
  featured: boolean;
}

// ---- Refresh ----
export interface Highlight { item_id: string; name: string; kind: ItemKind; rank: number; time: string; pool: PoolKey | null; pity: number | null; outcome: PullOutcome | null }
export interface FetchSummary {
  game: GameId; uid: string; fetched: number; added: number; warning: string | null;
  /** The 5★ among the added pulls, oldest first. */
  highlights: Highlight[];
}
export interface RefreshProgress { pool_label: string; pool_index: number; pool_count: number; pulls: number }
export type RefreshEvent =
  | { kind: "progress"; message: string; progress: RefreshProgress | null }
  | { kind: "finished"; summary: FetchSummary }
  | { kind: "failed"; error: ApiError }
  | { kind: "cancelled" };

// ---- Game folders ----
export interface GameInstall { game: GameId; found: boolean; log_path: string | null; data_dir: string | null }
export interface DetectedPrefix { path: string; games: GameId[] }
export interface GameLocations { supported: boolean; locations: string[]; detected: DetectedPrefix[] }

// ---- Game catalog ----
export interface CatalogItem { game: string; id: string; name: string; aliases: string[]; rarity: number; kind: string; paimon_key: string | null }
export interface GameCatalog { catalog_version: number; generated_at: string; items: CatalogItem[] }
export interface BannerEntry { id: string; game: GameId; pool: PoolKey; name: string; gacha_ids: string[]; start: string; end: string; featured_5: string[]; featured_4: string[] }
export interface BannerList { banners_version: number; generated_at: string; banners: BannerEntry[] }
export type CheckStatus = "up_to_date" | "already_checking" | "not_ready" | "applied" | "needs_review";
export interface CatalogCheck { status: CheckStatus; message: string | null }
export type ChangeSeverity = "major" | "minor" | "info";
export type ChangeScope = "items" | "banners" | "rules";
export interface ChangeEntry { id: string; scope: ChangeScope; game: GameId; ids: string[]; summary: string; severity: ChangeSeverity; note: string | null }
export interface WaitingRelease { version: number; generated_at: string; major: number; minor: number; info: number; dismissed: boolean; affected_pulls: number; affected_accounts: number }
export interface CatalogComponents { catalog: number; banners: number; rules: number }
export interface CatalogStatus {
  version: number; components: CatalogComponents; generated_at: string;
  /** Unix seconds of the last check; null when never checked. */
  last_check: number | null; auto_apply: boolean; waiting: WaitingRelease | null;
}
export interface ShownItem { name: string; rarity: number }
export interface ImpactReason { text: string; change_ids: string[] }
export interface AffectedPull {
  game: GameId; uid: string; pull_id: string; time: string; item_id: string; name: string; rank: number;
  banner_before: string | null; banner_after: string | null; result_before: PullOutcome | null; result_after: PullOutcome | null;
  pity_before: number | null; pity_after: number | null; shown_before: ShownItem; shown_after: ShownItem; reasons: ImpactReason[];
}
export interface AccountImpact { game: GameId; uid: string; nickname: string; pulls: number; affected: number; listed: number }
export interface CatalogReview {
  version: number; current_version: number; generated_at: string; changes: ChangeEntry[]; fingerprint: string;
  accounts: AccountImpact[]; total_affected: number; not_listed: number; dismissed: boolean;
}
export interface ApplyResult { applied: boolean; stale: boolean }
export interface CatalogHistoryEntry { version: number; applied_at: number; automatic: boolean; affected_pulls: number; changes_total: number; changes: ChangeEntry[] }

// ---- Import, export, backup ----
export type ExportFormat = "uigf4" | "uigf3" | "srgf1" | "paimon";
export interface ImportSummary { format: string; accounts: number; added: number; skipped: number; warnings: string[] }
/**
 * `ready`: backups work. `expired`: Google ended the sign-in; the passphrase is kept, sign in again.
 * `passphrase_mismatch`: the newest backup does not open with the saved passphrase; nothing is uploaded until it is settled.
 */
export type CloudState = "signed_out" | "ready" | "expired" | "passphrase_mismatch";
export interface CloudStatus {
  available: boolean; state: CloudState; account: string | null; auto_backup: boolean;
  last_backup: string | null;
  /** Why the last automatic backup failed; null after a success. */
  last_error: string | null;
}
export interface CloudBackup {
  id: string; created: string; size: number;
  /** Name of the PC that made it, "" for backups made before devices were recorded. */
  device: string; this_device: boolean;
  /** Pulls inside; null when it was not recorded. */
  pulls: number | null;
}
/** A copy of the database the app made on its own before something that cannot be undone. */
export interface SafetyCopy { id: string; created: string; size: number; reason: "upgrade" | "clear" | "delete_account" | "restore" }

// ---- App ----
export interface Credit { name: string; role: string; url: string; license: string }
export interface CreditGroup { title: string; note: string; credits: Credit[] }
export interface AboutInfo {
  name: string; version: string; description: string; copyright: string; license: string; disclaimers: string[];
  repository: string; releases: string; issues: string; groups: CreditGroup[];
}
export interface AppUpdate { current: string; latest: string; available: boolean; url: string; prerelease: boolean; published_at: string }
export type LogLevel = "info" | "warn" | "error";
export interface LogEntry { seq: number; time: string; level: LogLevel; source: string; message: string }
export type ErrorCode = "game_not_found" | "history_page_not_opened" | "auth_expired" | "invalid_url" | "rate_limited" | "api" | "network" | "database" | "file" | "format" | "other";
export interface ApiError { code: ErrorCode; message: string }
