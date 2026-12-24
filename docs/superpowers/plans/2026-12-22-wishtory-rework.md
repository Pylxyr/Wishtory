# Wishtory Rework Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task.

**Goal:** Correct numbers for every account and language, a rebuilt fast interface with a live backdrop, and new Insights,
Collection and planning pages.

**Architecture:** One Rust core whose types serialise directly and generate the TypeScript contract; a Tauri shell; a Svelte 5
interface split into backend, domain, state, scene, ui and features. Tasks run in parallel in their own git worktrees and meet
at the contract `src/lib/backend/types.gen.ts`.

**Tech stack:** Rust 1.100 (edition 2024), rusqlite, Tauri 2.13, Svelte 5.63 (runes), Vite 8, TypeScript 5.9, WebGL2, Vitest 5, Playwright 1.66.

**Spec:** `docs/superpowers/specs/2026-12-22-wishtory-rework-design.md`. **Findings:** `docs/review/2026-12-22-full-review.md`.

## Global constraints

- Saved history is never lost or silently changed. Anything that cannot be undone copies the database first.
- `src/lib/backend/types.gen.ts` is the contract. Field names and meanings there are binding for the Rust types, the client, the
  mock and every page. A needed change is reported, not made on one side only.
- Text in the interface: sentence case, plain words, no all-caps labels, no middle dots between facts, no spaced em dashes, no
  arrows on buttons. A button says what it does. An error says what happened and what to do next.
- Only `transform`, `opacity` and `clip-path` animate in the page. No `backdrop-filter`. No animated `filter`.
- Works without `object-view-box`, worker WebGL2, scoped view transitions, `closedby` and `interpolate-size` (WebKitGTK 2.52).
- Every page works at every size in the spec's section Sizes, 640x480 to 5120x1440 and 3840x2160, and while the window is being dragged. Sizes are in `rem` or container units.
- The page answers the player's question first (spec, "What a player wants to see"). The Overview does not scroll.
- Contrast at least 4.5:1 for text. Focus always visible. Targets at least 32 px. `prefers-reduced-motion` and
  `data-motion="off"` give instant changes and a still backdrop.
- Content policy: no new remote hosts, no inline scripts. Pictures only from `enka.network` and `raw.githubusercontent.com`.
- The history link (it carries a login key) never reaches a log, an error text, the interface or a test snapshot.
- `catalog/*.json` keeps its published format: released apps refuse unknown fields.
- Search with `rg`. No new dependency beyond those named in a task without saying why in the report.
- Comments say why, in plain English, where the code cannot. Line width 140 in Svelte and TypeScript.

## UI skills

Every task that builds or changes something a person sees uses the UI skills, and every one is followed by a review with the anti-slop skill.
`.ux-profile.md` in the project root settles where a skill's default does not fit this app; it is read first.

| Step | Skills |
| :--- | :--- |
| Every UI task | `frontend-design`, `adaptive-ui-ux`, `ui-ux-behaves:ui-ux`; from `vectorlab-ux-skills`: `anti-slop`, `spacing`, `typography`, `colour-palette`, `viewports`, `page-patterns`, `motion`, `reduced-motion`, `keyboard`, `verbs`, `loaders`, `empty-states`, `errors`; `design:ux-copy` |
| U1 foundation, also | `ui-ux-tabs`, `ui-ux-dialog`, `ui-ux-form`, `ui-ux-passive`, `surfaces`, `transitions`, `icon-buttons`, `labels`, `defaults`, `design:design-system` |
| U3 Overview, also | `ui-ux-passive`, `ui-ux-date`, `dataviz` for the dial |
| U4 History and Collection, also | `ui-ux-table`, `ui-ux-date`, `ui-ux-active`, `surfaces`, `labels` |
| U5 Insights, also | `ui-ux-chart`, `dataviz`, `ui-ux-date`, `forms`, `labels`, `defaults` |
| U6 Import, Accounts, Settings, About, also | `ui-ux-form`, `ui-ux-active`, `ui-ux-dialog`, `ui-ux-passive`, `ui-ux-table`, `ui-ux-date`, `ui-ux-tabs`, `forms`, `surfaces`, `labels`, `defaults`, `icon-buttons` |
| U7 Refresh and reveal, also | `ui-ux-dialog`, `ui-ux-passive`, `ui-ux-active`, `forms`, `surfaces`, `transitions` |
| **Review after each UI task** (a fresh reviewer, on screenshots and code) | `anti-slop` with its whole checklist first, then `ux-audit`, `ui-ux-behaves:review`, `ui-ux-behaves:copy-check`, `design:accessibility-review`, `design:design-critique` |
| Before the branch is finished | `ui-ux-behaves:walkthrough` for the main tasks, `ui-ux-behaves:audit`, and one last `anti-slop` review of the whole app |

A task is not done while an anti-slop finding is open, unless `.ux-profile.md` allows it.

## What goes where

- Work is pushed to the development branch as it lands. Nothing goes to `main` before the owner has reviewed the whole interface and all changes and says so.
- Plans and design papers that users do not need never reach `main`: `docs/review/`, `docs/superpowers/`, `.ux-profile.md`. `main` gets a change prepared
  without them, history included, checked with `git log --name-only` before it is offered.
- Documents people need do go to `main`: the README, the privacy page, and the guides in `docs/` for using, installing, building and releasing the app.
- Code and comments do not point at the plans and design papers, because on `main` they are not there.

## Closing the review

Every finding, low ones included, ends in one of three states, written in the Status column of the review: fixed, with the test or check that proves it;
not fixed, with the reason; or waiting on the owner, with what they need to do. The branch is not finished while a Status cell is empty.

| Findings | Task |
| :--- | :--- |
| D1 to D22, P2, P4, P5, P7 | R1 (the `.xlsx` entry of D22: R2) |
| S1 to S25, P6 | R2 |
| P1, P3, P8, F1 to F15 | U1 to U7 |
| T1 to T14, T16 | T1 |
| T15 | T2 |
| T17 | T3 |

## Review focus

1. An account whose game runs in Japanese or Chinese, stored before the upgrade without item ids: outcomes and icons must be right after it.
2. A Paimon file, then a sync, then the same file again: every pull exactly once.
3. A picture host that is offline or blocks one picture: the stage keeps its layout and names, nothing flickers or retries forever.
4. An account with 0 pulls, 1 pull, no 5★, or 50,000 pulls: every page has something true to show, and no NaN.
5. Switching game quickly while data and pictures are loading: never another account's numbers, not even for one frame.

---

### Task R1: Data core

**Files:** modify `crates/wishtory-core/src/{models,db,pity,ops,uigf,impact,fetch,rules,lib}.rs` (split into folders as fits); create
`crates/wishtory-core/src/{identity,analysis,insights,odds,app}.rs`; delete `crates/wishtory-api`; modify `src-tauri/src/commands.rs`,
`src-tauri/Cargo.toml`, `Cargo.toml`, `catalog/rules.json`, `package.json` (`types:gen`, `types:check` only).

**Produces:** every type in `types.gen.ts`, generated by `ts-rs`, and these commands:

| Command | Arguments | Returns |
| :--- | :--- | :--- |
| `get_pity` | `game, uid` | `PoolPity[]` |
| `get_pool_stars` | `game, uid, pool, rank` (4 or 5) | `PoolStars`, oldest first |
| `get_history` | `game, uid` | `HistoryTable` |
| `get_insights` | `game, uid` | `Insights` |
| `plan_pulls` | `game, uid, pool, copies` (1 to 7) | `PullPlan` |
| `refresh_from_game`, `fetch_history` | as today | events of the new `RefreshEvent` |
| `cancel_refresh` | none | nothing |
| `list_safety_copies`, `restore_safety_copy` | none / `id` | `SafetyCopy[]` / nothing |
| all others | as today, minus the removed fields | as in the contract |

**Decisions**
- Schema version 4 or the next free number: `accounts(id, game, uid, nickname, timezone, revision)`,
  `items(id, game, item_id, name, kind, rank)`, `pulls(account_id, id, seq, wish_type, item, time, source, …)`,
  `sync_marks(account_id, wish_type, complete_to)`. `STRICT`; foreign keys on. Drop `pull_banners` and `derived_state`.
- Request `lang=en-us` for every game. Resolve ids on save: given id, English name, alias; unresolved names keep a row with
  an empty id and are tried again when the catalog changes.
- Merge: official with official only by id. Official with file, and file with file, by (item, pool, time, position within that second). The
  official row wins and keeps its id.
- Outcome of a 5★: featured in a banner running at that instant (account time zone) is a win or guaranteed; else in the loss
  pool at that instant is a loss; else a win. `rules.json` keeps its format: add ids 1102, 1205, 1208 (joined 2025-04-09) and 1221,
  1302, 1006 (joined 2026-04-22; check the ids against `catalog.json`) to the hkrpg standard characters, with
  `featured_windows` ending the day before each joined, so earlier pulls stay wins in released apps too.
- Odds, per pool: (base, overall, soft start, hard) = character and standard and chronicled and rescreening (0.6%, 1.6%, 74, 90);
  Genshin weapon (0.7%, 1.85%, 63, 80); Star Rail light cone (0.8%, 1.87%, 66, 80); Zenless W-Engine, reverberation and
  bangboo (1.0%, 2.0%, 65, 80). The increase per pull is solved so the curve's overall rate equals the published one. Pools without
  published numbers here use the closest listed pool with the same hard pity. Genshin character featured odds: 50 before
  2024-08-28, 55 from then on; others from `rules.json`.
- 4★ counter: a 5★ does not reset it. A run longer than hard pity marks the pool `incomplete` and that run leaves the averages.
- `luck.percentile`: exact distribution of the number of 5★ in `total` pulls from pity 0, share strictly below plus half of equal.
  null under 50 pulls or when `incomplete`.
- UIGF: optional fields from the catalog by id. Paimon export: real pity per 5★ and the two open counters. Unmappable items are skipped
  with a warning in `ImportSummary.warnings` or the log. An import that saves nothing creates no account.
- Safety copies: `VACUUM INTO` a `backups` folder beside the database before upgrade, clear, delete and restore; keep five.

**Tests:** one failing test first for each of D1 to D22 (the reproductions are in the review folder), then
`rates_reproduce_published_overall_rate`, `luck_is_half_at_the_median`, `plan_reaches_certainty_at_the_worst_case`,
`upgrade_from_every_older_schema_keeps_every_pull`, `history_of_50k_pulls_is_columns_and_under_4_mb`, and the review focus items 1, 2 and 4.

**Done when:** `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets --all-features` with warnings denied and
`cargo test --locked --workspace` pass, and `npm run types:check` agrees with the contract.

### Task R2: Network, cloud, catalog and shell

**Files:** `crates/wishtory-core/src/{net,catalog,cloud/*,update,logging,settings,about,authkey,discover,wine,fsutil}.rs` (split `catalog.rs`
into a folder), `src-tauri/**` except the command bodies R1 changes; create `src-tauri/src/art.rs`. `fetch.rs`, `ops.rs`, `db.rs` belong to R1.

**Produces**

| Command | Arguments | Returns |
| :--- | :--- | :--- |
| `cloud_sign_in` | `passphrase` | `CloudStatus`; checks the passphrase against the newest backup |
| `cloud_set_passphrase` | `passphrase, start_over` | `CloudStatus`; `start_over` keeps the old backups and begins a new set |
| `cloud_*` (others) | as today | new `CloudStatus`, `CloudBackup` |
| `import_file` | none | `ImportSummary \| null`; opens the dialog in Rust, null when closed |
| `export_file` | `format, game, uid` | `boolean`; opens the dialog in Rust, false when closed |
| `art://` scheme | `<host>/<path>` of the two picture hosts | the picture, from a disk cache |

**Decisions**
- Catalog feeds: unknown fields and unknown trait values are accepted and ignored, with the length and character limits kept; a row that
  cannot be used is skipped, not fatal. Because `deny_unknown_fields` is what stops one signed feed passing as another today, each
  parser requires the fields only its own feed has (`catalog_version`, `banners_version`, `rules_version`, `manifest_version`) and refuses a
  document that carries another feed's. The published format does not change.
- Backups: a random device id and the PC's name in Drive `appProperties`, with the pull count and a content hash. Unchanged content is not
  uploaded. Retention per device: newest 5, plus the newest of each of the last 4 weeks and 6 months. The backup with the most
  pulls over all devices is never deleted. Files without properties belong to no device and are never deleted automatically.
- An expired sign-in keeps the passphrase and shows the `expired` state.
- One shared HTTP client (`system-proxy`, gzip, read timeout), one retry helper for GET with growing pauses and `Retry-After`,
  bounded bodies, errors that name their cause but never a full address. Base addresses can be injected so tests use a local server.
- A stamp in the future counts as due. `NotReady` is asked again within the hour. Four feeds are fetched at the same time.
- Wine: known launcher places first, then breadth first with a budget per root; Steam's `libraryfolders.vdf`; Heroic. History links from every
  install, newest first; the next one is tried when a link is refused. The search result is cached for a minute.
- Remove the temp-copy fallback (S12), `chrono` in favour of `jiff`, and the dead code in S24. `rustls` stays on `ring`.
- Shell: `tauri-plugin-single-instance` (focus the window), `tauri-plugin-window-state`, window shown after the first paint with a matching
  background, a panic hook that writes to the log, capabilities cut to what is used, autofill off for the window, zoom allowed on Linux.
- Art cache: only the two hosts and `.png`, `.webp`, `.jpg` paths with plain characters; no redirects; 8 MB per picture, 300 MB in all, least
  recently used goes first; type checked by content; served with a long `Cache-Control` and `Access-Control-Allow-Origin` for the page.

**Tests:** S1 to S25 and P6 each get a failing test first where the behaviour can be driven on Linux.

### Task U1: Interface foundation

**Files:** create `src/lib/backend/{client,mock/*}.ts`, `src/lib/domain/*.ts`, `src/lib/state/*.svelte.ts`, `src/lib/ui/*.svelte`, `src/lib/motion/*.ts`,
`src/styles/*.css`, `src/features/<page>/<Page>.svelte` as empty pages; rewrite `src/App.svelte`, `src/main.ts`, `index.html`; delete `src/lib/*.ts`,
`src/components`, `src/pages`, `src/app.css` once nothing needs them; modify `package.json`, `vite.config.ts`, `tsconfig.json`.

**Produces** (binding for U2 to U7)
- `backend`: one object with one typed function per command of R1 and R2 (camelCase names); `asError(e): ApiError`; `artSrc(url)`, which
  turns a picture address into the `art` scheme in the app and leaves it alone in a browser; `VITE_MOCK=1` swaps in the mock, which answers
  the whole contract with believable, deterministic data: `?seed=` and `?pulls=` in the address choose the size (0, 1, 220, 50000).
- `state`: `session` (`game`, `page`, `account`, `info`, `openGame()`, `openPage()`, `pickAccount()`), `library` (`accounts`, `pity`, `history`,
  `insights`, `reload()`; cached per account, `$state.raw`), `catalog` (`items`, `banners`, `status`, `itemById()`, `itemByName()`),
  `refresh` (`state`, `start()`, `cancel()`, `highlights`), `prefs`, `toasts`, `clock` (`now`, ticks once a minute and at the next banner
  start or end).
- `ui`: `Button`, `IconButton`, `Tabs`, `Menu`, `Dialog`, `Switch`, `SelectField`, `TextField`, `ItemIcon`, `EmptyState`, `Skeleton`, `Notice`,
  `VirtualList`, `Panel`, `Toasts`.
- `motion`: `navigate(fn)` (view transition with fallback), `countUp`, `motionOn()`.
- `styles`: `tokens.css` (`--bg --panel --panel-2 --line --control --text --muted --accent --accent-ink --gold --purple --ok --err`,
  `--font-display --font-body`, `--radius`, spacing and type scale), `games.css`, `base.css`, `transitions.css`.

**Decisions:** game rail 76 px; page bar with the game's name, page tabs, account menu and refresh; page scroll and History filters live in state.
Preferences keep their storage key and are migrated. Ctrl+1/2/3 opens a game, Ctrl+F searches History, Ctrl+R refreshes.

**Shared parts, built here so that no two pages invent them:** `PullsSaved` (number field for the pulls a person has saved, one value per account), the words and colours for won, lost,
guaranteed and not known (`domain/outcome.ts`), a face with its pity, the sentence about the guarantee, a password field, a side panel, a list of names and values, tabs that can hold more than a word.
`Dial`, `MiniDial` and `Art` come from U3's first step, before U4 to U7 begin.

### Task U2: Live backdrop

**Files:** create `src/lib/scene/*`. **Consumes:** nothing from the app.
**Produces:** `Backdrop.svelte` with props `{ game, bg, accent, day, hues, heat, dim, motion }` and `scene.pulse()`; `measureArt(url)`
returning `{ hues, box, kind } | null`, off the main thread and cached.
**Reference:** the prototype `proto/scene.js` (three passes, all three games) in the scratchpad.

### Task U3: Overview

**Files:** `src/features/overview/*`, `src/lib/ui/{Dial,MiniDial,Art}.svelte`, `src/lib/domain/stage.ts` with tests.
**Consumes:** `library.pity`, `catalog.banners`, `clock.now`, `Backdrop` and `measureArt` (U1, U2). **Reference:** `proto/index.html`, `proto/dial.js`.
**First step, before the other pages start:** `Dial`, `MiniDial`, `Art` and `stage.ts`.
**Produces:** `Dial` `{ rates, pity, fours, label }`, `MiniDial` `{ pity, hard }`, `Art` `{ item, size }`, used again by U4, U5 and U7.

**Decisions**
- One screen, no scrolling, from 960x504 up. A strip of tabs with every pool in the game's own order, the chosen pool's stage under it. Working model: `proto/one2.html` and `proto/sizes.png`.
- A tab shows the small dial with the pity, the pool's name, "Guaranteed" or the odds ("50/50", "75/25"), faces of what is running, and the time left; without a banner it says so.
  The chosen pool is remembered per game. Arrow keys move along the strip.
- The stage shows all featured 5★ of all running banners of the pool, 1 to 5 of them, never a selector, never "+2 more".
- Extra width takes the next pools' stages (pure function in `stage.ts`: how many fit, from the room and each stage's proportions). Never empty sides on 32:9.
- Beside the dial, in this order: "Next 5★ is guaranteed" or "Next 5★ is a 50/50"; soft pity; "With [62] pulls saved, 91% chance" (a number field, kept per account in `prefs`, answered by
  `library.plan(pool, 1)` for one named 5★, and empty until filled in: "How many pulls have you saved?"); the last five 5★ with pity, gold when won, and the word for screen readers.
- "Next" is one quiet line: who comes and when, if known.
- The page never says more than the saved pulls prove. An unknown guarantee reads "Not known yet", with the reason on request; a counter that began before the history reads "at least 12"; missing
  pulls are named. In Genshin's weapon pool a guarantee is for one of the two weapons, so it reads "One of the two is guaranteed", and the chance is for the one a person wants.
- The figure is centred in its column and its name, banner name and time left are centred under it. Names wrap; they are never cut.
- Painting (Genshin, Star Rail): position 50% 50%, radial mask. Cut-out (Zenless): placed by the opaque box, no mask. Weapons: contained, no mask.
- The dial stands beside the art, never behind it, and no text lies on art. Only in tall windows does it go under the art, and the art stays the larger part.
- A stage says in words what the dial shows. The 4★ counter and the 4★ rate-ups as faces are there when the window has room. The same number appears once per stage.
- `incomplete` shows one plain sentence with what to do. An account without pulls, and no account at all, get a designed first page with both ways to begin.
- Pictures: the previous one stays until the next has decoded; a failed picture leaves the name and a drawn emblem, and is tried again when
  the window comes back online, not in a loop.
- Art leans at most 6 px toward the pointer; the dial fills over 700 ms on a change of account or pity.

**Tests:** ordering and grouping of banners with 0, 1, 2 and 4 featured items; how many stages fit at each size; two banners of one pool; a banner that ends while the page is open;
tick lengths and lit ticks for pity 0, soft pity and hard pity.

### Task U4: History and Collection

**Files:** `src/features/{history,collection}/*`, `src/lib/domain/{filter,group,csv}.ts` with tests; `src/lib/ui/VirtualList.svelte` if it needs more than U1 gave it.

**Decisions**
- History opens with 5★ and 4★ (kept in `prefs` once changed); a day heading always says how many pulls that day had, so 3★ are counted and not listed.
- History is one virtual list over the columns of `HistoryTable`; no array of row objects. Filters: rank, pool, text (accents and case ignored,
  several words all match), only 50/50 results. Sticky day headings with the day's count. 5★ rows are taller, with face, pity and result.
- Filtering 50,000 pulls takes under 16 ms per key; scrolling keeps the display rate; no task over 50 ms.
- "Copy as CSV" copies the filtered rows; cells that begin with `= + - @` are quoted so a spreadsheet does not run them.
- Collection: a wall of owned 5★ and 4★ with copies (Genshin and Zenless C0 to C6 and M0 to M6, Star Rail E0 to E6; weapons 1 to 5: Refinement, Superimposition, and in Zenless Overclock, drawn as stars out of five like in the game; more copies as a plain count),
  filter by kind and rank, sort by newest, most copies, name. An item opens a small panel with every time it was pulled.
- No results says which filters are on and offers to clear them.

### Task U5: Insights

**Files:** `src/features/insights/*`, `src/lib/ui/charts/*`, `src/lib/domain/plan.ts` with tests. **Consumes:** `library.insights`, `backend.planPulls`.

**Decisions**
- First screen: luck in words and the planner ("I have N pulls, I want K copies") side by side; the saved pulls are the same number as on the Overview. Then where 5★ landed against the expected curve, the 50/50 record, months.
- Planner: pool, copies 1 to 7, pulls by slider and number field, or by primogems, jades or polychromes (160 each). It says the chance in one large
  number and draws the curve with marks for 50%, 90% and certain. `cdf` is asked once per pool and copies; moving the slider asks nothing.
- Luck is said in words: "Luckier than 72 of 100 players with as many pulls". Missing (`luck: null`) says why: under 50 pulls, or gaps in the history.
- Every chart has a text equivalent, hover and keyboard reading of values, and works in both modes. Chart colours: accent for the person, muted for expected, gold and
  purple only for 5★ and 4★.

### Task U6: Import and export, Accounts, Settings, About

**Files:** `src/features/{transfer,accounts,settings,about}/*`.

**Decisions**
- Import and export: import with its result and warnings, export per account and format, cloud backup with all four `CloudState`s, the list of backups with PC, pulls and
  date, restore behind a confirmation that says what it changes. `passphrase_mismatch` offers "Enter the right passphrase" and "Start a new set of backups".
- Accounts: rename, clear, delete, each naming the account and pull count in its confirmation and saying that a safety copy is made.
- Settings: look (follow the game, ten themes, dark, light, system), motion (full, off), game folders with "Search this PC" on Linux, catalog (state, check, automatic
  updates, the waiting review with changes **and** the pulls it touches, past updates), safety copies with restore, the log.
- About: links open in the browser; a new version shows its number, date and "Open the download page".

### Task U7: Refresh and the reveal

**Files:** `src/features/refresh/*`. **Consumes:** `refresh` state, `Art`, `Dial`, `scene.burst`.

**Decisions**
- The refresh panel shows which pool it is on, the pulls found and Cancel. It does not block the app. An error says what to do in the game that is being refreshed,
  naming that game's own menu, and offers the pasted link field (`autocomplete="off"`, never kept).
- The reveal: up to 10 new 5★, oldest first; art, name, pity, result; a gold burst; about 2.5 s each or on a key, a click, Space or Enter; Escape skips all;
  more than 10 are summed up at the end. Off with animations off: a plain list instead. Focus moves in and returns. Nothing flashes.

### Task T1: Workflows, scripts, packaging

**Files:** `.github/**`, `scripts/**`, `packaging/**`, `catalog/changes.json` only if needed. Findings T1 to T14 and T16.

### Task T2: Tests

**Files:** `e2e/**`, `playwright.config.ts`. The browser suite moves to `@playwright/test`: parallel, no fixed waits, one file per page.

**Decisions**
- Every check of today's 62 that still has meaning is carried over; the report lists each dropped one with its reason.
- New: axe on every page in both modes, contrast over the live backdrop, keyboard paths, the review focus items 3, 4 and 5, art after a catalog update (F1),
  a banner that ends while the page is open (F2), every size in the spec's section Sizes with no overflow, no cut names and, on the Overview from 960x504 up, no scrolling.
- A frame check on 50,000 pulls: no task over 50 ms while scrolling History, typing in search and switching pages.
- `e2e/real.mjs` starts the built app on Linux under xvfb and on Windows, against a temporary data folder.

### Task T3: Documents

**Files:** `README.md`, `docs/**`, `PRIVACY.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `.editorconfig`. Only what the code now does. New screenshots. Third-party licence
notices for the fonts and packages that ship. The old redesign documents say at the top that this design replaces them.
