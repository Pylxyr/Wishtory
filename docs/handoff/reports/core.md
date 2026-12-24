# Data core: report

Branch `wt/core`, six commits on top of 5ea08fa, last one 2a60ff9. Nothing was pushed.

## For the owner: where this departs from the design

1. **The upgrade drops second copies of pulls.** The design said it never deletes pulls and only reports likely
   duplicates. Older versions compared translated names, so a Paimon.moe file plus a game in another language saved every
   pull twice. A refresh could settle that only for the year the game still keeps; older pulls would have stayed doubled
   for good. The upgrade now applies the rule every import uses: per second, pool and item, as many rows stay as the
   source with more of them has. Only rows whose id Wishtory made from a Paimon.moe file can be dropped, and only when
   the matching pull from elsewhere is there.
   - The person is told: `get_upgrade_notice()` returns `{ pulls_saved_twice, safety_copy_id }` or null, until
     `dismiss_upgrade_notice()`. It is saved in the same transaction that drops the rows.
   - The copy made before an upgrade is never pushed out; the five that rotate are the other copies. If an upgrade is
     cut short and starts again, it uses the identical copy it already made, so a crash loop cannot fill the disk.
   - **Restoring that copy gives nothing different.** It is upgraded again and settles the same rows. It ends there: no
     second notice, no further copy at the next start. The notice must not offer "undo". What the copy is good for is the
     file: every row of both sources in the old format. I opened such a copy with the released 0.8.1 core and it read
     all 50,000 pulls. I added the command
     `open_safety_folder()`, which shows the folder; the file is `<safety_copy_id>.db`. It was not in the contract.
2. **A first featured 5★ with an unknown state shows no result** (`null`), where the plan's wording could be read as a
   win. A history that starts in the middle cannot tell a won 50/50 from a guaranteed one.
3. **The average is null** when no run is saved from start to end, instead of a number that is too low.
4. **Star Rail's Departure Warp is not listed by `get_pity` until it was used**, although the game still has it. It is
   for new players only, and nothing in the saved data tells who is one; most people would see a dial they can never use.
5. **`guaranteed: false` for a pool without a saved pull** is what you asked for. For someone whose older history is gone
   it can be wrong, because the game keeps one year.

## State

| Check, on 2a60ff9 | Result |
| :--- | :--- |
| `cargo fmt --all --check` | pass |
| `CARGO_BUILD_WARNINGS=deny cargo clippy --locked --workspace --all-targets --all-features` | pass |
| `cargo test --locked --workspace` | 294 passed, 0 failed, 2 ignored (238 passed before) |
| `npm run types:check` | pass |
| Python script tests, `bump_version.py --check` | 57 OK, pass |
| `npm run check` (with the old interface) | 0 errors, 0 warnings |

The two ignored tests are the one that writes the contract file and a timing check that was ignored before. Run earlier on
this branch, and nothing they check has changed since: `npm run catalog:test` (78 pass) and main's `lint-catalog.mjs` on my
`catalog/rules.json` (fine).

**Not tested:** the running app (`tauri dev`), any real HoYoverse server, Windows, opening the folder in a real file
manager, real user databases (the old schemas are rebuilt by the tests).

## Findings

"Old code" says what the released core did with the same scenario. I ran those scenarios as a separate program against
the old crate, because the new tests use the new API and cannot be compiled against it.

| # | Old code | Test that passes now |
| :--- | :--- | :--- |
| D1 | fails | `an_item_is_recognised_in_any_language_and_without_an_id`, `a_japanese_history_from_an_older_version_has_ids_and_results_right_after_the_upgrade` |
| D2 | fails | `copies_are_matched_by_what_the_item_is_in_whatever_language`, `a_paimon_file_then_a_sync_then_the_same_file_again_saves_every_pull_once`, `an_upgrade_keeps_a_pull_saved_from_paimon_and_from_the_game_once` |
| D3 | fails | `items_that_joined_the_permanent_pool_later_are_losses_from_then_on` |
| D4 | fails | `v4_import_fills_name_kind_and_rank_from_the_item_id` |
| D5 | fails | `a_paimon_export_counts_pulls_since_the_last_five_and_four_star` |
| D6 | fails | `a_genshin_export_carries_the_item_id_the_game_never_sends` |
| D7 | **not run**, it needs a server; known from reading | `pulls_known_only_from_a_file_do_not_end_a_download_early` |
| D8 | fails | `what_the_game_says_repairs_a_wrong_row_and_a_file_never_does_the_reverse` |
| D9 | fails | `a_new_pull_of_the_same_item_in_the_same_second_is_kept` |
| D10 | fails | `a_file_copy_becomes_the_official_pull_and_keeps_its_real_id` |
| D11 | fails | `both_character_banners_of_genshin_are_one_pool_when_copies_are_matched` |
| D12 | fails | `a_star_rail_version_opens_everywhere_at_the_same_moment`, `a_banner_that_opens_with_a_version_is_open_the_evening_before_in_america` |
| D13 | fails | `a_gap_in_the_history_is_said_and_left_out_of_averages` |
| D14 | fails | `a_run_that_began_before_the_history_does_not_count_in_the_average` |
| D15 | fails | `a_five_star_does_not_start_the_four_star_count_again` |
| D16 | fails | `genshin_characters_have_55_percent_since_version_5_0`, `a_record_is_measured_against_the_odds_of_its_own_time` |
| D17 | fails, both halves | `an_unknown_item_of_a_paimon_file_is_saved_with_the_rarity_its_counters_show`, `an_item_paimon_moe_cannot_name_does_not_stop_the_export` |
| D18 | fails | `zenless_files_on_either_rank_scale_give_the_same_ranks` |
| D19 | fails | `if_the_pulls_changed_after_the_review_the_impact_is_recomputed_first`, `a_pull_that_was_only_filled_in_makes_a_review_stale` |
| D20 | fails | `collaboration_warps_have_the_odds_of_the_ordinary_ones` |
| D21 | fails, all three parts | `a_file_that_is_damaged_or_from_a_newer_version_is_left_alone`, `damage_in_the_middle_of_an_old_file_is_found_before_anything_is_written`, `what_cannot_be_undone_is_copied_first_and_can_be_brought_back`, `nothing_is_deleted_when_no_safety_copy_can_be_made` |
| D22 | fails, all parts below | `a_time_with_a_zone_is_converted_and_one_without_is_the_servers`, `a_file_without_a_time_zone_uses_the_account_then_the_region_of_the_uid`, `a_file_whose_rows_are_all_skipped_leaves_no_account`, `accounts_with_an_impossible_uid_are_left_out`, `the_beginners_wish_of_genshin_has_no_counter_to_ninety`, `joiners_are_kept_where_writing_needs_them_and_refused_elsewhere` |

- **D20:** two independent sources (gacha-data.com, news.bittopup.com) agree on 50% for characters and 75% for Light
  Cones. The rates come from the pool with the same hard pity.
- **D22, `.xlsx` in the import picker:** belongs to the network track.

| # | Result |
| :--- | :--- |
| P2 | Done. History is columns: 3.0 MB instead of 14.1 MB. `history_of_50k_pulls_is_columns_and_under_4_mb` |
| P4 | Done. An account is worked out once and kept until its pulls or the game data change. `an_analysis_is_kept_until_its_account_changes` |
| P5 | Done. Banner matches are no longer stored; opening History writes nothing. |
| P7 | Done. Merging 20 pulls no longer depends on the size of the account; text keys are written once. |
| P1, P3, P8 | Not mine: they are in the interface code. |
| P6 | Not mine: settings writes belong to the network track. |

**Plan-named tests** all exist and pass: `rates_reproduce_published_overall_rate`, `luck_is_half_at_the_median`,
`plan_reaches_certainty_at_the_worst_case`, `upgrade_from_every_older_schema_keeps_every_pull` (schemas 0 to 5).

**Your later requests:** `an_upgrade_that_drops_second_copies_says_so_until_it_is_dismissed` (also: the copy holds every
row of both sources), `bringing_back_the_copy_of_an_upgrade_gives_the_same_history_once`,
`the_copy_made_before_an_upgrade_is_never_pushed_out`, `an_upgrade_that_was_cut_short_does_not_fill_the_disk_with_copies`,
`every_pool_open_now_has_a_counter_before_the_first_pull`. The comment on `four_pity` has your wording. No code, comment or
test names a finding number, `docs/review` or `docs/superpowers` any more.

## Speed

Genshin account with 50,000 pulls, release build, two runs each, on a machine shared with other builds.

| Step | Before | After |
| :--- | :--- | :--- |
| `get_pity`, first call after a change | 76 / 119 ms (every call) | 61 / 46 ms |
| `get_pity`, later calls | same as above | 0.1 to 0.5 ms |
| `get_history`, first call after opening | 581 / 547 ms | 41 / 58 ms |
| `get_history`, later calls | 183 / 227 ms | 6 to 9 ms |
| `get_history`, turning it into JSON | 35 / 37 ms, 14.1 MB | 9 to 10 ms, 3.0 MB |
| `get_insights` | did not exist | 2.5 to 3.0 ms (once the account is worked out) |
| Merge 20 new pulls | 35 / 19 ms | 6.5 / 6.3 ms the first time, then 0.5 to 0.6 ms |
| Merge 20 known pulls | 25 / 15 ms | 0.5 ms |
| Save all 50,000 again | 221 / 216 ms | 319 / 330 ms |
| Import a UIGF file of 50,000 | 704 / 553 ms | 405 / 581 ms |
| Export UIGF | 381 / 340 ms | 500 / 353 ms |
| What a catalog release would change | 169 / 205 ms | 57 / 64 ms |
| Database file | 23.5 MB | 13.7 MB |
| Upgrade of an old 50,000-pull file, once | did not exist | 481 / 457 ms |

- **One step is slower:** saving all 50,000 again takes about 0.1 s more, because each pull is now also compared with
  copies from other sources. A refresh saves far fewer, and downloading takes 0.4 s per 20 pulls.
- That step first took 1.5 to 2 s. SQLite was planning the same statement again for every pull, because the first account
  has number 1 (it does this for the values 0 and 1). Fixed in 4dfc153.
- The upgrade runs before the window can show data. The network track's plan to open the core in the background covers it.

## For the network track

**Core handle.** `wishtory_core::app::App` in `crates/wishtory-core/src/app/mod.rs`: `App::open(&Path)`,
`default_data_dir()`, `APP_ID`, `Emit`, `RefreshEvent`. `lib.rs` only declares modules. `crates/wishtory-api` is gone.

**Commands.** `src-tauri/src/commands.rs`, 49 of them, each forwarding to `App`; registered in `src-tauri/src/main.rs`. Still
missing: `cloud_set_passphrase`. `import_file` and `export_file` still take a path; the dialogs in Rust are yours.

**Shared types.** Each type lives in the module that owns it; wire-only shapes are in `contract.rs`; the list is in
`contract/typescript.rs`; `npm run types:gen` writes `src/lib/backend/types.gen.ts`. Your `CloudStatus`, `CloudState` and
`CloudBackup` already have the contract's shape: derive `ts_rs::TS` under `cfg_attr(test, ...)` and drop my copies.

**`fetch.rs`.** The client is built in `Server::official` from `crate::net::client_builder()`, plus a 20 s timeout and
**no redirects** (the login key must never follow one). It has its own retries. `fetch_all(game, url, report, known, cancel)`
takes a `&tokio_util::sync::CancellationToken` and runs inside `run_until_cancelled`. Saving is never cancelled, so a
cancelled refresh saves nothing. `App` holds the token; `cancel_refresh()` cancels it.

**Your files that I touched**

| File | Change |
| :--- | :--- |
| `about.rs`, `update.rs`, `catalog.rs` | only `cfg_attr(test, derive(ts_rs::TS))` and one comment |
| `cloud/mod.rs` | test fixture only: Navia now has her own item id 10000091; your `cloud/tests.rs` needs the same |

`App` also calls your `about::open_in_browser` with a folder path for `open_safety_folder`.

**Merging `wt/io` (c9f235d, without your uncommitted work) conflicts in** `Cargo.lock`, `crates/wishtory-api/*` (delete),
`crates/wishtory-core/Cargo.toml`, `catalog.rs`, `cloud/mod.rs`, `lib.rs`, `ops.rs` and `uigf.rs` (now folders), `rules.rs`,
`src-tauri/Cargo.toml`, `src-tauri/src/commands.rs`. To carry over by hand:

- The four TS attributes in `catalog.rs` (`Severity`, `ChangeScope`, `Components`) move to your `catalog/manifest.rs`.
- `history_changed` after a refresh or an import goes into `App`.
- `HttpSource::published()` and "unread changes count as a rule change" go into `ops/releases.rs`; its test into
  `ops/releases/tests.rs`. My `map_err` around `ReleaseStore::check` can go.
- `pity::PITY_GACHA_TYPES` and `banner_key` are gone: use `game.pools()`.
- `ops::extract_authkey` is gone. Keep both your `Network` error text and my `Cancelled` and `ErrorCode`.
- `ops::import_text`, `uigf::export_backup`, `uigf::restore_backup_extras`, `db.merge` and `db.pulls_for` are unchanged for you.

**Merging main (f0818d3)** conflicts only in `package.json` and `scripts/bump_version.py`.

## For the interface

- New in the contract: `UpgradeNotice`, `get_upgrade_notice`, `dismiss_upgrade_notice`, `open_safety_folder`.
- `get_pity` now lists every pool that is open now. The mock in `wt/ui` (`mock/analysis.ts`, `hiddenWhenEmpty`) still hides
  empty collaboration and rerun pools. `get_insights().pools` follows the same rule.
- What is open comes from the banner list on the account's server clock. The list names only the character
  collaboration, so the Light Cone one counts as open with it.
- Genshin's Chronicled Wish is always listed: the banner list has no entries for it, so nothing tells when it runs.
- `get_pity` never lists the Beginners' Wish and `plan_pulls` refuses it. Its pulls stay in History, totals and collection.

## What changed inside

- **Identity:** an item is its id, found from any name, language or Paimon.moe key (`identity.rs`).
- **Database (schema 6):** numbered accounts, one row per item, whether a pull came from the game, and up to which id each
  wish type is completely saved.
- **Upgrades:** old rows count as "not from the game", so the first refresh after an upgrade reads everything once.
- **`catalog/rules.json`:** six Star Rail characters joined the loss pool, with the dates before they did. Same format;
  `rules_version` stays 1 because publishing raises it.
- **Other files touched:** `scripts/{bump_version,release_notes}.py` with their tests (the API crate is gone), new
  `scripts/item-names.mjs`, `docs/development.md`, `docs/redesign/BUILDING.md`, `package.json`, the Cargo files.

## Existing tests changed on purpose

54 old test names are gone. I compared them one by one: every scenario is covered by a renamed or merged test, except those
of the removed store of banner matches. Expectations that changed:

- Recent stars are newest first. A 5★ does not reset the 4★ count. The average of a first run is null.
- An official record replaces a file's wrong name; before, it only filled blanks.
- `Z` and offsets in times are converted. Files with impossible UIDs are refused, so tests use real-looking UIDs.
- Zenless ranks are 3, 4, 5 inside. Unknown items of a Paimon.moe file are saved instead of dropped.
- A catalog rarity fix no longer changes the rank the game itself gave a saved pull.
- `upgrade_from_every_older_schema_keeps_every_pull` now expects the one second copy in its data to be gone.

## Assumptions and open concerns

- Collaboration odds rest on two community sites, the dates of the six Star Rail characters on the wiki.
- Rows another tool gave its own ids cannot be told from game pulls at the upgrade; the next refresh settles them, for the
  year the game keeps.
- If id and name of a row in a file disagree, the id wins.
- Beginners' or Departure pulls mark a history as complete from the start. A returning player who made them late could get
  a wrong "nothing guaranteed" at the beginning. Rare, accepted.
- Copies made before upgrades are never removed by the app: one per change of the tables (21 MB at 50,000 pulls).
- A data folder written by an earlier commit of this branch lacks the notice table, and `get_upgrade_notice` fails there.
  Delete such test folders; no release wrote one.
- `README.md` links to `docs/redesign/BUILDING.md`. If that folder stays out of main, the link breaks. I did not change it.
