# Joining the parts, and the end

## Merging

1. `wt/ui`, which holds `wt/base` and the finished Overview, into the pages, each page after its review. Then `wt/core`, then `wt/io`.
2. `types.gen.ts` comes from `wt/core`; regenerate it at the end. `export_file` answers `ExportSummary | null`, `get_banners` takes the game and the time zone.
3. `wt/io`'s `read_page` must use `link.quote()`; `is_quoted_in` is gone in `wt/core`. Expect conflicts in `fetch.rs`, `fetch/tests.rs`, `ops/files.rs`.
4. `package.json`: keep `web:test` (vitest run) from the interface, the `types:` scripts from the core, and what tooling changed on the dev branch.
5. `docs/handoff/pending/` holds the test for backups made by 0.8.1 with doubled pulls (`cloud_tests.rs`, `testdata/`). It goes in with the merge of core and io, and must restore 7 pulls, not 10.
6. `src/README.md` is a guide for builders. Keep it out of `main` or ask the owner.
7. Check after the merge: "Overclock" everywhere, one `.gitignore`, the smallest window 640 by 480 in `tauri.conf.json` (only `wt/io` has it so far).

## After the pages

1. The refresh and the reveal ([u7.md](briefs/u7.md)), then the tests of the whole app and the documents for users (tasks T2 and T3 of the plan). Nobody runs `e2e/real.mjs` before it is repaired: it opens the real history.
2. The Status column of `docs/review/2026-12-22-full-review.md`: T1 to T14 and T16 are filled; T15, T17 and all D, P, F and S rows are empty.
3. One last review of the whole app by [review.md](briefs/review.md), with `hallmark audit` on every screen; findings in `docs/review.md`; corrected once and looked at once; tests, build, pictures at desktop sizes.
4. The real app on Windows with a new empty data folder, speed.
5. `docs/summary.md`: done, partial, missing; results; open issues.
6. Tidy up: the worktree `review-core`, `refs/backup/*`, the test folders `wishtory-uigf-*`, `wishtory-cloud-*` and `wishtory-release-*` in the user's Temp. Look before removing.
7. Tell the owner it is ready: pictures of every page, three games, dark and light, several sizes, and a list of changes. Prepare a change for `main` without the papers, checked with `git log --name-only`. Wait for their review.

## To tell or ask the owner then

- Upgrading settles pulls that were saved twice; the file from before is kept. The first featured 5★ of a history that starts midway shows no result. Averages stay empty until one full run. The Departure Warp is hidden until used.
- New cloud backups are invisible to 0.8.1, because 0.8.1 would delete them: update every PC first.
- PRIVACY.md changes: safety copies, crash note, picture folder, a readable label with the PC's name on backups.
- The gold of light mode looks bronze. `docs/superpowers` on `main` still has the older October plan and spec: remove them there too?
- 14 things to try on a real Windows PC, by risk: end of `review/r2-review.md`.
- On GitHub: an environment `catalog-signing` that allows only `main`, with `CATALOG_SIGNING_KEY` moved there and the repository secret deleted; a dry run of the Release workflow after merging; `updpkgsums` in
  `packaging/arch/wishtory` after each release.
