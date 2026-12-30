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
  /** It took at least so many: the run began before the first saved pull, or pulls of it are missing. */
  at_least: boolean,
  time: string,
  /** null when the pool has no featured item, when the history cannot tell a win from a guaranteed one, and when the item is unknown or does not belong on its banner. */
  outcome: PullOutcome | null,
};

export type FourStar = {
  item_id: string,
  name: string,
  pity: number,
  /** As for a 5★. */
  at_least: boolean,
  time: string,
  is_character: boolean,
};

/** What is missing in a time. */
export type Missing = "nothing" | "something";

/** A time that no source of the history covers. The app asks the person once whether pulls are missing in it, and `answer_gap` takes the answer, which holds for every pool of the account. */
export type Gap = {
  /** First second, server time. null: everything before `to`, from the first day of the account on. */
  from: string | null,
  /** Last second, server time. */
  to: string,
  /** What the person has said. null: nothing yet. With `nothing` the counters run across this time; when a pull from it turns up later, or the saved pulls show that some are missing, it is not believed any more. */
  missing: Missing | null,
};

/** The counter of one pool. A Departure Warp that is over has none. Its times are on the clock of the account's server, like those of the pulls. The banners of `get_banners` are in UTC, so whoever compares the two needs the time zone of the account. */
export type PoolPity = {
  pool: PoolKey,
  label: string,
  /** Pulls since the last 5★, or since the last place where pulls are missing. */
  pity: number,
  /** The counter may be higher than `pity`: the history begins in the middle of this run, or pulls of it are missing. Also true for a pool without saved pulls, unless the history is complete from the account's first day. */
  at_least: boolean,
  hard_pity: number,
  soft_pity: number | null,
  /** Pulls since the last 4★. A 5★ does not reset it. It can be 10 and more, because a 5★ on the tenth pull pushes the 4★ back: then the next pull that is no 5★ is one, and "of 10" would be wrong. */
  four_pity: number,
  four_at_least: boolean,
  /** Positions (1-based) in the current run of `pity` pulls that gave a 4★. */
  current_fours: Array<number>,
  /** Chance of a 5★ on pull 1, 2, … `hard_pity` of a run. Length is `hard_pity` and the last entry is 1. */
  rates: Array<number>,
  /** Whether the next 5★ is certain to be a featured one. null when the saved pulls do not prove it either way, and for a pool without a featured item (`featured_odds` is null as well then). */
  guaranteed: boolean | null,
  /** Chance in percent that the next 5★ is a featured one when nothing is guaranteed; null for pools without one. Genshin raises its 55% after several lost ones in a row (Capturing Radiance) but does not say by how much, so the 55% are used throughout. The Chronicled Wish has no value here: which items a person set their path to is not in the history, so any 5★ counts there. */
  featured_odds: number | null,
  total: number,
  five_stars: number,
  four_stars: number,
  /** How many pulls a 5★ takes this person on average: the average of the runs that are saved from their first pull to their last. As long as there is none, how many the open run will take on average by the published chances, so 50 pulls without a 5★ give 76. Runs on both sides of a gap count by the length of their part. null when the place of no pull in its run is known. */
  avg_five_pity: number | null,
  /** How many runs that average is made of; with 0 it is the outlook for the open one. */
  avg_five_runs: number,
  /** Over whole runs only, from the tenth pull on that is known to be in its place. */
  avg_four_pity: number | null,
  /** Pulls may be missing between the saved pulls of this pool, or after the last. Runs across such a place are left out of averages, and `guaranteed` is null until a later 5★ settles it. */
  incomplete: boolean,
  /** Up to this moment (server time) every pull of this pool is known, except for the gaps that `incomplete` names. Older than that of another pool when this one could not be read, so its counters say how things stood then. null when no source has ever had a whole list of it. */
  complete_to: string | null,
  /** The times in which pulls of this pool may be missing and nobody but the person knows it, and those they have already spoken about, oldest first. Times are left out in which the saved pulls themselves show that some are missing. When `at_least` is true, what `pity` depends on is the newest one that is not answered with `nothing`; none when `incomplete` explains it, because they show a newer place. */
  gaps: Array<Gap>,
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
  /** False while neither a source nor the game catalog knows how rare it is; `rank` is 3 until then, and the pull can be anything. */
  rank_is_known: boolean,
};

export type HistoryBanner = {
  pool: PoolKey | null,
  pool_label: string,
  name: string | null,
};

/** A place where pulls of a pool are missing for certain. Nobody has to be asked: the saved ones cannot have followed each other, a second has only some of its ten, or the game listed a record that could not be read. None of these places is in `PoolPity.gaps`, and none is where a counter begins again although nothing is missing. */
export type HistoryHole = {
  pool: PoolKey,
  /** Like `pool_label` of a banner. */
  pool_label: string,
  /** The missing pulls were made between these two moments, both included, server time. Both are the same when it was in that second. null: no saved pull of the pool is on that side, so any time before `to` or after `from`. */
  from: string | null,
  to: string | null,
  /** Position of the pull that the line about them stands above in a list, newest first. It is the number of all pulls when the line comes after the last one. */
  before: number,
  /** The saved pulls alone do not show it: it follows only with what the person said about another time (`PoolPity.gaps`). */
  rests_on_an_answer: boolean,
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
  /** The positions in `pity` that say "at least": the run began before the first saved pull, or pulls of it are missing. There are only a few of these, in rising order. */
  pity_at_least: Array<number>,
  outcome: Array<PullOutcome | null>,
  /** The positions of the pulls that may be another one of their second once more, in rising order. Of these ten-pulls no source has all ten, so nobody can tell. They are in no number, and `pity` and `outcome` say nothing for them. */
  maybe_twice: Array<number>,
  /** Where pulls are missing for certain, newest first, so `before` is in rising order. */
  holes: Array<HistoryHole>,
  /** The pools whose first saved pull may not have been the first one made. Where `PoolPity.gaps` has the time before it, the question about that says so already. */
  starts_late: Array<PoolKey>,
};

// ---- Insights ----

/** How a history compares with everyone else's by the published chances. It is measured on the longest part of the history in which no pull is missing and which begins right after a 5★, or with the account. Before that nobody knows how far the counter was, and counting those pulls from 0 would call everyone lucky. */
export type Luck = {
  /** Share (0 to 1) of players who have fewer 5★ after as many pulls, plus half of those who have exactly as many, by the published rates. 0.5 is average. */
  percentile: number,
  /** The average number of 5★ in `pulls` pulls. */
  expected_fives: number,
  /** The pulls and the 5★ this was measured on. */
  pulls: number,
  fives: number,
};

export type FeaturedRecord = {
  /** The chance in percent the wins are measured against. */
  odds: number,
  wins: number,
  losses: number,
  guaranteed: number,
  /** Lost ones that count nowhere above, because nobody knows whether they were owed: they could only be lost ones or nothing, and would make every record look worse than it is. The first 5★ of most histories is one. */
  left_out: number,
  /** The last ones that are known to have followed each other, one that was left out included. */
  streak: { kind: "win" | "loss", length: number, } | null,
  /** Every 5★ that is counted above, oldest first. */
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
  /** Same meaning as in `PoolPity`, and to be compared with `expected_pity`. */
  avg_five_pity: number | null,
  avg_five_runs: number,
  /** Average pulls per 5★ by the published rates. */
  expected_pity: number,
  /** null with fewer than 50 pulls it can be measured on. */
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
  /** Every pool with a guarantee that is open now or has pulls. Genshin's Beginners' Wish has none, and so no rate to compare with. `total` counts its pulls all the same, so show them as a part of their own. */
  pools: Array<PoolInsight>,
  /** Every month from the first pull to the last, empty months included. */
  months: Array<MonthCount>,
  /** Every 4★ and 5★ in the saved history, best rank first, then most copies. */
  collection: Array<OwnedItem>,
};

/** How many pulls it takes to have some copies of one featured 5★ the person has in mind, or any 5★ where the pool has no featured one (the Chronicled Wish too, whose chosen path is not in the history). On Genshin's weapon wish the plan assumes that this weapon is chosen on the Epitomized Path, as it works since version 5.0: the first 5★ is the chosen one in 37.5% of cases (50% with a guarantee carried over from an earlier banner), and the 5★ after another one is certain to be. A Fate Point that was already collected on this banner is not in the history, so none is assumed; with one, the next 5★ is certain. On Zenless' Rescreening and Reverberation channels the first S-Rank of every period is the one the person picked. So a plan for one copy is about that one as long as none came in this period, and a plan for more is about any S-Rank. */
export type PullPlan = {
  pool: PoolKey,
  copies: number,
  /** The most copies this pool can be planned for: 7, or 1 for Star Rail's Departure Warp. More is an error. */
  most_copies: number,
  /** Where the plan starts from: the same counter as in `PoolPity`. */
  pity: number,
  /** The counter may be higher than `pity`. Every chance in `cdf` is then at least so high, and the last entry is the most pulls it can take. */
  at_least: boolean,
  /** Pulls are missing in the open run: `pity` counts from there on. */
  incomplete: boolean,
  /** null when it is not known; the plan then counts on none, which makes its chances the least there are. Also null for a pool without a featured item. */
  guaranteed: boolean | null,
  /** `cdf[n]` is the chance (0 to 1) of having all copies within n pulls; `cdf[0]` is 0 and the last entry is 1. */
  cdf: Array<number>,
  /** False when the pool has no featured item: the plan is then about any 5★. That is so on the Standard, Stellar, Chronicled, Departure, Bangboo, Rescreening and Reverberation pools. */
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
  /** It took at least `pity` pulls, as in `FiveStar`. */
  at_least: boolean,
  outcome: PullOutcome | null,
};

/** What a finished refresh did. */
export type FetchSummary = {
  game: GameId,
  uid: string,
  fetched: number,
  added: number,
  /** Rows that were removed because they repeated a pull. They came from a file, and the game's own complete history showed that they are none of their own. */
  repeats_removed: number,
  /** Present when something is missing; the saved part is still usable. */
  warning: string | null,
  /** The 5★ among the added pulls, oldest first. */
  highlights: Array<Highlight>,
  /** The history as it was before, when the refresh changed or removed pulls that were saved. It is among the safety copies. Null after an ordinary refresh, which only adds pulls. */
  safety_copy_id: string | null,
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

/** `start` and `end` are the first and the last second the banner is open, for the server `get_banners` was asked about and in UTC, like `2026-12-22T09:36:00Z`. Every rule about server clocks is applied already. */
export type BannerEntry = {
  id: string,
  game: GameId,
  pool: PoolKey,
  name: string,
  gacha_ids: Array<string>,
  start: string,
  /** null when nobody has named an end, as for the collaborations of Star Rail: say nothing about one then. */
  end: string | null,
  featured_5: Array<string>,
  featured_4: Array<string>,
};

/** The banners of one game. */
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

/** What a written file holds. */
export type ExportSummary = {
  pulls: number,
  /** Pulls the file does not have: Paimon.moe does not know their item, or they may be another pull once more, which its format cannot say. Always 0 in the other formats. */
  left_out: number,
};

/** Bytes read from the file, then rows encountered (including rows later skipped). Once saving begins, wait for the command's result. Cancel can no longer win. */
export type ImportProgress = {
  "kind": "reading",
  id: number,
  bytes: number,
  rows: number,
} | {
  "kind": "saving",
  id: number,
  rows: number,
};

export type ImportSummary = {
  format: string,
  /** Accounts of the file that had at least one usable pull. */
  accounts: number,
  added: number,
  skipped: number,
  /** What the person should know about pulls that were left out or could not be read in full. */
  warnings: Array<string>,
  /** The history as it was before; null when the file changed nothing. `undo_import` takes it as long as nothing else is saved after the import, and after that it is among the safety copies. */
  safety_copy_id: string | null,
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

/** A local copy of the whole history, including account nicknames. */
export type SafetyCopy = {
  id: string,
  /** UTC, like `2026-12-22T09:36:00Z`. */
  created: string,
  size: number,
  /** How many pulls are in it; null when the file cannot be read, which means it is damaged. */
  pulls: number | null,
  reason: "manual" | "upgrade" | "clear" | "delete_account" | "restore" | "import" | "refresh" | "catalog",
};

/** An import that can be undone: nothing has been saved since. */
export type LastImport = {
  /** The history as it was before; what `undo_import` takes. */
  safety_copy_id: string,
  /** When it was imported, in UTC, like `2026-12-22T09:36:00Z`. */
  created: string,
  /** How many pulls came with it. */
  added: number,
};

/** What an upgrade did that the person should know. Kept until it is dismissed. Bringing the copy back upgrades it again, with the same result. Only the file itself still holds the rows as they were, for an older Wishtory or another tool to read. */
export type UpgradeNotice = {
  /** Pulls that were there twice, as two sources had them, and are now there once. */
  pulls_saved_twice: number,
  /** Pulls that may still be there twice: two sources had them, but nothing proves that they are the same. All were kept. A refresh or a file that has every pull puts it right. */
  pulls_maybe_twice: number,
  /** Pulls that the older version had left out of a ten-pull, because the row of another one had their id. That row still said which item they were. */
  pulls_brought_back: number,
  /** Pulls of items that neither the old history nor the game catalog says the rarity of. They are saved, and a catalog that knows them, a refresh or a file puts it right. Until then no counter runs across them. */
  pulls_without_rarity: number,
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
