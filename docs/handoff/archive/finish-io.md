# Finish the network, cloud, catalog and shell track

You take over the part of Wishtory that talks to the outside: the games' history servers, cloud backup in the person's own Google Drive, the signed game data, and the Tauri shell around the window. A lost pull history, a leaked
history link (it carries a login key), a lost backup passphrase or a promise in PRIVACY.md that is not true are the worst things that can happen here. An earlier builder fixed most of an independent review's findings
and stopped before everything was tested. And for the first time this track runs on a real Windows PC, which is where most people use the app.

Read, in this order: `this-pc.md` (beside this file); Task R2 and the Global constraints in `docs/superpowers/plans/2026-12-22-wishtory-rework.md`; `docs/handoff/reports/io.md`; `docs/handoff/review/r2-review.md` (28 findings);
the lines about R2 in `docs/handoff/progress.md`, which hold rulings that are settled. Then `git log 0aa2837..HEAD` in your worktree `D:/wishtory-wt/io` (branch `wt/io`, 7364449), whose last commit is marked unfinished.

What is left:
1. The unfinished commit: findings 5 and 19 and the data folder of its own (`WISHTORY_DATA_DIR`, `crates/wishtory-core/src/place.rs`). Read it as a reviewer first. The folder is what keeps test runs away from the owner's real history, so prove it
   before you start the app: every path, the single-instance lock, window state, web view data, pictures and credential entries.
2. Then run the real app on Windows, with `WISHTORY_DATA_DIR` always set to a new empty folder: two copies side by side with a folder each, a second start of the same one, the window's size and place, the dialog that asks before cloud backups are
   deleted, import and export dialogs, pictures through `http://art.localhost`, a page that tries to leave its address, the crash note. Check the time stamps of the owner's folder before and after without opening its files.
   Use no real account: no Google sign-in, no game server, no history link. What needs one goes on the list for the owner.
3. Each of the 28 findings: fixed with a test that can fail, or not fixed with a reason that would convince the owner ("low" is no reason). 26 needs its reason. Put the table into the report.
4. `PRIVACY.md`, `SECURITY.md` and the guides in `docs/` that you touch, sentence by sentence against the code (findings 2, 9 and 18 among them). A sentence that is not true is changed, or the code is.
5. All checks of the project on Windows, warnings denied. A baseline ran on 2026-12-24; its result is in your task message.
6. Bring `reports/io.md` up to date: what holds now, which of the 14 things at the end of the review you could try here and what happened, and which are left for the owner.

Do not merge `wt/core` yet. It is being finished at the same time, and the director tells you when. `fetch.rs`, `ops.rs` and `db.rs` belong to it: keep changes there small.
