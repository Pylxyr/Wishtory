# SDD ledger — plan: docs/superpowers/plans/2026-12-22-wishtory-rework.md

Base of every track: 5ea08fa. Worktrees: scratchpad/wt/{core,io,ui,scene,tools}, branches wt/*.

## Pre-flight
| Pair | Shared surface | Settled |
| --- | --- | --- |
| R1, R2 | ops.rs, commands.rs, wishtory-api, HTTP helper used by fetch.rs | R1 owns the move; R2 keeps its edits there small and merges onto R1 |
| R1, U1 | types.gen.ts | contract written first; read-only for both, problems are reported |
| U1, U2 | src/lib/scene/Backdrop.svelte | U1 writes a stand-in with the same props; U2's file wins |
| R1, T1 | catalog/rules.json, catalog lint | R1 edits rules.json; T1 lints against the 42f6d6c trait lists |
| T1, U1 | package.json, src/data | T1: catalog scripts, engines; U1: interface deps and scripts. Merge by hand |

Ruling: tracks run in parallel in separate worktrees — the user allowed optimising the process and file ownership is disjoint — cost if wrong: merge work.
Ruling: findings on the loss pool dates (2025-04-09, 2026-04-22) rest on wiki and guide sources, not an official page — cost if wrong: a few outcomes on dated pulls.

## Tasks
R1 dispatched (opus) ae3d17c45f228fc99
R2 dispatched (opus) a349e6def3c0abd4d
U1 dispatched (opus) a2b3a771b8716c8d1
U2 dispatched (opus) a0bb4d0b72370fa43
T1 dispatched (sonnet) a166945deae7a6cc4
Ruling: every finding of every severity must end fixed, declined with a reason, or waiting on the owner; D20, D22, S12-S25 and P6 added to the done lists — the user asked whether all severities are covered — cost if wrong: longer R1 and R2
T1 implemented: 5ea08fa..2fdfb19 on wt/tools; tests re-run by the director (98 node, 70 python, shellcheck, actionlint clean); review dispatched (opus)
Follow-ups for T3 and merge: docs/linux.md:28 and docs/development.md:7 say Node 22; development.md:75 lists materials:update; release_notes.py names crates/wishtory-api; re-measure size budget after merge
Owner setup: environment catalog-signing (main only), move CATALOG_SIGNING_KEY there and delete the repository secret; updpkgsums after each release
2026-12-23 03:11 UTC: usage limit stopped R1, R2, U1, U2 and the T1 review at about 23:01; all files survived; unfinished work scanned (hosts, risky calls, dependencies), nothing odd. R1 had nothing on disk.
Resumed by message: R1, U1, U2, T1 review. Ruling: R2 waits until one of these ends — the critical path is R1 and U1, and R2 has to merge onto R1 anyway — cost if wrong: some idle time
Everyone told to commit after each working step
T1 review (opus): no Critical, 4 Important (fork PR or issue can silence proposals; old commit ships old data under a higher number; allow_missing goes backwards; re-run signs old data), 10 Minor. All four confirmed by reading. Reviewer id ae9c3147535f63081, keep for the re-review.
Ruling: minors enter the fix round too — the user asked for every severity to be handled — cost if wrong: a longer round
T1: fix round 1/5 dispatched to the implementer (findings 1-13); docs part of 14 goes to T3 (docs/linux.md:28, docs/development.md:7 and 75, docs/redesign/BUILDING.md:10)
R2 resumed, with two catalog.rs facts from this review (open_exact prefers the signed copy; write_versioned replaces differing content)
T1: fix round 1 implemented (2fdfb19..b5c83e9); tests re-run by the director; scoped re-review dispatched
T1: fix round 1/5 (13 addressed, 0 open; commits 2fdfb19..b5c83e9), re-review "ready to merge"; merged into claude/blissful-bell-az7t4c and pushed
T1: six new minors M1-M6 (installer restore, lock, errexit in bot-issue.sh, trigger paths, live number 1, advice text) sent back for a last pass
T1: complete (commits 5ea08fa..fa1b936, review clean; M1-M6 read by the director, merged and pushed). Status column filled for T1-T14, T16.
USER INSTRUCTION (2026-12-23): use all UI skills for UI/UX builds and designs, and especially the anti-slop skill as reviewer after all builds. Recorded in .ux-profile.md and the plan section "UI skills".
Ruling: .ux-profile.md written without the setup interview, because the user said to go with what we think is best — cost if wrong: edit one file
Not used: setup-ui-ux-skills (interview), design-handoff, user-research, research-synthesis (nothing to feed them)
2026-12-23 08:10 UTC: second usage limit (stopped about 04:20). Work scanned again, clean. State: core f31df0b + 4 files; io c9f235d + shell work uncommitted; ui 59f4c72 + 36 files (UI skills); scene 91d13c4 clean, needs report.
Resumed: R1 (finish, measure, report), U2 (finish, report), U1 (finish UI skills, report). Ruling: R2 waits for R1, its next step is the merge onto R1 — cost if wrong: idle time
Briefs written: scratchpad/briefs/{page-common,ui-review,code-review}.md. Order after U1: U3, U4, U5, U6 in parallel in own worktrees (ports 1483 to 1486), then U7 (needs Art and Dial from U3).
Note for U3 (seen in WebKitGTK shots): on light, art with dark painted edges (Robin, Raiden) leaves a grey smudge; the mask must fade earlier or by the art's own edge in light mode
USER INSTRUCTION (2026-12-23): "Let me know once all are done and I will review all UI and changes before pushing. remember, all docs and plans are going to stay in local or dev branch, never in main."
=> NO PUSH TO ANY BRANCH until the user has reviewed and said so. Last push was f60fc15. Local commits only from here.
=> No docs or plans in main, history included. Prepare main's change without them (docs/**, .ux-profile.md; ask about README, PRIVACY, src/README.md, and docs already on main that this work makes outdated: releasing.md, game-catalog-updates.md, credits.md; and the 2026-10-24 plan and spec already on main).
=> When all is done: tell the user, give them a way to see every page in every game and mode, and the list of changes. Then wait.
Ruling: R1's 5e542d0 (upgrade drops the Paimon.moe copy of a pull the game also gave) is accepted against the first spec text, with a visible notice (get_upgrade_notice, dismiss_upgrade_notice), an upgrade safety copy outside the "keep five" rule, and a place at the top of the owner's review list — pulls older than a year could never be settled later — cost if wrong: rows restored from the safety copy
U1 or U6 must show UpgradeNotice (contract change by R1).
USER INSTRUCTION (2026-12-23, replaces the earlier no-push rule): "No, you are free to push on your branch, just not in main. And all plan/design docs not necessary for users is not included to push in main"
=> Push to claude/blissful-bell-az7t4c freely. Never to main. Plan and design papers (docs/review, docs/superpowers, .ux-profile.md) never in main; guides users need may go.
U2 implemented (DONE_WITH_CONCERNS): fe6deb6..841fef5 on wt/scene. Open: dark Genshin full redraw 21.0 ms against prototype 18.4 (running 17.5); no real GPU tested; WebKitGTK without GPU may end on the still picture. Review dispatched (opus, port 1492).
USER INSTRUCTION (2026-12-23): design from what a gacha player wants to see (scroll or at a glance, how much detail); research if needed. Research running: 2 haiku web-fetch agents plus own searches. Result goes into the spec before U3 to U7 start.
USER INSTRUCTION (2026-12-23): "always, always, keep in mind 720p to 4k screens. All windowed and fullscreen, and custom window sizes, as well as Ultrawide variants" -> spec section Sizes, plan constraints, UX profile; U1 extended (rem root, 640x480 minimum, container queries, size helper), U2 reviewer told.
Research into players done: spec section "What a player wants to see". Ruling: Overview is one screen, strip of pools over one stage (replaces stacked stages and "never a selector") — evidence: trackers lead with all pools, reviews miss the guarantee, tested in proto/one2.html — cost if wrong: U3 rework only
Ruling: a "pulls saved" number on the Overview, kept in prefs per account, answered by plan_pulls — cost if wrong: remove one field
R2 must: tauri.conf minWidth 640, minHeight 480.
U1 implemented first version (5ea08fa..29d0533, 98 unit, 22 browser checks); size round running, review after that.
R1 implemented: 5ea08fa..2a60ff9 on wt/core, 294 tests (re-run by the director: 294 pass). Two reviewers dispatched (opus): A storage, identity, merge, upgrade, import, export; B odds, analysis, insights, fetch, commands, contract.
R2 resumed: commit, merge wt/core, finish. New for R2: minWidth 640 minHeight 480; `window_ready()` command from the page after first paint, with a 3 s fallback in Rust; cloud_set_passphrase; dialogs.
For U pages/merge: mock needs UpgradeNotice, get/dismiss_upgrade_notice, open_safety_folder; hiddenWhenEmpty must show open empty pools; notice must not offer undo.
For the owner's review list: upgrade settles doubled pulls; restoring that copy changes nothing; first featured 5★ of a history that starts in the middle shows no result; average empty until one run is complete; Departure Warp hidden until used.
U2 review (opus, ae43fea33374341fa): 0 critical, 10 important, 16 minor; "nearly free of slop". Report review/u2-review.md. Fix round 1/5 dispatched to a0bb4d0b72370fa43 with all 26 (FIX_BASE 841fef5).
Ruling: ink is a required list (muted, gold); light gold darkened in the palette by U1; purple and accent text only on panels — cost if wrong: colour values
Ruling: scene at 30 fps when the window has no focus — the game runs beside it — cost if wrong: one constant
U1 also gets: UpgradeNotice in the shell, open_safety_folder, window_ready, mock lists empty open pools.
R1 review A (storage/merge/import, opus aba19ce996831413a): 1 critical, 6 important, 13 minor; review/r1a-review.md. Fix round 1/5 dispatched to ae3d17c45f228fc99, all 20 plus launch-day banner names (FIX_BASE 2a60ff9). Review B (odds) still running on frozen worktree wt/core-review (2a60ff9; remove afterwards).
Ruling: clear/delete/restore during a refresh -> the refresh never writes afterwards (discarded, not half-saved) — the person asked for it to be gone — cost if wrong: one refresh again
Ruling: rows without a record id are saved with an id of our own (finding 18) — losing pulls is worse, content matching settles later doubles — cost if wrong: a rare double until the next refresh
Ruling: stated time zone vs saved account zone -> take the one that agrees with more saved pulls, tie = stated zone, and say so
Ruling: contract: export_file returns ExportSummary {pulls, left_out} | null instead of boolean (finding 19); refresh summary counts removed repeats (finding 10). R2, U1 mock, U6 must follow.
Ruling: no safety copy before an import, it only adds — cost if wrong: add one call
2026-12-23 ~09:07 UTC: third usage limit; resumed 13:15 UTC. Owner asked to move local, then chose to stay in the cloud. State at the stop: core 2a60ff9 (fixes not begun), io f7ec0cc (359 core tests pass), ui 76d83f7 (102 pass), scene 2853b9b = director's commit of unfinished work (74 pass). Scan of the interrupted work: hosts, commands, env, dependencies as expected.
R1 review B (odds/fetch/contract, opus ad76f0227bc6e4090): 3 critical, 7 important, 17 minor; review/r1b-review.md (complete but for one line on speed). Arithmetic matches an independent program on 58,110 pulls. Sent to R1 with A as fix round 1/5.
Ruling: never state more than the saved pulls prove (guaranteed unknown unless proven; replaces "guaranteed: false for empty pools") — cost if wrong: more "not known yet"
Ruling: a plan is for ONE named 5★; Genshin weapons 37.5% then certain — cost if wrong: one probability
Ruling: contract sends banner moments as UTC instants — cost if wrong: interface converts again. U1 must change domain/banners.ts and the mock after R1's round.
If the owner ever runs this version locally: it opens %APPDATA%/app.wishtory.desktop and upgrades it; use a copy or another data folder. Needs a development data folder switch (R2 follow-up).
R2 implemented: wt/io 0aa2837 (359 core + 6 shell tests, clippy Linux and Windows target clean; real app run on virtual screens). Report reports/io.md. Review dispatched (opus), report review/r2-review.md, code read at wt/io, so R2 stays asleep until it ends.
Ruling: window_ready(background?) accepted — measured dark flash gone — cost if wrong: drop one argument
R2 still open: merge R1's fixes, ExportSummary, 0.8.1 cloud backup test (scratchpad/io-tmp/pending), and new: a data folder switch (WISHTORY_DATA_DIR in every build; debug builds use their own folder, picture cache, window state and credential entries) so that nobody's real history is touched when trying a build.
For the owner's review list: PRIVACY.md changed (crash note, picture folder, unencrypted backup label with the PC's name, safety copies after deleting); import takes .json only.
U1 implemented incl. sizes, gold, notice, window_ready: 5ea08fa..93a86a6 on wt/ui (102 unit, 30 browser checks). Review dispatched (opus, port 1493), report review/u1-review.md. Page builders U3 to U6 wait for it.
At merge: Backdrop ink becomes readonly string[]; scene must cope with a 0x0 canvas; keep U1's web:test and core's types: scripts; types.gen.ts take core/io; src/README.md is a guide for builders -> ask or leave out of main.
R2 review (opus a5180de5c4726ba52): 2 critical, 5 important, 21 minor, plus O1 for R1; review/r2-review.md. Fix round 1/5 dispatched to a349e6def3c0abd4d with all 28 and WISHTORY_DATA_DIR (FIX_BASE 0aa2837). O1 sent to R1.
Correction: the director's retention rule was too weak (largest over all PCs may be another account). New rule: keep every own backup with more pulls than each newer own one.
Ruling: new backups get a name 0.8.1 does not match — 0.8.1 deletes all but the newest 5 of that name, whoever made them — cost if wrong: PCs still on 0.8.1 do not see new backups
Ruling: no checksum in the open label; remembered locally — cost if wrong: one extra upload
Ruling: deleting all cloud backups is asked by Rust in a native dialog, once; U6 must not ask again
For the owner: list of 14 things to try on a real Windows PC, in order of risk, at the end of review/r2-review.md.
U1 review (opus a3e79771cc96128b8): 0 critical, 17 important, 22 minor; "nearly free of slop"; review/u1-review.md. Fix round 1/5 dispatched to a2b3a771b8716c8d1 with all 39 (FIX_BASE 93a86a6) plus shared parts.
Ruling: Star Rail's cut corner comes back; five changes so that the games differ outside the Overview — spec "Three worlds, not three colour themes" — cost if wrong: games.css
Ruling: Zenless says S-Rank and A-Rank everywhere, the others 5★ and 4★ — players' own words — cost if wrong: info.r5
Ruling: U3 starts now on wt/overview (from 93a86a6) with Dial, MiniDial, Art, stage.ts only; the page itself after U1's fixes are merged — cost if wrong: small merge
Rail 80 px (5rem) accepted instead of 76.
Fourth usage limit 2026-12-23 ~14:00 UTC; resumed 2026-12-24 01:05 UTC after a container restart. Interrupted work scanned (clean) and saved by the director: core d271349, io 7cead4e, ui 4e63a5a, overview ad466b4 (unfinished), scene 7075e8b (agent's own commit, art final, sweeps and report to redo). Backup of all branches: scratchpad/backup/wishtory-work.bundle (needs 5ea08fa), sent to the owner.
Ruling: at most three or four Opus agents at once, so that one usage window lasts; R2 waits for U2's end — cost if wrong: some idle time
R1 contract final for round 1: wt/core 8abf945 (328 tests by its report); explained in scratchpad/reports/contract.md; sent to U1 (client, mock, banners.ts) and U3 (at_least on the dial). R2 must merge get_banners args and ExportSummary.
U3 part 1 done: wt/overview 2661e56 (Dial, MiniDial, Art, stage.ts; 122 tests by its report; reports/overview.md). Director looked at 1080p, 480p, 4K, dials: approved. Merge after U1's first hand-back; Gallery counterOf(pool) twice. Open for part 2: test for the art's quick change back, measureArt with the figure's centre, dial larger at 4K, WebKitGTK.
Briefs ready: briefs/u4.md (Opus), u5.md (Opus), u6.md (Sonnet, forms on a finished kit); dispatch after U1's hand-back and the merge. At most four at once.
U1 fix round 1, first half: 835cb30 (findings 1-7, 12-17, 21, 24, 28, 32, 35, 38, 39 + five "three worlds" changes + contract; 127 unit tests, 43 browser checks by its report). Open: 8-11, 18-20, 22, 23, 25-27, 29-31, 33, 34, 36, 37 -> second half after the page builders' start, then scoped re-review by a3e79771cc96128b8.
U2 fix round 1 done: d25ffce (26 findings, 89 tests by its report). Re-review by ae43fea33374341fa still to dispatch.
Base joined by the director: wt/base d4a4edd = wt/ui 835cb30 + wt/overview 2661e56 + wt/scene d25ffce. Run by the director: svelte-check 0 errors 2 warnings, 232 of 236 unit tests (4 measure tests clash with the shared setup -> U2 fixes on wt/base), build ok, all browser checks pass.
Dispatched: U3 part 2 (a6f7e043fc8de01a1, wt/overview), U4 (Opus, wt/history, 1484), U6 (Sonnet, wt/settings, 1486). wt/insights ready for U5 (briefs/u5.md), waits for a free place. R2 waits too.
Ruling: Zenless W-Engine copies are "Overclock" (two guides, no official page found) — owner may correct it — cost: one word in games.ts
OWNER 2026-12-24: Zenless W-Engine duplicates = Overclock, shown as stars, 1 copy = 1 star, same as Genshin refinement (max 5). Sent to U4; spec and plan updated.
wt/base ca79b87: 236/236 tests, 0 warnings (run by the director). R2 resumed (rest of fix round 1, WISHTORY_DATA_DIR, no core merge yet). U3 told to call measureArt -> scenery.light (nothing did) and heat of the pool on stage. Scene re-review still to dispatch (ae43fea33374341fa); show it pity-0-and-1-zenless.png (three rings: printed sun or Wi-Fi?).
PAUSED by the director (owner: near the 5-hour limit). Asked to commit and hand back: R1 ae3d17c45f228fc99 (wt/core), R2 a349e6def3c0abd4d (wt/io), U3 a6f7e043fc8de01a1 (wt/overview), U4 a9213af91e03d1e85 (wt/history), U6 a0beb17e73c0e43bb (wt/settings). Resume each by message after the reset. Not started: U5 (briefs/u5.md, wt/insights at ca79b87), U1 second half (a2b3a771b8716c8d1), scene re-review (ae43fea33374341fa), U7.
Handed back at the pause (2026-12-24 01:58 UTC):
- R1 wt/core a9e1374 unfinished: all code fixes of B, safety copies, A2 A12 A16 done; 341 tests at aa096a7; found and fixed: ten-pull saved twice after Paimon then id file. Next: longer random histories, tests for A4 A6-A9 A14 A17 A19 B20 and gaps, clippy, speed, report. Merge note: wt/io read_page must use link.quote(), is_quoted_in is gone.
- R2 wt/io 7364449 unfinished: d85815d, 889c4bd checked; 5, 19, WISHTORY_DATA_DIR not fully tested. Next: full tests, Windows lints, two copies side by side, delete dialog, papers sentence by sentence, reason for 26, table. Then the core merge.
- U3 wt/overview 633c37c: page done by eye 640x480 to 5120x1440; next: repo tests, WebKitGTK, 0/1/50,000 pulls, contrast, build, e2e, ux-audit, report.
- U6 wt/settings 5e258ec: four pages built; next: all sizes, 50k, contrast, anti-slop, report. Needs wt/base ca79b87 merged.
- U4 wt/history 6b7d313: History unfinished, Collection not started or partly; hand-back pending.
U4 handed back: wt/history 6b7d313, History works, 251 tests; 50k keys median 6-10 ms but up to 107 ms on a busy machine -> measure again when quiet; Collection still a stub (rules exist). All five are paused; nothing runs. Waiting for the owner's answer: resume by itself after the reset, or on their message.
