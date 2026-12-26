# Network, catalog, cloud, discovery and shell: report

Branch `wt/io`, head `4467cbe`. Base of this part: 7364449. The re-review covers `0aa2837..HEAD`. wt/core is merged in up to 2a60ff9; its
later work is not. Nothing was pushed. No test reached Google, HoYoverse, Enka or GitHub: tests use servers on this machine. The real app was
started on Windows, with a network and without; it asked GitHub and Enka for public files and nobody for an account.

## First: two ways to lose pulls that are not bugs of this code

1. **The Windows uninstaller has a box "Delete the application data".** It is off at first and comes from Tauri's template (its text and its
   `RmDir` of both folders are in the `tauri` program we build with). Ticked, it deletes the history **and** its safety copies, which lie in the
   same folder. No page said so; now PRIVACY.md and using.md do. An installer hook could keep the folder `backups`. That is a decision for the
   director, because packaging is not in this assignment.
2. **O1 of the review** (looking through the safety copies deletes the oldest ones) is the data core's. The code merged here still has it.

## State

| Check, on Windows | Result |
| :--- | :--- |
| `cargo test --locked --workspace` | shell 10 passed; core 377 passed, 3 ignored (one writes the contract file, one measures time, one is the process that the crash test starts). The contract file fits the Rust types |
| Clippy, whole workspace, all targets and features, warnings denied | clean |
| `cargo fmt --all --check`, `git diff --check` | clean |
| `node --test scripts/*.test.mjs` | 78 passed |
| `python -m unittest discover -s scripts -p "test_*.py"` | 57 ran, OK. The scripts did not change on this branch; wt/tools has newer ones |
| `npm run check` and the interface's own tests | not run: the old interface in `src/` does not fit the new commands |

Not possible on this PC: a Linux build, Clippy for Linux and a web view on Linux (no WebKitGTK here). Linux parts changed since they were last
tried there: `Place` (data folder, name on the session bus) and the question before cloud backups are deleted. CI must build them.

## What this part changed

| Commit | What |
| :--- | :--- |
| c79459b | A named data folder is used even when the system has none for apps. Tests that such a copy shares nothing with the installed one |
| 6144c6d | Deleting cloud backups: Enter no longer means yes, the question names the account and stands over the window |
| da1c141 | On Windows the web view has no network. Finding 5 was not fixed there before |
| 74c474b | PRIVACY.md and the guides against the code |
| 9437ada | One test failed on a busy machine. The code was right; the test looked too early |
| d389379 | The guides again: what 0.8.1 still deletes |
| 7cb5a1a | The tests of findings 17 and 22 also passed without the fix. Both repaired; the fixes themselves were right |
| 4467cbe | The guide: which proxy is used, and what to do with a setup script |

Before them, from the cloud session: 7c0d21c, 7cead4e, d85815d, 889c4bd, 7364449.

## The data folder of its own (`WISHTORY_DATA_DIR`)

Proven before the first start, from the code and by tests: the folder, the name of the entries in the Credential Manager, the sign that a
copy already runs, the web view's data and the place of the window are all different (`a_folder_of_its_own_has_its_own_sign_in`,
`a_copy_with_its_own_folder_shares_nothing_of_the_window`, `a_named_folder_needs_no_folder_of_the_system`, and `place::tests`).

Then measured: I noted the time stamps and sizes of all 1,174 files and folders of the owner's three folders before the first start and
compared them after the runs, the last time at the end. **None changed.** No file of them was opened. The Credential Manager was not looked at.
A debug build without the variable uses `app.wishtory.desktop.dev`, never the owner's folder. A release build without it is the installed app.

## The real app on Windows

Debug build of the committed code with the interface of wt/base, plus a small driver that was never committed.

| Tried | Seen |
| :--- | :--- |
| Two copies side by side, a folder each | Both work with their own files. The title names the folder |
| A second start of one of them | It ends after 41 ms with exit code 0, the first window comes back from minimized, the other copy is untouched |
| Size and place | Remembered per folder. Maximized comes back maximized and returns to the old size. A window last seen at 9000,5000 comes back on the screen |
| The question before cloud backups are deleted | Before 6144c6d **Enter deleted**, and the question stood in the middle of the screen. Now Enter, Escape and closing mean no, only the button that says "Delete 12 backups" means yes |
| Import and export dialogs | 200 pulls from a folder and file with special letters. Cancelled: nothing. A name without an ending gets `.json`. An existing file is asked about and stays when not confirmed |
| Pictures through `http://art.localhost` | From both hosts, also in a worker. Another host, folder, query or direct address: 403. Without a network the kept ones appear in 3 ms; a missing one fails after 4.6 s and the next from that host at once |
| A page that tries to leave, 24 ways | The window always stayed. **But before da1c141 the request was still sent** (location, link, form, refresh tag, connections in advance, WebRTC, also through a proxy). Now nothing arrives |
| What the page still needs without a network | Everything the interface loads is answered inside the app (24 requests, all 200; fonts, workers, canvas). Six restarts straight after a start with the old switches, as after an update, all worked |
| Connections during 45 s | Only `wishtory.exe`, to GitHub. None from the web view's processes |
| A crash | `last-crash.txt` and the error output hold `<name>`, `<link>`, `<email>` instead of the real text |
| A data folder that cannot be used | The window says so, with the path and what to do. The installed folder is untouched |
| Safety copies | Clearing makes one, "with, comma & more" opens in Explorer at the right place, bringing it back gives the 200 pulls |
| Commands the page may not call | Dialog, window, event, new window, window state and app are refused. Zoom works |
| The release program (15.4 MB), without the driver | Two copies side by side, a second start (exit code 0 after 51 ms, the minimized window comes back), closed with exit code 0. Everything it wrote is in its own folder |

`--remote-debugging-port` does nothing with the WebView2 on this PC (159): `e2e/real.mjs` cannot attach. It also starts the app without
`WISHTORY_DATA_DIR`. Whoever takes it up next should set the variable and drive the page another way.

## The 28 findings of the second review

"Taken out": I removed the fix in a copy of the code and ran the tests of that crate; the named tests failed. After "also" stand tests I did not check this way.
Without a test: that a cloud restore and a sign-in wake the timer at once (9; without it the backup comes within the hour), and which button Enter
presses (19; seen in the real app).

| # | Result | Test or run that shows it |
| :--- | :--- | :--- |
| 1 | Fixed. A backup with more pulls than each newer one of this PC stays, besides 5 newest, 4 weeks and 6 months | Taken out: `a_backup_with_more_pulls_than_every_newer_one_stays`, `a_pc_that_lost_its_history_keeps_its_last_full_backup`. `a_daily_backup_thins_out_over_the_weeks_and_months` covers real dates from start to end |
| 2 | Fixed by a new file name, `wishtory-history-…`, which 0.8.1 does not look for. Old files are still read | Taken out: `a_pc_with_release_0_8_1_cannot_delete_the_new_backups` runs the old loop |
| 3 | Fixed. The settings first forget what they know, then the passphrase is saved, then the settings vouch for it | Taken out: `starting_over_can_stop_at_any_moment`. The same for a passphrase, a sign-in, a sign-out and a backup |
| 4 | Fixed. The saved passphrase stays, and the person chooses (`passphrase_undecided`) | Taken out: `another_account_without_backups_does_not_cost_the_saved_passphrase`, `a_passphrase_that_could_not_be_tried_is_asked_for_again` |
| 5 | Fixed. The window stays on its page on both systems; on Windows the web view has no network as well | Taken out: `the_window_stays_on_the_apps_own_page`, `the_web_view_has_no_network_except_the_development_server`, and 24 ways in the real app |
| 6 | Fixed. Settings that cannot be read are never replaced | Taken out: `a_file_another_program_holds_is_never_replaced`. A file too large to be one: `a_file_that_cannot_be_read_is_never_replaced` |
| 7 | Fixed. On Windows no folder can be added, so none is ever looked at | Taken out: `on_windows_no_folder_can_be_added` |
| 8 | Fixed. "Due" ends when the upload is done, and not if pulls came in meanwhile | Taken out: `an_app_closed_during_an_upload_tries_again_when_it_starts`; `pulls_saved_during_an_upload_are_not_forgotten` |
| 9 | Fixed: a restore, a sign-in and a safety copy brought back also make a backup due. The guide names the 45 s and the next start | Taken out: `pulls_that_were_not_there_before_make_a_cloud_backup_due`; also `a_backup_follows_a_change_and_is_looked_for_every_hour` |
| 10 | Fixed. One folder of each host | Taken out: `only_plain_addresses_of_pictures_the_app_shows_are_accepted` |
| 11 | Fixed. Whole links, quoted and encoded secrets, addresses and names in paths are cut | Taken out: `a_link_goes_as_a_whole`, `email_addresses_and_the_name_in_a_path_are_cut_out` |
| 12 | Fixed. The checksum is not in the label any more | Taken out: `the_open_label_says_only_what_the_privacy_page_lists` |
| 13 | Fixed. Links of other hosts are passed over, and after a link that fails for its own reason the next one is tried | Taken out: `every_failure_leads_to_the_next_link_that_can_work`, `using_an_older_link_after_trouble_is_not_kept_quiet`; also `a_link_of_another_site_is_not_taken_for_a_history_link` |
| 14 | Fixed. When no backup can be read, nothing is uploaded | Taken out: `nothing_is_uploaded_when_no_backup_can_be_read` |
| 15 | Fixed for a changed proxy: after a connection that fails, the client is made again and reads the setting. The library cannot read a setup script; using.md says so and what to do | Taken out: `a_proxy_that_was_switched_off_is_noticed` |
| 16 | Fixed | Taken out: `an_account_that_does_not_say_its_address_keeps_the_automatic_backup` |
| 17 | Fixed. The id counts only on the machine it was made on | Taken out: `a_copied_data_folder_does_not_make_two_pcs_one`, after its repair: before, it passed without the fix too |
| 18 | Kept on purpose, so that a PC still knows its own backups after it connects again. PRIVACY.md says so | Taken out: `signing_out_revokes_and_can_delete_the_backups` |
| 19 | Fixed. Rust asks, and the page cannot answer | `the_question_names_the_account_and_what_is_lost`, and Enter, Escape, closing and both buttons in the real app |
| 20 | Fixed. Turns are counted for each host, and one that fails rests | Taken out: `what_failed_is_not_asked_for_again_at_once`; also `a_host_that_does_not_answer_does_not_hold_up_the_other` |
| 21 | Fixed. An upload gets a minute and the time its size needs, and Cancel stops it | Taken out: `an_upload_gets_the_time_its_size_needs_and_not_more`, `a_backup_that_gets_no_answer_can_be_stopped` |
| 22 | Fixed. A search that hangs is given up after 15 s and others do not wait for it | Taken out: `a_folder_that_does_not_answer_holds_nobody_up`, after its repair: before, it only took longer |
| 23 | Fixed. One rule for nicknames, PC names and catalog texts | Taken out: `a_name_is_one_short_line`; also `text_that_does_not_show_what_it_is_is_refused` |
| 24 | Fixed | Taken out: `a_crash_is_written_down_without_what_it_must_not_hold` |
| 25 | Fixed | Taken out: `a_comma_in_a_folder_does_not_end_it_for_explorer`, and Explorer with a real folder |
| 26 | Not changed further. The reason is below | |
| 27 | Needs a real account. What Google writes is below | |
| 28 | Fixed | Reading |

**26, why it stays as it is.** The passphrase, Google's tokens and a decrypted backup are overwritten in memory after use. What is left are the
copies the web view, the system's store and the JSON reader make, which Wishtory cannot reach. Overwriting more would protect nobody: whoever
can read the memory of Wishtory runs as the same person on the same PC. That program can open the history itself, which lies unencrypted on the
disk because the app needs it at every start, and the Credential Manager gives the passphrase to every program of that person. The guide says so
under "Not covered".

**27, what is known now.** Google's guide says a revocation ends the tokens of the whole project, so the other PCs will probably have to sign
in again. Wishtory is ready for that: they go to `expired` and keep their passphrase. Google also says that the hidden folder is deleted when
the app is disconnected in Drive's own settings, not on a revocation. PRIVACY.md and the guide say both. Whether it is so needs a real account.

## Documents

Read sentence by sentence: PRIVACY.md, SECURITY.md, `docs/cloud-backup.md`, and the parts of `using.md`, `linux.md` and `development.md` about
data, network and safety. SECURITY.md and linux.md were true. Changed because they were not true or left something out:

- The label on a backup holds no checksum any more. The checksum and the PC's random number lie in the settings file, and the number outlives
  Disconnect (12, 18).
- Which backups stay (1), the new file name, and what a PC with 0.8.1 does (2). The wait of 45 s, and what happens when the app closes earlier (9).
- What is cut from the log and the crash note (11), the one folder on each picture host (10), Google's email address is also used to notice
  another account (16), every copy made before an upgrade is kept besides the last five.
- What Disconnect does to other PCs, and that the passphrase leaves this PC with it.
- The uninstaller's box. `WISHTORY_DATA_DIR`. The proxy.

**The owner should read PRIVACY.md**, also for the new date. The places it names in the interface (**Delete all saved history** on the Accounts
page) are those of the old interface; whoever finishes the pages must check them.

## The 14 things of the review for a real Windows PC

| # | Here | Left for the owner |
| :--- | :--- | :--- |
| 1 Update from 0.8.1 with cloud backup | No | All: sign-in still there, first backup, old backups listed, one restored |
| 2 Two PCs, one account | No | All |
| 3 Disconnect on one PC | No | All (27) |
| 4 Settings held open by another program | By a test that locks the file on Windows | Nothing |
| 5 Refresh while the game runs | No | All, each game |
| 6 A proxy | By the variable `HTTPS_PROXY`: every request goes through it. Noticing a change: by a test | Windows' own setting, switching it off while Wishtory is open. A setup script is not supported by the library |
| 7 Pictures, also without a network | Yes | Nothing |
| 8 Closing during a refresh, a backup, a first conversion | Backups by tests that stop at every step. The other two are the data core's | A refresh and a backup with a real account |
| 9 Import and export dialogs | Yes | Nothing |
| 10 The window | Second start, maximized, a monitor that is gone | Two monitors with different scaling; whether a flash is seen |
| 11 Disk nearly full, sleep during an upload | No | Both |
| 12 The folder of the safety copies, with a comma | Yes | Nothing |
| 13 Zoom keys, a pasted link not offered again | The zoom command, not the keys | Both, by hand |
| 14 The installer over 0.8.1, and removing the app | No | Both. Leave the box for the application data empty |

Also for the owner: the Credential Manager with a real sign-in. For Linux: which button Enter presses in the question before backups are deleted
(the dialog library offers no choice, and it should be the first one, which deletes), and whether `<link rel=preconnect>` sends a host's name.

## For the interface

- `cloud_sign_out` with `delete_backups` asks by itself. **The page must not ask as well** (wt/settings does it right). When the person says
  no, nothing changes and the status that comes back is not `signed_out`.
- New state `passphrase_undecided`: another passphrase was typed than the saved one and no backup can tell which is right.
  `cloud_set_passphrase` with an empty text keeps the saved one, with `start_over` it takes the new one. wt/settings does not know this state yet.
- New command `cloud_cancel`: stops a backup, a restore or a sign-in. `cloud_cancel_sign_in` still works. wt/settings has no button for it yet.
- The question "Disconnect Google Drive?" in wt/settings should say that only the passphrase opens the backups and that it is gone from this PC.
- The page has no network on Windows, by switches and not only by the content policy. With the development server it has one.
- `window_ready` takes an optional color against the dark flash: `window_ready({ background: '#rrggbb' })`. Without the call the window appears after
  3 s. On Linux `requestAnimationFrame` never fires while the window is hidden and `innerWidth` can be 0.
- Pictures only at `art://localhost/<host>/<path>` (Windows: `http://art.localhost/…`), from `enka.network/ui/` and Paimon.moe's `static/images/`.
- `cloud_sign_in` with an empty passphrase means the saved one. After any cloud error, read `cloud_status` again.
- The shell runs the automatic backup 45 s after a change and every hour; the page calls `cloud_backup_if_due` once at the start.
- `export_file` asks for a place before it can say that there is nothing to export. Do not offer it without pulls.

## Open, on purpose

1. **The last merge of wt/core**, when the director says so. Changed here in its files: `fetch.rs` (`Server`, `request_page`, `is_history_link`,
   `server_of`), `fetch/tests.rs`, `ops/files.rs`, `ops/releases.rs`, `rules.rs`, `app/mod.rs`. In `read_page`, wt/core's `link.quote()` replaces
   `is_quoted_in`.
2. **`ExportSummary`**: `export_file` still returns `true` or `false` until that merge.
3. **A 0.8.1 cloud backup that holds pulls twice** restores 10 pulls instead of 7 until that merge. Test and file wait in `docs/handoff/pending/`.

## The first review (S findings)

Unchanged since the last report except for these. Each was fixed and had a test that failed with the code of 0.8.1, unless said otherwise.

| # | Now |
| :--- | :--- |
| S1 | Closed by 1 and 2 above |
| S2, S3, S5, S8, S9, S10, S14, S15, S16, S18 to S25, P6 | As before: fixed. S20 without hashes and an expiry in the manifest (settled). S24: `ring` stays (settled) |
| S4 | Closed by 3, 4 and 14 above |
| S6 | The data core's |
| S7 | Closed by 8 and 9 above |
| S11 | Closed by 13 above |
| S12 | Fixed by removal: no code copies the game's cache |
| S13 | Tried with a proxy by variable. Windows' own setting is left for the owner |
| S17 | Autofill is off on Windows by configuration. Not tried with a pasted link; the field needs `autocomplete="off"` too |

## Choices to check

- **`windows-sys`** is in the shell's own list again, for Windows only. The dialog library always makes the first button the default, and the
  first button deletes. Rust now calls the same system function as the library, with Cancel as the default. **`windows-registry`** in the core
  reads the id of the Windows installation (17). Both were already in the tree, at the same versions.
- The web view's switches replace the ones wry sets. The one that turns off Edge's own menus is kept; the one that allows sound
  without a click is gone, because the app has no sound.
- Without a network the web view cannot look for a proxy, a certificate or an update of itself. Updates of WebView2 are a program of Windows and
  not of this app.
- `window_ready(background?)` goes beyond the decided command.
