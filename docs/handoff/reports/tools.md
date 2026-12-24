# Tooling, release and catalog fixes: report

Branch `wt/tools`, 10 commits on top of 5ea08fa. Nothing was pushed, published or opened. No file under `src/` (except `src/data`), `e2e/`, `crates/` or `catalog/` changed.

## Final checks (run in the worktree)

| Command | Result |
| :--- | :--- |
| `npm run catalog:test` | tests 98, pass 98, fail 0, skipped 0 |
| `python3 -m unittest discover -s scripts -p "test_*.py"` | Ran 70 tests, OK |
| `npm run catalog:lint` | Catalog and banner list are fine. |
| `shellcheck packaging/linux/install.sh scripts/*.sh` | exit 0 |
| actionlint | exit 0, no output |
| `npm run web:test` | pass 11, fail 0 |
| `cargo test --locked -p wishtory-core` | 238 passed, 0 failed, 1 ignored (first result line) |
| `npm run build` + size check | JS 54757 of 63000 bytes gzip, CSS 9895 of 11400 |

`npm audit --audit-level=moderate`: 0 vulnerabilities. `cargo-audit` 0.23.0 (the downloaded release binary): 4 allowed warnings, no failure.

## Items

- **T1** `catalog-release.yml` has a `test` job (catalog lint, catalog tests, Python script tests, `cargo test -p wishtory-core`); `publish` needs it. I run the whole core crate, not only tests named "catalog", because these feeds also include rules and banners that other modules test.
- **T2** Both jobs require `refs/heads/main`; a `wrong-branch` job fails with a message elsewhere. `publish` uses `environment: catalog-signing` and still reads `secrets.CATALOG_SIGNING_KEY`.
- **T3** `fetch-published.sh` stops when the release exists but lacks any of the four envelopes, with three tries and a time limit. Recovery: a new `allow_missing` input, described in the docs. This also stops `release.yml` in that state, which I consider right.
- **T4** GitHub Models and `models: read` removed. The Claude request has no temperature, `output_config: {effort: "low"}`, `max_tokens` 16000, model `claude-sonnet-5-6`; any `stop_reason` other than `end_turn` falls back. A cut-off reply from the OpenAI-compatible service falls back too. Not sent to the real API (paid). I did not add server-side `fallbacks`.
- **T5** `release.yml`: a `guard` job pins the commit and requires it on main when publishing; `ci.yml` is called (new `ref` input) unless the caller just ran it. The separate Rust and svelte-check steps are gone from the Windows build. A dry run now runs all of CI as well.
- **T6** Closed proposals: the PR body carries a fingerprint of the changed entries; a closed PR or closed "ready for review" issue with it suppresses the candidate. One issue "Scheduled catalog check failed" for merge conflicts, unreadable sources and other failures of scheduled runs; closed on the next success. Each game and each Paimon.moe banner list is handled on its own. Timeout and three tries on upstream requests.
- **T7** `engines.node` ">=22.18", `.node-version` 26 read by all workflows, `install.sh` uses both.
- **T8** Fixed as listed. `npm ci` still replaces an existing `node_modules`; it is kept afterwards, not deleted.
- **T9** New `scripts/stamp-catalog.mjs`, used by `install.sh` (which restores the checkout's catalog files afterwards) and both PKGBUILDs. **One deliberate difference from `release.yml`:** a file that differs from the published one gets published+1 only if its `generated_at` is later; an older checkout keeps its own number, so the app downloads the newer data instead of being outranked by stale bundled data. A hand edit that does not move `generated_at` and is not yet published counts as older. It believes only signed envelopes. A dry run against the live release gave catalog 8, banners 16, rules 3, manifest 10 (the checkout had 7, 5, 1, so unstamped builds are affected today). Arch `_tag` is now 0.8.1 with the checksum of the v0.8.1 archive I downloaded; `bump_version.py` moves `_tag`; the checksum comment says to run `updpkgsums`.
- **T10** Farming data, script, tests, npm script, workflow steps, automerge special case and credit removed.
- **T11** `update-catalog.mjs` rebuilds `icons.json`; run against live Enka and committed: Genshin icons 146 to 386 entries, element names 75 to 131, Zenless 171 unchanged, no existing value changed.
- **T12** Commit subjects go through `plain()` in `release_notes.py`; upstream names and change notes go through `scripts/markdown.mjs` (same rules).
- **T13** `docs/releasing.md` corrected.
- **T14** Concurrency groups, Playwright cache, upload of `e2e/out/` on failure, `persist-credentials: false` where nothing is pushed, prebuilt cargo-audit with a checksum, npm audit, Dependabot groups and `rust-toolchain`, size budget (15% above the build after the icons change), release secrets on the build step only. `catalog:test` and `web:test` now find files by pattern.
- **T16** Documented the known data gaps in `docs/game-catalog-updates.md` (checked: no item has aliases; few `featured_4`; Star Rail starts 2025-08, Zenless 2024-07). No data changed.
- **T15, T17** were not assigned (only the test-file pattern part of T15 is done, through T14).

## Choices and other changes

- `scripts/lint-catalog.mjs` also refuses unknown fields, duplicate ids, wrong kinds and rarities. It treats Zenless `-rescreening` / `-reverberation` entries as their own channel for the overlap check.
- A value the released app refuses is now left out of the catalog (or the old entry kept) with a warning in the report, where before the whole update failed.
- Automerge now allows `src/data/icons.json` alongside catalog and manifest; without that almost every new item would wait for a person. It does not check that the table changed only by additions.
- `bump_version.py` accepts 2 or 3 `wishtory*` entries in `Cargo.lock`, so deleting `crates/wishtory-api` does not break releases.
- New files: `scripts/{net,markdown,lint-catalog,candidate-fingerprint,check-bundle-size,stamp-catalog}.mjs` with tests, `scripts/test_install_sh.py`. No new dependency. One new action: `actions/cache` v6.1.0, pinned by the hash from `git ls-remote`.

## Not tested, assumed, or worth knowing

- **No workflow ran on GitHub.** actionlint passes and some shell blocks have tests; the new jobs, the failure-issue steps, the environment, the reusable-workflow call with `ref`, the cache and Dependabot config are untested there.
- I assumed `gh pr list --state closed` may include merged PRs and filter by `state == "CLOSED"`.
- PRs closed before this change carry no fingerprint, so such a proposal can come back once.
- The PKGBUILDs were only syntax-checked (no `makepkg` run); no real installer run, only the stubbed test. `install.sh` was not tried on ARM.
- The local catalog update got 403 from api.github.com (anonymous, through this machine's proxy) for the Paimon.moe character list; the other sources worked.
- The size budget is measured on the current `src/`, which others are rewriting: re-measure after merging.

## Left for others (files I was told not to touch)

- `docs/linux.md` line 28 and `docs/development.md` line 7 still say Node.js 22 or newer (it is now 22.18), and `development.md` line 75 still lists `npm run materials:update`, which no longer exists.
- `release_notes.py` still names `crates/wishtory-api` in its area list and API-function detection; if that crate is deleted, update `_API_FILE` and its tests. I left it, as the new location is not known to me.
- If the app's About page lists the farming credit, it should drop it (my search of `src/` for "farming" and "materials" found nothing).

## What the owner has to set up on GitHub

1. Settings, Environments, `catalog-signing`: allow only branch `main` (optionally required reviewers).
2. Add `CATALOG_SIGNING_KEY` as a secret of that environment and **delete the repository secret**. Until then a workflow on any branch can still read the key.
3. After each release: run `updpkgsums` in `packaging/arch/wishtory` and commit.
4. Branch protection and the "allow Actions to create pull requests" setting are as before.
5. The repository variables `AI_*` and secret `AI_API_KEY` are only needed for a non-Claude service; nothing to do for the removed GitHub Models.

# Review fixes (2026-12-23)

Seven more commits on top of 2fdfb19 (4250584 to b5c83e9). Nothing pushed, nothing written to GitHub. All 13 findings held; none was rejected.

Final run: `catalog:test` 107 of 107; Python script tests 100, OK; `catalog:lint` fine; shellcheck exit 0; actionlint exit 0; `web:test` 11 of 11. `cargo test` not rerun (no crate changed).

For 1, 2, 3, 4, 7, 8, 9, 11 and 12 the test was run and seen to fail before the fix (10 and 13 too). The tests for 5 and 6 were also written first and failed. All pass now.

| # | Change | Test (all pass) |
| :-- | :--- | :--- |
| 1 | PR lookups accept only `isCrossRepository == false` (list limit 100, so fork PRs do not crowd ours out). Every issue lookup goes through the new `scripts/bot-issue.sh`: REST, author `github-actions[bot]`, exact title, paginated. | `test_catalog_workflow.py`: `test_a_stranger_cannot_answer_for_a_person`, `test_a_fork_does_not_stand_in...`, `AutomergePr`, `OpenPr`, `BotIssue` (also fails if a workflow uses `gh issue list` or an unfiltered PR lookup) |
| 2 | `release.yml` runs `fetch-published.sh`, then `stamp-catalog.mjs --published`, which checks signatures. A missing file still stops the job. | `stamp-catalog.test.mjs`: "the release build reads the downloaded files...", "release.yml stamps with this script..." |
| 3 | `prepare-catalog.mjs` publishes a lost feed at the manifest's component number plus one, or higher. `changelog.mjs` refuses a lost manifest without `manifest_min`. I added a second input, `feed_min`, for a feed and the manifest both missing, where nothing published gives the number. | `prepare-catalog.test.mjs` (2), `changelog.test.mjs` (1), `SignStep` (runs the workflow step with a throw-away key) |
| 4 | Before signing, the publish job fetches main and stops unless `HEAD:catalog` equals it. | `OnlyCurrentMain` (3, temporary repositories) |
| 5 | The conflict report removes the proposal line from the open PR. | `ConflictReport` |
| 6 | New `report` job in `catalog-release.yml` (`contents: read`, `issues: write`, no environment or key) opens or updates "Publishing the game catalog failed" and closes it on success. A cancelled job counts as failed. | `PublishFailureIssue` (3) |
| 7 | `www.` after `_` or `*` removed; `&` escaped (not twice); `markdown.mjs` breaks `#12`, `owner/repo#1` and `GH-7`; `release_notes.py` breaks only `owner/repo#1`. | `markdown.test.mjs` (3), `ReferencesAndEntities` (3) |
| 8 | Differing data that is not newer is numbered below the published one, the manifest too. If the published number is 1, it gets 1, which still lets the download win. | `stamp-catalog.test.mjs`: "older data never keeps a number..." |
| 9 | Originals and stamped copies wait in `.wishtory-catalog-before/` (git-ignored), are restored first thing, and never over a file changed since. Stamping happens in a copy first. | `test_install_sh.py`: hard kill with and without `--keep-build`, changed file |
| 10 | A failed copy back is reported; the backup is kept and clean-up continues. | `test_a_failed_restore_is_reported...` |
| 11 | Automerge holds any changed or removed value in `icons.json`. It reads files, not arguments (128 KiB limit per argument; my first version would have held everything once the table grew). | `AllowedFiles` (3 new) |
| 12 | Up to five rounds, 15 s apart, before a file counts as missing or a download as failed. | `test_an_upload_in_progress_is_waited_for` |
| 13 | A pre-release leaves `_tag`, and `--check` does not require it then. | `test_a_pre_release_leaves_the_arch_package_alone` |

Docs updated where they describe this: `docs/game-catalog-updates.md`, `docs/releasing.md`.

## Not tested, or to know

- No workflow ran on GitHub. In particular the `report` job's conditions and the fetch with `gh auth git-credential` are untried there.
- The REST author login `github-actions[bot]` was checked against the real repository (read only). The `isCrossRepository` field could not be: this session has no GraphQL.
- A live read-only run of the new stamping accepted the published signatures (catalog 8, banners 16, rules 3, manifest 10).
- A hand edit that does not move `generated_at` counts as older data. A release cut before that edit is published therefore uses the published data until the publish finishes.
- `install.sh` was run only with stubbed tools.

# Last pass (2026-12-23)

Three commits on top of b5c83e9 (e6edc4e, 2250767, fa1b936). Nothing pushed, nothing written to GitHub.

Final run: `catalog:test` 108 of 108; Python script tests 107, OK; `catalog:lint` fine; shellcheck exit 0; actionlint exit 0.

| Point | Change | Test (seen failing first, passes now) |
| :-- | :--- | :--- |
| M1 | `install.sh` compares with `sha256sum`, replaces catalog files by copy-then-rename in both directions, and keeps the originals whenever a file is left alone (moved to `.wishtory-catalog-before-kept.XXXXXX/`, so later runs still stamp) or a copy fails. | `test_install_sh.py`: half-written stamped file, half-written restore, no `cmp`, changed file |
| M2 | A `flock` on the checkout folder for the whole run (no lock file); skipped where `flock` is missing. The npm commands do not inherit it. `--uninstall` is refused too while another run holds it. | `test_a_second_run_in_the_same_checkout_is_refused` |
| M3 | `inherit_errexit`, and the issue number must be digits. | `test_a_failed_lookup_stops...` (error exit, and an error body with exit 0) |
| M4 | `catalog-release.yml` runs on `catalog/**`. | `PublishTrigger` |
| M5 | Older data where the published number is 1 is replaced by the published document; if only the manifest has no number below it, the whole published release is bundled, which drops newer unpublished feed data from that build. Comments corrected. | "with nothing below the published number..." |
| M6 | The message and header of `fetch-published.sh` point to "When an upload failed". | None (text only) |
| `_GH-7_` | Broken too. | `markdown.test.mjs` |
| Failed checkout | The failure step fetches `bot-issue.sh` from main through the API when the copy is missing. | `test_a_failed_checkout_still_reports` |

Not tested: no workflow ran on GitHub (the API fetch of the helper and the new trigger are untried there). `install.sh` ran only with stubbed tools. The path without `flock` was not exercised.
