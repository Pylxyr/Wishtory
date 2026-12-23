// The contract between the Rust core and the interface: every type a command takes or returns.
// Generated from the Rust types by `npm run types:gen`. Do not edit by hand: change the Rust type and run it again.
// CI runs `npm run types:check`, which fails when this file and the Rust types disagree.

// ---- Names ----

/** The interface knows a game as `genshin`, `star_rail` or `zenless`; files, the database and `HoYoverse` use the code names [`Game::as_str`] returns. */
export type GameId = "genshin" | "star_rail" | "zenless";

/** A pity counter. Every wish type of a game belongs to exactly one pool. */
export type PoolKey = "character" | "weapon" | "standard" | "chronicled" | "beginner" | "collab" | "collab_weapon" | "bangboo" | "rescreening" | "reverberation";

export type PullOutcome = "win" | "loss" | "guaranteed";

/** A Light Cone or W-Engine is a "weapon". */
export type ItemKind = "character" | "weapon" | "bangboo";

// ---- Accounts and pity ----

export type Account = {
  game: GameId,
  uid: string,
  nickname: string,
  /** The server's clock, in hours from UTC. */
  timezone: number,
  pull_count: number,
};

export type PoolInfo = {
  key: PoolKey,
  label: string,
};

/** The pools of a game in display order, so the interface keeps no list of its own. */
export type GameMeta = {
  game: GameId,
  pools: Array<PoolInfo>,
};

export type FiveStar = {
  /** Catalog id, "" when the item is not in the catalog. */
  item_id: string,
  name: string,
  /** Pulls it took, this one included. */
  pity: number,
  time: string,
  /** null when the pool has no featured item, or when the history cannot tell a win from a guaranteed one. */
  outcome: PullOutcome | null,
};

export type FourStar = {
  item_id: string,
  name: string,
  pity: number,
  time: string,
  is_character: boolean,
};

export type PoolPity = {
  pool: PoolKey,
  label: string,
  /** Pulls since the last 5★. */
  pity: number,
  hard_pity: number,
  soft_pity: number | null,
  /** Pulls since the last 4★. A 5★ does not reset it. */
  four_pity: number,
  /** Positions (1-based) in the current run of `pity` pulls that gave a 4★. */
  current_fours: Array<number>,
  /** Chance of a 5★ on pull 1, 2, … `hard_pity` of a run. Length is `hard_pity` and the last entry is 1. */
  rates: Array<number>,
  guaranteed: boolean | null,
  /** Chance in percent that the next 5★ is the featured one when nothing is guaranteed; null for pools without one. */
  featured_odds: number | null,
  total: number,
  five_stars: number,
  four_stars: number,
  /** Average over the runs that are saved from their first pull to their last; null when there is none. */
  avg_five_pity: number | null,
  avg_four_pity: number | null,
  /** Pulls are missing from the saved history of this pool, so counts across the gap are left out of averages. */
  incomplete: boolean,
  /** Newest first: at most 50 and 20. `get_pool_stars` returns the rest. */
  recent_fives: Array<FiveStar>,
  recent_fours: Array<FourStar>,
};

export type PoolStars = {
  fives: Array<FiveStar>,
  fours: Array<FourStar>,
};

// ---- History ----

/** `rank` is 5, 4 or 3 in every game (Zenless S, A and B). */
export type HistoryItem = {
  item_id: string,
  name: string,
  kind: ItemKind,
  rank: number,
};

export type HistoryBanner = {
  pool: PoolKey | null,
  pool_label: string,
  name: string | null,
};

/** The history as columns: one entry per pull at the same index of every array, newest first. */
export type HistoryTable = {
  /** Each distinct item and banner once; `item` and `banner` below are indexes into these. */
  items: Array<HistoryItem>,
  banners: Array<HistoryBanner>,
  id: Array<string>,
  time: Array<string>,
  item: Array<number>,
  banner: Array<number>,
  /** Pity at which a 4★ or 5★ landed; null for 3★. */
  pity: Array<number | null>,
  outcome: Array<PullOutcome | null>,
};

// ---- Insights ----

/** How a history compares with everyone else's by the published chances. */
export type Luck = {
  /** Share (0 to 1) of players with the same number of pulls who would have fewer 5★ than this, by the published rates. */
  percentile: number,
  expected_fives: number,
};

export type FeaturedRecord = {
  /** The chance in percent the wins are measured against. */
  odds: number,
  wins: number,
  losses: number,
  guaranteed: number,
  streak: { kind: "win" | "loss", length: number, } | null,
  /** Every decided 5★, oldest first. */
  record: Array<PullOutcome>,
};

export type PoolInsight = {
  pool: PoolKey,
  label: string,
  total: number,
  five_stars: number,
  hard_pity: number,
  soft_pity: number | null,
  /** Same meaning as in `PoolPity`. */
  rates: Array<number>,
  /** How many 5★ landed on pull 1, 2, … `hard_pity`. Only runs saved from their first pull to their last count. */
  histogram: Array<number>,
  avg_five_pity: number | null,
  /** Average pulls per 5★ by the published rates. */
  expected_pity: number,
  luck: Luck | null,
  featured: FeaturedRecord | null,
  earliest: FiveStar | null,
  latest: FiveStar | null,
};

export type MonthCount = {
  /** Like `2026-12`. */
  month: string,
  pulls: number,
  five_stars: number,
  four_stars: number,
};

export type OwnedItem = {
  item_id: string,
  name: string,
  kind: ItemKind,
  rank: number,
  count: number,
  first: string,
  last: string,
};

export type Insights = {
  total: number,
  five_stars: number,
  four_stars: number,
  first: string | null,
  last: string | null,
  /** Most pulls made on one server day. */
  busiest_day: { day: string, pulls: number, } | null,
  pools: Array<PoolInsight>,
  /** Every month from the first pull to the last, empty months included. */
  months: Array<MonthCount>,
  /** Every 4★ and 5★ in the saved history, best rank first, then most copies. */
  collection: Array<OwnedItem>,
};

export type PullPlan = {
  pool: PoolKey,
  copies: number,
  /** Where the plan starts from: the account's own counter. */
  pity: number,
  guaranteed: boolean,
  /** `cdf[n]` is the chance (0 to 1) of having all copies within n pulls; `cdf[0]` is 0 and the last entry is 1. */
  cdf: Array<number>,
  /** False when the pool has no featured item: the plan is then about any 5★. */
  featured: boolean,
};

// ---- Refresh ----

/** A 5★ that a refresh found. */
export type Highlight = {
  item_id: string,
  name: string,
  kind: ItemKind,
  rank: number,
  time: string,
  pool: PoolKey | null,
  pity: number | null,
  outcome: PullOutcome | null,
};

/** What a finished refresh did. */
export type FetchSummary = {
  game: GameId,
  uid: string,
  fetched: number,
  added: number,
  /** Present when something is missing; the saved part is still usable. */
  warning: string | null,
  /** The 5★ among the added pulls, oldest first. */
  highlights: Array<Highlight>,
};

/** Which wish a refresh is reading. */
export type RefreshProgress = {
  pool_label: string,
  /** Counted from 0. */
  pool_index: number,
  pool_count: number,
  /** Pulls read so far, in all pools together. */
  pulls: number,
};

/** What a refresh reports while it runs. The last event is always `Finished`, `Failed` or `Cancelled`. */
export type RefreshEvent = {
  "kind": "progress",
  message: string,
  progress: RefreshProgress | null,
} | {
  "kind": "finished",
  summary: FetchSummary,
} | {
  "kind": "failed",
  error: ApiError,
} | {
  "kind": "cancelled"
};

// ---- Game folders ----

export type GameInstall = {
  game: GameId,
  found: boolean,
  log_path: string | null,
  data_dir: string | null,
};

/** A Wine or Proton prefix that Wishtory found (Linux), and which games have written a log in it. */
export type DetectedPrefix = {
  path: string,
  games: Array<GameId>,
};

/** What the Settings page shows about where games are searched for. `supported` is false on Windows, where the game's log is always in the user's profile and nothing needs configuring. */
export type GameLocations = {
  supported: boolean,
  locations: Array<string>,
  detected: Array<DetectedPrefix>,
};

// ---- Game catalog ----

/** `game` is the feed's own code, as in the item's picture paths. */
export type CatalogItem = {
  game: string,
  id: string,
  name: string,
  aliases: Array<string>,
  rarity: number,
  kind: string,
  paimon_key: string | null,
};

export type GameCatalog = {
  catalog_version: number,
  generated_at: string,
  items: Array<CatalogItem>,
};

/** `start` and `end` are inclusive, on the server's clock, like `2026-12-22 09:36:00`. */
export type BannerEntry = {
  id: string,
  game: GameId,
  pool: PoolKey,
  name: string,
  gacha_ids: Array<string>,
  start: string,
  end: string,
  featured_5: Array<string>,
  featured_4: Array<string>,
};

export type BannerList = {
  banners_version: number,
  generated_at: string,
  banners: Array<BannerEntry>,
};

export type CheckStatus = "up_to_date" | "already_checking" | "not_ready" | "applied" | "needs_review";

export type CatalogCheck = {
  status: CheckStatus,
  /** Set for `NotReady`: which part is not published yet. */
  message: string | null,
};

/** How much a change can matter for saved pulls, by the fixed rules of `scripts/changelog.mjs`. Ordered from most to least important. */
export type ChangeSeverity = "major" | "minor" | "info";

export type ChangeScope = "items" | "banners" | "rules";

/** One line of a release's change log. */
export type ChangeEntry = {
  id: string,
  scope: ChangeScope,
  game: GameId,
  ids: Array<string>,
  summary: string,
  severity: ChangeSeverity,
  note: string | null,
};

/** A release that is downloaded and verified but not applied. */
export type WaitingRelease = {
  version: number,
  generated_at: string,
  major: number,
  minor: number,
  info: number,
  /** "Not now" was chosen: no start-up notice, but the Settings badge stays. */
  dismissed: boolean,
  affected_pulls: number,
  affected_accounts: number,
};

/** The exact feed versions that make up one catalog release. */
export type CatalogComponents = {
  catalog: number,
  banners: number,
  rules: number,
};

export type CatalogStatus = {
  /** The one catalog version. */
  version: number,
  components: CatalogComponents,
  generated_at: string,
  /** Unix seconds of the last check; null when never checked. */
  last_check: number | null,
  auto_apply: boolean,
  waiting: WaitingRelease | null,
};

/** What is shown for an item. */
export type ShownItem = {
  name: string,
  rarity: number,
};

export type ImpactReason = {
  /** Plain language, for the review page. */
  text: string,
  /** The change log entries behind it. */
  change_ids: Array<string>,
};

/** One saved pull that the release would read differently. */
export type AffectedPull = {
  game: GameId,
  uid: string,
  pull_id: string,
  time: string,
  item_id: string,
  name: string,
  rank: number,
  banner_before: string | null,
  banner_after: string | null,
  result_before: PullOutcome | null,
  result_after: PullOutcome | null,
  pity_before: number | null,
  pity_after: number | null,
  shown_before: ShownItem,
  shown_after: ShownItem,
  reasons: Array<ImpactReason>,
};

export type AccountImpact = {
  game: GameId,
  uid: string,
  nickname: string,
  pulls: number,
  affected: number,
  /** How many of the affected pulls are kept in `Impact::pulls`. */
  listed: number,
};

export type CatalogReview = {
  version: number,
  current_version: number,
  generated_at: string,
  /** Major first. */
  changes: Array<ChangeEntry>,
  /** Pass it back to `apply_catalog`: it says which analysis the person looked at. */
  fingerprint: string,
  accounts: Array<AccountImpact>,
  total_affected: number,
  not_listed: number,
  dismissed: boolean,
};

export type ApplyResult = {
  applied: boolean,
  /** The saved pulls or the waiting release changed since the review; nothing was applied and a fresh review is ready. */
  stale: boolean,
};

/** A release that was applied. `applied_at` is in Unix seconds. */
export type CatalogHistoryEntry = {
  version: number,
  applied_at: number,
  automatic: boolean,
  affected_pulls: number,
  changes_total: number,
  changes: Array<ChangeEntry>,
};

// ---- Import, export, backup ----

/** What an export is written as. */
export type ExportFormat = "uigf4" | "uigf3" | "srgf1" | "paimon";

export type ImportSummary = {
  format: string,
  /** Accounts of the file that had at least one usable pull. */
  accounts: number,
  added: number,
  skipped: number,
  /** What the person should know about pulls that were left out or could not be read in full. */
  warnings: Array<string>,
};

/** `ready`: backups work. `expired`: Google ended the sign-in; the passphrase is kept, sign in again. `passphrase_mismatch`: the newest backup does not open with the saved passphrase; nothing is uploaded until it is settled. `passphrase_undecided`: at sign-in another passphrase was typed than the one saved on this PC, and no backup could tell which is right; nothing is uploaded until the person chooses. `cloud_set_passphrase` with an empty passphrase keeps the saved one, with `start_over` it takes the new one. */
export type CloudState = "signed_out" | "ready" | "expired" | "passphrase_mismatch" | "passphrase_undecided";

/** `account` is the address of the Google account, or null when signed out. */
export type CloudStatus = {
  /** False in builds made without a Google client ID. */
  available: boolean,
  state: CloudState,
  account: string | null,
  auto_backup: boolean,
  /** When everything was last known to be backed up, RFC 3339. */
  last_backup: string | null,
  /** Why the last automatic backup failed; null after a success. */
  last_error: string | null,
};

/** One backup in Drive, as the interface shows it. */
export type CloudBackup = {
  id: string,
  /** When Drive stored it, RFC 3339. */
  created: string,
  size: number,
  /** The name of the PC that made it; empty for backups that do not say. */
  device: string,
  this_device: boolean,
  /** Pulls inside; null when it does not say. */
  pulls: number | null,
};

/** A copy of the database the app made on its own before something that cannot be undone. */
export type SafetyCopy = {
  id: string,
  /** UTC, like `2026-12-22T09:36:00Z`. */
  created: string,
  size: number,
  reason: "upgrade" | "clear" | "delete_account" | "restore",
};

/** What an upgrade did that the person should know. Kept until it is dismissed. Bringing the copy back upgrades it again, with the same result. Only the file itself still holds the rows as they were, for an older Wishtory or another tool to read. */
export type UpgradeNotice = {
  /** Pulls that were there twice, from a Paimon.moe file and from the game, and are now there once. */
  pulls_saved_twice: number,
  /** The history as it was before. Its file is this id with `.db`, in the folder of the safety copies. */
  safety_copy_id: string,
};

// ---- App ----

export type Credit = {
  name: string,
  role: string,
  url: string,
  /** Licence of software and fonts; empty for data sources and references. */
  license: string,
};

export type CreditGroup = {
  title: string,
  note: string,
  credits: Array<Credit>,
};

export type AboutInfo = {
  name: string,
  version: string,
  description: string,
  copyright: string,
  license: string,
  disclaimers: Array<string>,
  repository: string,
  releases: string,
  issues: string,
  groups: Array<CreditGroup>,
};

export type AppUpdate = {
  current: string,
  latest: string,
  available: boolean,
  /** The release page to open. Only ever a release page of this project. */
  url: string,
  prerelease: boolean,
  published_at: string,
};

export type LogLevel = "info" | "warn" | "error";

export type LogEntry = {
  seq: number,
  time: string,
  level: LogLevel,
  source: string,
  message: string,
};

/** What went wrong, as a code the interface can act on, so it never has to read the message. */
export type ErrorCode = "game_not_found" | "history_page_not_opened" | "auth_expired" | "invalid_url" | "rate_limited" | "api" | "network" | "database" | "file" | "format" | "other";

/** Returned to the interface by every call that can fail. `message` is already written for the person. */
export type ApiError = {
  code: ErrorCode,
  message: string,
};
