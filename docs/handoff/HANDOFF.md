# Handover: the Wishtory rework moves from the cloud to the owner's PC

Written 2026-12-24, about 02:10 UTC, by the session that directed the work so far. The builders and reviewers of that session do not exist any more. What they knew is in
the code, in `reports/` and in `review/`. Paths: `WORKTREES/` is where you put the worktrees, `SCRATCH/` was a temporary folder that is gone.

## What the owner wants

The owner is a player of all three games, and wants an "optimized, better, enhanced, and improved app and codebase". Their standing instructions:

1. You are main strategist, planner and director. Subagents do the work: Opus for complex coding, Sonnet for easy to medium easy, Haiku for searching; you may optimise that. Follow the official
   prompting guidelines for the current models (skill `claude-api`, `shared/prompt-audit.md` and `model-migration.md`).
2. Full freedom over architecture. "just go with what you think is best": decide look, layout and process yourself, without approval gates.
3. Beautiful, no stutter in the interface. Endless and complex animations are welcome.
4. Search with ripgrep, never grep, also in the briefs of subagents. Use the latest functions, crates and APIs; look up changelogs for what is newer than your training.
5. Every finding of the review is handled, high, medium and low: fixed with proof, not fixed with a reason ("low" is no reason), or waiting for the owner.
6. Use all UI skills for every UI build and design, and the anti-slop skill as reviewer after every UI build. The owner's PC has more UI skills than the cloud had: look at what is there first.
7. Design from the player: what does a gacha player want to see, at a glance, without scrolling far?
8. "always, always": 720p to 4K, windowed, fullscreen, custom window sizes and ultrawide.
9. Push freely to `claude/blissful-bell-az7t4c`, **never to `main`**. No pull request unless the owner asks. The owner reviews all UI and changes when everything is done, before anything reaches `main`.
10. Plans, design papers and this folder never reach `main`, history included (`docs/handoff/`, `docs/review/`, `docs/superpowers/`, `.ux-profile.md`). Guides that users need may.
11. Zenless: a W-Engine upgraded with a duplicate is "Overclock", shown as stars. 1 copy is 1 star, the first duplicate makes 2, up to 5. The same as Refinement in Genshin.

Commit messages end with the attribution lines your own session is told to use. Name no model in anything that is pushed. Never commit `catalog/catalog-signing-key.pem` or `.env`.

## Do not touch the owner's real pull history

The owner may have Wishtory installed. The app opens the system's data folder (`app.wishtory.desktop`), and the new core upgrades the database there.
- Interface work runs on the mock in a browser and is safe.
- Only `wt/io` knows a data folder of its own: debug builds use `app.wishtory.desktop.dev`, and `WISHTORY_DATA_DIR` names any other (`crates/wishtory-core/src/place.rs`). It is not fully tested.
- So never start the real app from the dev branch, `wt/core` or another branch without `wt/io`. With `wt/io`, set `WISHTORY_DATA_DIR` to a new temporary folder all the same.
- For a test with real data, ask the owner first and work on a copy.

## Setting up

1. `git fetch origin claude/blissful-bell-az7t4c`, check it out in the owner's clone. Look at `git status` first: if the owner has changes of their own there, use a new worktree or clone instead.
2. Get the working branches out of the bundle, then check them against the table below:
   `git fetch docs/handoff/work.bundle "refs/heads/wt/*:refs/heads/wt/*"`
3. One worktree per branch, outside the clone, for example in a folder `wishtory-wt` beside it. `wt/insights` starts at `wt/base`.
4. The ledger: copy `docs/handoff/progress.md` to `.superpowers/sdd/2026-12-22-wishtory-rework/progress.md` (git-ignored) and go on there. It holds every ruling.
5. Tools: Rust as in `rust-toolchain.toml`, Node 22.18 or newer, ripgrep, Python 3, on Windows the Visual Studio C++ build tools and WebView2. `npm ci` in each worktree, `npx playwright install chromium` once.
   Ask the owner before installing something on the system. Shell lines in the notes are for Linux; on Windows use Git Bash or translate them. Keep line endings LF.
6. The PC has a Ryzen 7 5700X (8 cores, 16 threads) and 32 GB of memory. Three or four Rust builds at once are fine, each worktree with its own `target`. Measure speed only while nothing else runs.
   The owner's 5-hour usage limit is the scarce thing: at most three or four Opus agents at once, and commit after each step. The limit stopped the work four times so far.

## Where each branch stands

| Branch | Commit | State | Next |
| :--- | :--- | :--- | :--- |
| `wt/core` | `a9e1374` | Data core. All code fixes of review B, the safety copies, and A2, A12, A16. 341 tests passed at `aa096a7`; only 92 ran at the tip | Longer random histories; tests for A4, A6 to A9, A14, A17, A19, B20 and gaps between sources; clippy, all checks, speed, `reports/core.md`; re-review of A and B |
| `wt/io` | `7364449` | Network, cloud, catalog, shell. Most of the 28 findings of `review/r2-review.md`. The tip (5, 19, data folder) is not fully tested | Full tests, Windows lints, two copies side by side, delete dialog in the real app, PRIVACY, SECURITY and guides sentence by sentence (18, 2, 9), reason for 26, table in `reports/io.md`; then merge `wt/core`; re-review |
| `wt/ui` | `835cb30` | Foundation, already in `wt/base`. Half of the findings of `review/u1-review.md` | 8 to 11, 18 to 20, 22, 23, 25 to 27, 29 to 31, 33, 34, 36, 37, on top of `wt/base`; decisions below; re-review |
| `wt/scene` | `d25ffce` | Backdrop, finished, already in `wt/base` | Re-review of the 26 findings of `review/u2-review.md`; do three gold rings in Zenless at high pity look like a Wi-Fi sign? |
| `wt/base` | `ca79b87` | Foundation, dial, art and backdrop joined. 236 of 236 unit tests, no warnings, all browser checks: run by the director | Base for every page |
| `wt/overview` | `633c37c` | Overview page built, checked by eye from 640x480 to 5120x1440; stands on `d4a4edd` | Merge `wt/base`; tests in the repository (heat, quick change back of a picture, a banner that ends while open, sizes, keyboard), WebKitGTK, 0, 1 and 50,000 pulls, contrast, build, `e2e:shell`, ux-audit, `reports/overview.md`; review |
| `wt/history` | `6b7d313` | History works, Collection is a stub with its rules; stands on `d4a4edd` | Merge `wt/base`; `briefs/u4.md`; measure filtering again on a quiet machine (median 6 to 10 ms, but up to 107 ms while others worked); review |
| `wt/settings` | `5e258ec` | Import and export, Accounts, Settings, About built; stands on `d4a4edd` | Merge `wt/base`; all sizes, 50,000 pulls, contrast, anti-slop, `reports/settings.md`; `briefs/u6.md`; review |
| `wt/insights` | none | Not started | `briefs/u5.md` (Opus) |

What the builders say they checked is their word; the table says where the director ran it. Not tested anywhere: Windows with WebView2, a real graphics card, real game and Google servers, a screen reader.
The owner's PC can close the first two.

## How the work goes

- Skill `superpowers:subagent-driven-development`: one builder per task in its own worktree, an independent reviewer after it (`briefs/ui-review.md`, `briefs/code-review.md`), a fix round, a scoped re-review, a line in the ledger. At most 5 rounds.
- A new builder for a half-finished branch gets: its brief, its report, its review, the row above, and the last commits. `briefs/page-common.md` holds for every page. Give every agent its model by name.
- Contract between core and interface: `reports/contract.md`.
- Slow checks run in parallel; own measuring scripts take about a minute.

### Decisions already made for the second half of the foundation fixes

- 8 and 9: success is a toast. One strip at a time, the most urgent first, the others behind "2 more", one line high on a wide window. An unread error is never pushed out.
- The rest as the review proposes, or with a better reason. Keep its list "Good, and not to be lost".

### Merging

1. `wt/base` into the pages, each page after its review. Then `wt/core`, then `wt/io`.
2. `types.gen.ts` comes from `wt/core`; regenerate it at the end. `export_file` answers `ExportSummary | null`, `get_banners` takes the game and the time zone.
3. `wt/io`'s `read_page` must use `link.quote()`; `is_quoted_in` is gone in `wt/core`. Expect conflicts in `fetch.rs`, `fetch/tests.rs`, `ops/files.rs`.
4. `package.json`: keep `web:test` (vitest run) from the interface, the `types:` scripts from the core, and what tooling changed on the dev branch.
5. `docs/handoff/pending/` holds the test for backups made by 0.8.1 with doubled pulls (`cloud_tests.rs`, `testdata/`). It goes in with the merge of core and io, and must restore 7 pulls, not 10.
6. `src/README.md` is a guide for builders. Keep it out of `main` or ask the owner.

## What comes after the pages

1. U7, refresh and the 5★ reveal (Opus), when Overview is merged. Then T2, tests, and T3, documents (Sonnet; Node version in `docs/linux.md`, `docs/development.md`, `docs/redesign/BUILDING.md`; `docs/development.md` still describes the old layout).
2. Fill the Status column of `docs/review/2026-12-22-full-review.md`: T1 to T14 and T16 are filled; T15, T17 and all D, P, F and S rows are empty.
3. `ui-ux-behaves:walkthrough` and `audit`, a last anti-slop review of the whole app, a whole-branch review on Opus, your own look at every page and size, the real app on Windows, speed.
4. Tell the owner it is ready: pictures of every page, three games, dark and light, several sizes, and a list of changes. Prepare a change for `main` without the papers, checked with `git log --name-only`. Wait for their review.

### To tell or ask the owner then

- Upgrading settles pulls that were saved twice; the file from before is kept. The first featured 5★ of a history that starts midway shows no result. Averages stay empty until one full run. The Departure Warp is hidden until used.
- New cloud backups are invisible to 0.8.1, because 0.8.1 would delete them: update every PC first.
- PRIVACY.md changes: safety copies, crash note, picture folder, a readable label with the PC's name on backups.
- The gold of light mode looks bronze. `docs/superpowers` on `main` still has the older October plan and spec: remove them there too?
- 14 things to try on a real Windows PC, by risk: end of `review/r2-review.md`.
- On GitHub: an environment `catalog-signing` that allows only `main`, with `CATALOG_SIGNING_KEY` moved there and the repository secret deleted; a dry run of the Release workflow after merging; `updpkgsums` in
  `packaging/arch/wishtory` after each release.

## The files here

| File | What it is |
| :--- | :--- |
| `progress.md` | The ledger: every ruling with its reason |
| `briefs/` | Assignments for builders and reviewers |
| `reports/` | What each builder did and checked; `contract.md` explains the data types |
| `review/` | The independent reviews, with the task each was measured against |
| `model/` | The working model of the Overview |
| `pending/` | The 0.8.1 backup test |
| `work.bundle` | The working branches, on top of `5ea08fa` |

The design is `docs/superpowers/specs/2026-12-22-wishtory-rework-design.md`, the plan `docs/superpowers/plans/2026-12-22-wishtory-rework.md`, the profile for all UI work `.ux-profile.md`.
