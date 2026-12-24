# Network, catalog, cloud, discovery and shell: report

Branch `wt/io`, head `0aa2837`, on top of 5ea08fa, with wt/core 2a60ff9 merged in (`bb30fa0`). Nothing was pushed. No test
and nothing I ran reached HoYoverse, Google, Enka or GitHub: tests use servers on this machine, and the app ran without a
network.

## State

| Check | Result |
| :--- | :--- |
| `cargo test --locked --workspace` | shell 6 passed; core 359 passed, 2 ignored (one writes the contract file, one only measures time) |
| `cargo fmt --all --check` | clean |
| Clippy, whole workspace, all targets and features, warnings denied, Linux | clean |
| The same Clippy run with the Windows target | clean. This checks types and lints; no Windows program was linked or started |
| The real app on a virtual screen, with a test page and with the interface of wt/ui (96dd373) | works, details below |

## Open, on purpose

1. **The last merge of wt/core.** I changed two of its files, so expect conflicts there: `fetch.rs` (`Server`, `request_page`)
   and `fetch/tests.rs` (`Server::for_tests` and three new tests at the end). `ops/files.rs` lost `write_export` and
   `replace_file`.
2. **`ExportSummary`.** `export_file` in `src-tauri/src/commands.rs` still returns `true` or `false`. It becomes
   `Option<ExportSummary>`, `None` when the dialog was closed.
3. **A cloud restore of a 0.8.1 backup that holds pulls twice is wrong today.** I made such a backup with the code of 0.8.1
   itself: a Paimon.moe file plus a game in Japanese, seven pulls stored as ten rows. Restored into an empty app it gives
   **10 pulls instead of 7**. The test and the backup file wait in `docs/handoff/pending/` (`cloud_tests.rs`,
   `testdata/0.8.1-stored-twice.wshb`, `.gitattributes`) and are not on the branch, because the test fails until the fix is
   merged. It also checks that a second restore adds nothing and that a new backup of the result restores the same seven.

## For the interface

- **`window_ready` takes an optional color.** A web view draws nothing while its window is hidden. Between the window and its
  first picture lie 250 to 360 ms here (software drawing, debug build), and that was a dark flash before a light page. Call
  `window_ready({ background: '#rrggbb' })` with the page's own background; I measured that the flash is then gone. A call
  without it works as before, and a color Rust cannot read is ignored. **This goes beyond the decided `window_ready()`**;
  leave the argument out if you do not want it. `getComputedStyle` can return `oklch(…)`: draw one pixel on a canvas to get hex.
- While the window is hidden on Linux, `requestAnimationFrame` never fires and `innerWidth` can be 0. Measure after `resize`.
  wt/ui already calls `window_ready` from a timer, which is right.
- Without the call the window appears after 3 seconds.
- Pictures only through `art://localhost/<host>/<path>` (Windows: `http://art.localhost/…`). Every other address, a query or an
  encoded character is refused with 403; a picture that does not exist is 404, no connection 502. All 1,444 addresses that
  wt/ui's `domain/art.ts` builds for the bundled catalog are accepted.
- `<img>`, `<img crossorigin>`, reading canvas pixels, `fetch`, and `fetch` in a worker all work in the real app on Linux.
- The page may call only our own commands and `set_webview_zoom`. The dialog, window and event APIs are refused, so
  `@tauri-apps/plugin-dialog` has to go (wt/ui did that).
- `cloud_sign_in` with an empty passphrase means "use the saved one"; that is for the state `expired`.
- After any cloud error, read `cloud_status` again: the state may have changed to `expired` or `passphrase_mismatch`.
- `cloud_backup_now` gives back the existing backup when nothing changed.
- The shell runs automatic backups by itself after a refresh or import and every hour. The page needs `cloud_backup_if_due` only
  once at start.
- An item can carry an element or path the page does not know. Show it as text, without an icon.
- The field for a pasted link still needs `autocomplete="off"`; Rust switches autofill off only on Windows.
- The old interface in `src/` of this branch does not fit the new commands. I left it alone because wt/ui replaces it.

## What the commands do

| Command | Behaviour |
| :--- | :--- |
| `cloud_sign_in(passphrase)` | Signs in, then opens the newest backup with the passphrase. If it does not open: state `passphrase_mismatch`, nothing is uploaded |
| `cloud_set_passphrase(passphrase, start_over)` | Without `start_over` the passphrase must open the newest backup. With it, a new set of backups begins and the old ones stay |
| `import_file()` | Rust opens the dialog (`.json` only, no `.xlsx`). `null` when closed |
| `export_file(format, game, uid)` | Rust opens the dialog with a suggested name, adds `.json` if missing, never onto an existing file. See "Open" |
| `window_ready(background?)` | See above |
| every command | Runs off the window's thread. One that needs the history waits until it is open, and returns the error if opening failed |

## Findings

"Old: fails" means I ran the same scenario against the code of 0.8.1 in a separate copy and it failed there.

| # | Result | Proof |
| :--- | :--- | :--- |
| S1 | Fixed. Each PC deletes only its own old backups; the fullest always stays; an unchanged history is not uploaded | `small_backups_of_a_second_pc_never_push_out_the_full_one`, `an_unchanged_history_is_not_uploaded_again`, `retention::tests`. Old: fails |
| S2 | Fixed. Unknown values are kept, an unusable row is left out alone | `a_new_element_path_or_field_does_not_cost_the_catalog`, `a_row_that_cannot_be_used_is_left_out_and_the_others_stay`. Old: fails |
| S3 | Fixed | `an_expired_sign_in_keeps_the_passphrase_and_continues_after_signing_in_again`. Old: fails |
| S4 | Fixed | `a_different_passphrase_on_a_second_pc_is_noticed_before_anything_is_uploaded` and three more. Old: fails |
| S5 | Fixed in `fetch.rs`: six tries with growing pauses, also for a cut answer and "slow down" | `a_page_whose_connection_broke_off_is_asked_for_again`, `being_asked_to_slow_down_does_not_throw_away_what_was_read`, `a_connection_that_stays_broken_…`. All three failed before the change |
| S6 | The data core's | its `a_rerun_channel_read_reclassifies_a_pull_stored_as_the_ordinary_channel` |
| S7 | Fixed. 45 s after new pulls, and every hour; a failure is shown until a backup works | `the_automatic_backup_is_opt_in_and_follows_new_pulls`, `a_failed_automatic_backup_says_why_until_one_works`, `an_import_with_new_pulls_makes_a_cloud_backup_due`. Old: fails |
| S8 | Fixed. Looked at again after an hour | `a_check_without_a_good_end_is_repeated_after_an_hour_not_a_day`. Old: fails |
| S9 | Fixed | `a_check_while_the_clock_was_wrong_does_not_stop_the_next_ones`. Old: fails |
| S10 | Fixed. Also reads where Lutris, Heroic and Bottles say they keep prefixes | `a_large_folder_does_not_hide_the_prefix_next_to_it`, `every_launcher_is_found_where_it_keeps_its_prefixes`. Old: both fail |
| S11 | Fixed. Up to four links, the next one only when the game says a link expired | `every_install_gets_its_turn_before_a_second_link_of_the_first`. Old: fails |
| S12 | Fixed by removal. No test: Linux has no locked files to provoke it | code of `fsutil.rs` |
| S13 | Fixed by the `system-proxy` feature. **Not tested**, needs Windows | none |
| S14 | Fixed. One shared client, compressed, the four files at once | `the_four_files_of_a_release_are_fetched_at_the_same_time`, `connections_are_reused`. Old: fails |
| S15 | Fixed | `a_slow_credential_store_does_not_hold_up_anything_else` |
| S16 | Fixed in PRIVACY.md | reading |
| S17 | Autofill switched off in `tauri.conf.json`. It works on Windows only and is **not tested**; the field needs the attribute too | none |
| S18 | Fixed. The page names no file. It still names folders in `set_game_locations`, as the contract has it | import and export through both dialogs in the real app; `the_ending_is_added_but_never_onto_an_existing_file` |
| S19 | Fixed: permissions, zoom keys, crash note, one window, hidden start, size and place remembered | the real app, see below; `a_crash_is_written_down_…`, `a_window_from_a_monitor_that_is_gone_…` |
| S20 | Fixed except hashes and an expiry in the manifest (settled exception). The age is in `get_catalog_status`; showing it is the interface's part | `a_damaged_file_costs_one_release_and_not_all_of_them`, `files_of_older_releases_are_deleted`, `a_component_published_again_under_its_number_is_the_one_used` |
| S21 | Fixed | `an_error_names_its_cause_and_never_the_address`, `a_reply_is_never_read_past_its_limit` |
| S22 | Fixed | `cancel_counts_even_while_…`, `a_browser_full_of_cookies_can_still_sign_in`, `the_browser_hears_that_it_worked_only_after_it_did`, `a_refusal_says_why`, `a_passphrase_is_the_same_however_the_system_spells_it` |
| S23 | Fixed. Account numbers are shortened to three digits; About is written for players and names the fonts of wt/ui | `account_numbers_are_shortened_and_other_numbers_are_not`, `the_description_is_written_for_players` |
| S24 | Fixed. `ring` stays (settled exception), with the reason next to the one `allow` | `a_whole_sign_in_from_the_browser_to_the_first_backup`, the page tests under S5 |
| S25 | Fixed. A search is used again for a minute, or for 3 seconds when a game was not found | `one_search_answers_every_question`, `a_result_is_used_again_until_it_is_old_or_the_question_changes` |
| P6 | Fixed. Every command is asynchronous | `no_command_runs_on_the_thread_that_draws_the_window` |

The picture cache (300 MB, 8 MB a picture) has tests for refused hosts and paths, sizes, content types, damaged files,
eviction and one download for two places. Redirects are never followed: `a_redirect_is_returned_and_not_followed`.

## What I tried in the real app

Debug build, WebKitGTK, virtual screens, a window manager, own folders, no network.

- 640x480, 1280x720, 1366x768, 1920x1080, 3440x1440 and 3840x2160. A resize to 300x200 stops at 640x480.
- Remembered windows: beyond the right edge, 3000x2000 on a small screen, maximized, and three starts in a row without drift.
- A first window up to a tenth too large for its screen kept its bottom out of reach. Found here and fixed.
- A page that never calls: visible after 3.2 s. The newest interface: visible after about 0.6 s.
- A second start: exit 0, one window, and a minimized one comes back. Without a session bus a second window opens and says that
  Wishtory is already open.
- A damaged history and an unusable data folder reach the page as errors. The folder error now says what to do.
- `Ctrl` with plus, minus and 0. Import and export through the dialogs.
- Direct requests to the internet from the page are blocked by the content policy.

## The HTTP helper

`fetch.rs` uses it already, so the data core has nothing to do. For new code: `net::http()` gives the shared client;
`exchange(request, Limits::new(bytes, time))` makes one bounded request; `retry(Backoff::HISTORY, &token, waiting, attempt)`
repeats it, honours `Retry-After` and stops at once when the token is cancelled. Return `NetError::slow_down(None)` for a "too
often" inside a normal answer, and `Failure::Final` for what trying again cannot change. `NetError` never holds an address.

## Deviations and choices to check

- `window_ready` has the optional argument described above. Nothing else in the contract changed.
- I edited the data core's `fetch.rs`, `ops/files.rs`, `ops/releases.rs`, `rules.rs` and `app/mod.rs`; each change is in its own commit
  or in the merge. The catalog's name index went, because nothing used it any more.
- A release containing a change this version cannot read waits for the person instead of being applied.
- A character without traits is accepted; a missing rule for a known pool still refuses the rules.
- The picture cache lives in the core, the `art` scheme in the shell.
- Exports and settings are readable by their owner only (Linux). The settings file was not before.
- New dependencies: `tauri-plugin-single-instance` and `tauri-plugin-window-state` (planned), `ts-rs` (from the data core), `tokio-util` (cancellation), `jiff` (dates,
  replaces chrono), `icu_normalizer` (one spelling of a passphrase), `tokio` in the shell (the backup timer). `windows-sys` is gone
  from our own list.
- PRIVACY.md changed beyond S16: the picture folder, the crash note, the unencrypted label on a backup (PC name, pull count,
  checksum), which backups are kept, and that deleting the history leaves safety copies. **The owner should read it**, also the
  new date.

## Not tested

- **Anything on Windows**: system proxy, Credential Manager, WebView2 pictures through `http://art.localhost`, dialogs, the second
  start, remembered windows with mixed scaling, opening the folder of the safety copies, zoom keys, autofill.
- Real Google, HoYoverse, GitHub and Enka servers; a real credential store on Linux.
- Wayland, two real monitors (only the calculation has a test), NVIDIA drivers.
- A release build, the installer and the size of the program.
- An end-to-end test on Windows would need a way to choose another data folder; there is none.
