# Contract of the data core after fix round 1

Source of truth: `src/lib/backend/types.gen.ts` on wt/core at 8abf945. This page explains it.

## Commands
- `get_banners` takes `{ game, timezone }` and returns only that game's banners.
- `export_file` returns `ExportSummary { pulls, left_out }`, and null when the dialog was closed (after the merge with wt/io).
- A second refresh while one runs ends with one `failed` event. A refresh ends as `cancelled` when the history is cleared, restored or its account deleted meanwhile.
- `window_ready({ background? })` comes from wt/io.

## Changed meaning
- `BannerEntry.start` and `end`: UTC instants, first and last second open (inclusive), already right for the server. Do not convert them with the time zone again.
- `PoolPity.guaranteed`: null wherever it is not proven, also for a pool without saved pulls unless the history is complete from the first day.
- `PoolPity.pity`: starts again where pulls are missing; it never reaches hard pity.
- `PoolPity.incomplete`: pulls are missing somewhere in the pool, and it stays true. Whether the open run is affected is `at_least`.
- `FiveStar.outcome`: also null for an unknown item or one that does not belong on its banner.
- `Luck`: measured on the longest part without a gap that begins right after a 5★ or with the account.

## New fields
- `at_least` on `FiveStar`, `FourStar`, `Highlight`, `PoolPity`, and `PoolPity.four_at_least`: the number is a minimum. On a pool without pulls `at_least` is true too, so show nothing there when `total` is 0.
- `HistoryTable.pity_at_least`: positions in `pity` that are minimums.
- `Luck.pulls`, `Luck.fives`: what luck was measured on ("based on 110 pulls").
- `PullPlan.incomplete` (planned from 0 because pulls are missing), `.at_least`, `.most_copies` (7, or 1 for the Departure Warp; more is an error), `.guaranteed` boolean or null (null is planned as no guarantee).
- `SafetyCopy.pulls`, number or null (null: the file cannot be read). Show it, so that nobody restores a nearly empty copy.
- `FetchSummary.repeats_removed`: second copies from a file that the game's own list exposed.

## What the interface has to say
- A plan is for one named 5★. For Genshin weapons it assumes the weapon is chosen on the Epitomized Path and that no Fate Point is collected yet: 37.5% on the first 5★, 50% with a guarantee carried over, then certain.
- Any 5★ counts for the Chronicled Wish.
- Capturing Radiance is counted as a flat 55%.
