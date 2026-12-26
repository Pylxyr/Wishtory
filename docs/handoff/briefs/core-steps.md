# What is left of the data core, in steps

A fresh builder for each, one after the other (see [step.md](step.md)), in `D:/wishtory-wt/core` on `wt/core`, from 56c39ab. The decisions are in [fix-core-2.md](fix-core-2.md). **Doubt keeps the row** stands above all.
Code paths are in `crates/wishtory-core/src/`; r1a and r1b are `review/r1a-rereview.md` and `r1b-rereview.md`. The helpers in `e2e/out/` (Git ignores them) stay in the worktree; `all.sh` is formatting, all tests and Clippy.

| Job | Does | Reads | Ends when |
| :--- | :--- | :--- | :--- |
| 0 | Done, 6bfc633: a file read twice changes nothing in 4,000 random histories | | Report: `reports/core.md`, "Step 0" |
| A | **What the numbers may claim, and the banner list:** steps 1 and 2 below, and one test that an error never shows the key (`error.rs` 121) | r1b 91–96, 102–122, 212, 265; steps 1 and 2 | `bash e2e/out/all.sh`, `npm run catalog:test`, `npm run check` |
| B | **A gap only the person can explain, and a history that does not open:** steps 4 and 5; then `contract.md` (step 10) | `fix-core-2.md` "Raised", its first two rows; r1b 84–89, 215–228; steps 4, 5 and 10 | `all.sh`, `types:check`, random histories 92001 to 94000 and the lab from 252001 to 254000, once: no pull lost or doubled |

Then one review in two halves ([review.md](review.md)): how pulls are saved, joined and upgraded; what is counted and claimed. **Goes into the corrections of that review, whatever it finds:** a pull that is lost (list 5473; its id only in 3614) and pulls counted twice (random 90153; list 122 for the other ten of its kind), see "Step 0" in `reports/core.md`. The lists come from `e2e/out/s0/dense.sh`, a copy is in `docs/handoff/lab/tools-core/s0/`. Repair the cause, then one closing run for everything. The other numbers on that list lose nothing and stay. **Dropped on 26 December** at the owner's word, because they only test what is tested: steps 3, 6, 7, 8 and 9. Their text stays below for whoever meets such a fault one day.

**Step 0.** A tool's file with holes, read a second time, gives one more row the rounded id of its pull (random 88181, 88540, 88700, 88709, 89167, 89369, 89807; five of them since c11f41c, `db/meet.rs` `is_certain` and `has_another_it`). Only that id changes. The first reading has to give it already, or the second must not. Compare the marks too, nobody has. A history ends at its first finding: play the seven to their end after the fix. Then a named test in `db/tests/` for each cause, seen to fail first. Whoever takes a rule out of `is_certain` plays the numbers named in `reports/core.md` again: each of them once lost a pull. Used up after this step: 90001 to 92000, step 4 begins at 92001.

**Step 1.** The failing tests are written: `git apply e2e/out/next/tests-m11-m13-m15.patch` (never compiled; see each fail first).
- M11, `analysis.rs` `Start::new`: any Beginner pull counts as the first day. Only all 20 (Star Rail: 50) may. **Not Noelle, against the decision:** the first ten always hold her, but nothing says that the second ten cannot. Step 4 asks the person instead. Tests that begin with one `"100"` pull need 20 then (`analysis/tests.rs` 184, 375; `insights/tests.rs` 252).
- M13: `db/mod.rs` `SavedPull` carries its `Source` in place of `is_complete` (a fourth bool is a Clippy error). In `Analysis::new`, before `judge.lost`: a 5★ on Zenless channel 2 or 3 whose source is not `is_official()` and that a live rerun banner features gets no result.
- M15: `Analysis::counters` leaves out a run that `is_over()`. M16, `four_pity`, server time next to UTC: comments of `PoolPity` and `PullPlan` in `insights.rs`, then `bash e2e/out/gen.sh`.

**Step 2.** Tests: `banners/tests.rs`, `app/tests.rs` 317, `analysis/tests.rs` (`every_pool_open_now…`; `quiet_day` has to move before July 2025). Must not break: banners decide the clock of a file and of an upgrade now (`banners::in_their_time`).
- M17: nobody names an end; the Chinese site gives 16 May 2099, the English one "a long time" (pockettactics.com/honkai-star-rail/74-year-banner). 0.8.1 refuses a list whose `end` is no clock, so the format stays: `end` in 2099, and `open_from_to` reads that as none. `contract.rs` `BannerEntry.end` becomes `string | null`; `src/lib/live.ts` and `PoolCard.svelte` must compile, the new interface needs it too (`domain/banners.ts`, `stage.ts`). The first run is missing in the list: Saber 1014, Archer 1015, 11 July 2025, 12:00 server time (inferred, not official). Raise `banners_version`; write the rule into `docs/game-catalog-updates.md`.
- America: `window_of` sees one entry. Where the list is at hand (`BannerIndex::new`, `BannerList::new`), a Star Rail banner ends a second before the next start at 11:00:00. Not the collaboration.
- Light Cones, last line of `Judge::lost`: 23001, 23009, 23011 from 9 April 2025 and 23030, 23018, 23007 from 22 April 2026 stay open where no banner is known. In the code, not in `rules.json`: installed apps refuse a new field.

**Step 3.** Mostly tests. `analysis/parts.rs` `end_at_the_last_star`: no test notices when the part is not shortened; one with a second part would. `coverage.rs` 181–183 (`reaches` looks at the other wishes) → `db/tests/gaps.rs`; `error.rs` 121 (`without_url`, else the key is in the text) → a test there; redirects have theirs in `wt/io`. `db/mod.rs` `use_catalog`: a hook under `#[cfg(test)]` between the two steps → `db/tests/at_once.rs`. N9: `second.rs` `with_the_games_in_order`. A whole list clears the marks of an upgrade → `db/tests/upgrade.rs`. `rules.py` lacks N1–N8, N10–N16, N20–N22, M2–M5, M9. Folders left behind (`cloud/mod.rs` 539, `catalog.rs` 1997) belong to `wt/io`: after the merge.

**Step 4.** The answer gets a table of its own (`db/schema.rs`; version 6 is not released, so it may change), not `coverage`: `coverage::add` joins stretches, and what is joined cannot be taken back. Join both in `Db::load`. `PoolPity` gets the gaps, from (null: before the oldest pull) to; one answer holds for every wish. It falls in `save_file` and `save_download` when a pull from inside turns up, and is not offered where `PoolRun::too_long` or `Second::HasAHole` prove missing pulls. It goes through our export (`uigf/export.rs`, a `wishtory_…` field), backup and safety copy, and moves with `coverage::shift`.

**Step 5.** `db/mod.rs` `damaged` only describes the way back. Needed, both without an open history: what the newest whole copy is, its day and pulls (`safety::newest_sound`), and putting it in place in one step with the damaged file kept (`safety::keep_damaged`). Stopped anywhere, one of the two files is whole. Tests: `db/tests/safety_copies.rs` 371–457. The command waits for the merge (`Shell` opens the app later in `wt/io`): write down what it needs.

**Steps 6, 7.** Only `db/tests/random.rs` and `db/tests/random/`. Never played: `older_rows` always lets the file come before the game (0.8.1's rule: `git show main:crates/wishtory-core/src/db.rs`); holes in its sources; a wrong clock left as it was (`upgrade` sets it right by hand); two kinds of ids in one file; ids made from time or item; a wrong or missing rarity; two files with the same ids for different pulls; two accounts in one file; our files as UIGF 3, SRGF, Paimon.moe. A failure is a finding: fix the core, not the rule.

**Step 8.** Write the files with the lab, made-up data only: `small.rs` by name, and `wide` 151096, 170421, 171745, 176587, 176663, 177023, 180033, 202756, 203079, 207588, 209074, 210308, 219951, 226619; for the clock 161310, 175136.

**Step 10.** `contract.md` describes the state before this round. What changed is in `reports/core.md`, "New for the interface so far". M16: the first S-Rank of a rerun period is the picked one; a plan for two or more is about any S-Rank.

## What a newcomer gets wrong here

- Two rows of one source's list are never one pull. A guess never proves that another row is a copy. What nobody can decide is kept, marked (`maybe_twice`) and counted nowhere.
- Test files: a rounded id is a multiple of 256 or ends in 00. A file with a single second shows no direction: add a later pull. Ten equal items read as one pull listed ten times: use `TEN` with `rank_of`. Folder tags must differ between tests.
- In Star Rail and Zenless every id ends like the UID, in Genshin few do: another ending proves nothing.
- `without.py`, `z.sh`, `dbg.sh`, `meetp.sh`, `dbo.sh` change source files and put them back. Do not edit meanwhile; after a stop look at `git status`. `t.sh` takes filters as separate words, `a\|b` runs nothing.
- `bash e2e/out/z.sh <number> "<rule>"` makes a failing history small; `LAB_SHOW=1 lab17.exe wide <number> 1` prints a lab one. Rebuild the lab after a change of the core (`e2e/out/lab`, newer than `docs/handoff/lab`).
- `ops::import_text` keeps its signature, because `cloud` in `wt/io` calls it.
- Used numbers: random to 92000, lab to 252000 (open there: 246412, a copy stays and one is marked; 246273, the order of a ten-pull). One that found a fault proves nothing afterwards.
