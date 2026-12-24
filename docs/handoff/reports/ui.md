# U1, interface foundation

Branch `wt/ui`, worktree `WORKTREES/ui`, 23 commits on top of `5ea08fa`, tip `93a86a6`. Nothing is pushed or merged. Page builders start with `WORKTREES/ui/src/README.md`.

The first version of this report was about `29d0533`. The section "Since the first version" says what changed; the rest is brought up to date.

`.ux-profile.md` is in none of my commits. The file is in the worktree, untracked: stage by name there, not with `git add -A`. No code, comment or test points at it, at `docs/review` or at `docs/superpowers`.

## Final checks

All of these ran on `93a86a6`, unless the row says otherwise.

| Check | Result |
| :--- | :--- |
| `npm run check` | 242 files, 0 errors, 0 warnings |
| `npx vitest run` | 15 files, 102 tests pass |
| `PW_CHROMIUM=/opt/pw-browsers/chromium npm run e2e:shell`, starting its own server | 30 of 30 pass, about 2 minutes on 4 cores |
| `npm run build` | passes; JS 122.32 kB (45.13 kB gzip), CSS 23.74 kB (5.57 kB gzip); the mock is not in it |
| WebKitGTK 2.52.6 (Xvfb, software drawing) | menu, dialog, tooltip above a dialog, safe first button and scroll memory pass on `9962086`; root size, page height, dragging and a window hidden at the start: see below |
| Examples in `src/README.md` | the Svelte ones compiled as a component on `76d83f7`, then removed; the size check in it was run |

## Since the first version

### Every window from 640 by 480 to 5120 by 1440

- One `rem` is 16 px up to a 1080p window, 19.2 at 1440p and 25.6 at 4K. Every size in the interface is in `rem`; only hairlines and focus rings are in `px`. The size props of the kit (`Icon`, `ItemIcon`, `Skeleton`, `Dialog`, `VirtualList`) are in `rem` too.
- `height: 100%` on a page is exactly what is left below the bar and the messages. A page asks its own box for room: `@container page (width < 50rem)`.
- Extra width: a page fills it, or takes the class `wide` (lists and panels) or `column` (text and forms), both centred. `panels` puts as many panels in a row as fit. The README says when to use which.
- `VirtualList` counts in `rem` and keeps its place while the window is dragged from 1080p to 4K.
- `e2e/harness.mjs` has `SIZES`, `misfits(page)` and `atEverySize(url, options)` for the page builders. One run over all 15 windows takes about 10 seconds.

How it was checked:

| Check | Windows |
| :--- | :--- |
| Every game, Settings, About, Import and export, the account menu, the link dialog, a finished refresh; with a 41-character account name and the upgrade notice | all 15 |
| Every part of the kit, three toasts, a long dialog | all 15 |
| Zoomed in: three games and Settings, down to the end of the page | 490x320 and 320x240 |
| Growth and list place in 40 drag steps | up to 4K, Chromium |
| The same in WebKitGTK, 20 steps from 1280 to 3840 wide, looked at on 260 frames | the first row never changed |
| Root size, page height, no sideways scroll in WebKitGTK | 640x480, 1240x800, 2560x1440, 3840x2160 |
| By eye | screenshots at all 15 for Overview, Settings and the gallery, taken on `e010814`; the notice at six of them, taken on `76d83f7` |

The size check was tried with a name cut by an ellipsis and with one cut by a line clamp: it reports both. It cannot judge looks, only what is cut off, covered, out of the window or scrolling sideways. The pages are empty, so their builders have to run it again.

### Gold, and text on the backdrop

- The light gold is `#6f4900` now, one for all ten themes. Contrast on the page colour is 6.4 at least; it was 4.7. It is at least as strong as the muted text in each theme, with a test.
- `Backdrop` takes `ink` as a required list and gets muted and gold.
- The README says that text on the bare backdrop is only `--text`, `--muted` or `--gold`.
- This gold reads as bronze. A wash of it behind an item looked brown, so fills have their own tokens, `--gold-wash` and `--purple-wash`. Look at 5★ dials and bars in light mode once the pages have them.

### The contract of the data core

- `types.gen.ts` is the one of `2a60ff9`. Client and mock know `get_upgrade_notice`, `dismiss_upgrade_notice`, `open_safety_folder` and `window_ready`. The list of commands matches `main.rs` on `wt/io`.
- **Notice.** "120 pulls had been saved twice", each is now kept once, the untouched original is kept as a file. "Show the file" opens the folder, not the file itself. The cross puts it away for good and keeps it if that cannot be saved. There is no undo.
- **`window_ready`** is called once, with the background colour of the look in use, when the content is there or after 400 ms with the page's outline. It does not wait for a painted frame: WebKitGTK draws none while the window is hidden and gives it a size of 0 by 0. In a WebKitGTK window shown later, the first frame had the right size and layout at 640x480 and 4K.
- **Mock.** `get_pity` lists every pool that is open now. `?day=2026-09-01` opens a collaboration and a rerun period, `?upgraded=120` shows the notice. One account has a history that was saved from the middle on: there `guaranteed` is `null` although the pool has a featured item.

### Also new

- `prefs.poolOf` (last pool per game) and `prefs.pullsToSpend` (pulls saved up per account).
- `session.accountName`: the nickname, or "Account 2". The UID is only in the account menu; a check makes sure no page of a game shows it.

Mistakes found by the new checks and fixed: the page bar could shrink and let its content overlap what stands below it when messages left little room (seen at 320x256; the same rule would do it at 640x480 with two messages), and the size check missed text whose middle was covered.

## What was built

- **Data:** a typed backend client, and a mock of the whole contract with late, failing and huge answers.
- **Rules:** pure functions with tests in `lib/domain`.
- **Stores:** session, library, catalog, clock, refresh, prefs, toasts, theme, scenery, pictures and startup.
- **Shell:** game rail, page bar, account menu, refresh strip, link dialog, shortcuts, toasts, tooltip, the upgrade notice, and the screens for a failed start, a crashed page and a history that cannot be read.
- **Kit:** 18 components and `tip`, all sizes in `rem`. All of them can be seen at `?gallery` on the mock.
- **Pages:** eight empty folders in `src/features`. Settings already has its "Look" panel.

Files I changed but did not create: `package.json`, `package-lock.json`, `vite.config.ts`, `index.html`, `src/App.svelte`, `src/main.ts`, `e2e/harness.mjs` (reads `E2E_URL`, always stops its server). The old interface files are deleted.

Dependencies:
- Added: Onest, Philosopher, Josefin Sans and Dela Gothic One, bundled.
- Removed: Google Sans, JetBrains Mono, `@tauri-apps/plugin-dialog`.
- Raised: Svelte 5.63, Vitest 5.1.2.

## The points named by the owner

| Point | Result |
| :--- | :--- |
| Text 16/14/12 | Done. Measured in the shell and Settings: 14 and 16 for content, 19 and 23 for titles. 12 is only for notes and keys |
| Durations 100/150/200/300 | Done. Page change 200 ms, game change 200 to 300 ms, read from the running animations |
| Real tooltip with shortcut | Done for every icon button and the rail. Works on hover and keyboard focus, goes with Escape. No `title` attribute is left (checked in the browser) |
| GI, SR, ZZ | Tooltips carry the full names and Ctrl+1 to 3 |
| Account name cut at 1080 px | Never cut. "Wise and Belle of the Random Play shop" is on one line at 1080 in Genshin and on two in Zenless |
| 490 px | Replaced by the sizes above; 490x320 and 320x240 are still checked as zoomed windows |

## Findings

| Finding | State | How checked |
| :--- | :--- | :--- |
| F1 pictures lost on a catalog reload | closed | browser |
| F2 times that stand still | closed in the store; pages must use `clock.now` | unit tests |
| F4 late answers of another account | closed | unit tests, browser |
| F5 scroll and filters forgotten | scroll closed; filters are in `session.historyFilter`, History must use them | browser, unit tests |
| F6 refresh | closed on this side, on the mock only | unit tests, browser |
| F9 fonts | closed, bundled | browser |
| F10 errors that vanish | closed: they stay until closed, are announced, and show above dialogs | unit tests, screenshots; no screen reader |
| F11 | closed | browser |
| F14 | closed | code |
| F15 | closed; file dialogs are in Rust now | unit tests |
| P1 large histories | foundation only: 50,000 pulls load in 83 ms and scroll at 18.7 ms (p95) in the last run with 23 rows drawn; search is the History builder's | browser |
| P3 | the proxy is gone; not timed again | code |
| P4 | closed on this side | unit tests |
| F3, F7, F8, F12, F13, P8 | not mine: pages and backdrop | |

Bugs of my own found and fixed on the way:
- Closing a dialog while its cross had a tooltip threw an error in Svelte.
- Quick arrow keys in the tabs counted from the old page.
- A dialog's late close event closed the next dialog.
- Two accounts with one nickname broke the account menu.
- Toasts hid behind dialogs.
- One unit test for late answers could not fail.
- A browser check that broke off left its Vite server running.

## Anti-slop checklist

Result on `29d0533`: no match on S1 to S15 in the source, and none of the profile's bans found. On the tip I searched the source for the bans again and looked at the new parts; the full list was not repeated. The only `linear-gradient`s are the arrow of the select and the scrim behind the page bar. List frames and search are still there. This is my own check; the independent review is still to come.

## ux-audit

Done on `29d0533`. Scope: shell, kit, Look panel, link dialog. Profile: `.ux-profile.md`. The notice was held against gates 1, 5 and 9 only.

| Gate | Result | Evidence |
| :--- | :--- | :--- |
| 1 Banned looks | pass | search of the source, screenshots |
| 2 Dialog where inline would do | pass | dialogs only for the history link and for questions |
| 3 Rename without movement | not here | the Accounts builder's; `hideLabel` is ready for it |
| 4 Destructive questions | pass in the kit | names account and loss, focus on the safe button; browser |
| 5 Wording | pass | read through; buttons start with a verb, except "Not now" as a gallery sample |
| 6 Check on leaving a field | pass | browser |
| 7 Motion | pass with one exception | reduced motion leaves nothing moving in the menu and a game change; `clip-path` below |
| 8 One pattern per page | not here | pages are empty; the pattern of each is in the README |
| 9 Widths | pass with one exception | no sideways scroll from 320 up; the rail stays, see below |
| 10 Visual finish | pass for shell and kit | screenshots at 490 and 1280 |

Colour: the accent covers 0.5% of the Settings screen at 1280 and 1.6% at most at 490. The 60-30-10 split can only be judged once pages have content. Lowest contrast of text on the backdrop, in all games and modes, measured on `29d0533`: 10.6 for text, 4.9 for muted text. That is my stand-in backdrop, so measure again with the real one, gold too.

Domain skills:
- Pass: motion, reduced-motion, transitions, loaders, defaults, forms, icon-buttons, keyboard, surfaces, anti-slop, colour-palette, spacing, typography, errors, labels, verbs.
- Pass with the exception below: viewports.
- For the page builders: page-patterns, and most of empty-states.

Fixed because of the skills: type scale, one weight per display face, lighter shadows, tooltips, field checks, clearable search, typed text protected from a click beside the dialog, safe first button, "Copy error details", still skeletons, verb-first labels, longer toasts, uncut names.

Screenshots: `SCRATCH/ui-check/shots/` (`audit-*`, `size-*`, `gallery-*`, `ov-*`, `tips.png`, `bars-a.png`, `bars-b.png`, `wk-tip.png`).

## Decided against, and why

- **Hiding the rail at 490 px.** The skill wants a menu there. The rail takes 64 px, keeps every game one press away, and this width only happens when zooming.
- **Removing `clip-path` from two game transitions.** The skill allows only transform and opacity; the design names these two.
- **Exit animations for menus and dialogs.** They close at once, which feels faster and avoids focus trouble.
- **A tooltip on disabled buttons.** Menus show the reason as text instead.
- **A skip link and page addresses.** There are few stops before the page, and it is a desktop app.
- **Keeping a draft of the history link.** It holds a login key.
- **One maximum width for every page.** Each page chooses none, `wide` or `column`.
- **The file name in the upgrade notice.** It is long and only helps after the folder is open, where it ends in `-upgrade.db`.

## Deviations and assumptions

- The gear always opens Settings, not the last app page.
- Numbers in running text are proportional, because Onest's tabular 1 leaves gaps. Class `digits` lines up columns.
- `navigate(change, move?)` takes the change first. Transitions are skipped when the engine needs more than 250 ms to begin one.
- Extra kit parts: `Choice`, `Icon`, `Tooltip`, `tip`. Unit tests use their own small environment (`src/lib/test-environment.ts`).
- The star sign comes from the system font.
- Build targets `chrome130` and `safari26` are my assumption.

## Contract questions

Settled by `2a60ff9`: a 5★ does not reset `four_pity`, `get_pity` lists open pools without pulls, and `window_ready` exists.

Still worth knowing:
1. After a gap in the history, the pity of a 5★ can be above `hard_pity`.
2. `CatalogItem.game` uses hk4e, hkrpg and nap; `BannerEntry.game` uses `GameId`.
3. Pictures are asked for at `art://localhost/<host>/<path>` (Windows: `http://art.localhost/...`).
4. `guaranteed: null` means "no featured item" or "not known"; `featured_odds` tells which. The type has no comment about it.

## For the merge

A trial merge of my tip with the other branches, as they are now, has these conflicts:

| Branch | File | What to do |
| :--- | :--- | :--- |
| `wt/io` | `src/lib/backend/types.gen.ts` | take theirs; only comments differ |
| `wt/io`, `wt/core` | `package.json` | keep both: my `"web:test": "vitest run"` and their two new lines `types:gen` and `types:check` |
| `wt/scene` | `src/lib/scene/Backdrop.svelte` | take theirs, but `ink` must become `readonly string[]`; it is still `ink?: string` there |
| `wt/tools` | none | |

- The smallest window of 640x480 is already in `wt/io`'s `tauri.conf.json`; I left that file alone.
- The scene has to cope with a canvas of 0 by 0 at the start, and with the root size changing.
- `.ux-profile.md` still says that the window is never under 980 px and that 490 px is the narrowest. That row needs your update.
- `web:test` must stay `vitest run`; `wt/tools` has `node --test`.
- `npm run e2e` and the screenshot scripts still drive the old interface. The new checks are `npm run e2e:shell`.
- `docs/development.md` and `docs/using.md` describe the old interface.
- `src/README.md` is a document that is in my commits. If it may not reach main, it has to come out before that merge.

## Not tested

- The real Tauri app, the Rust side and the `art` scheme; the notice, `window_ready` and "Show the file" ran on the mock only
- WebView2, a real graphics card, a real monitor above 1080p, Windows display scaling. The big windows were browser windows of that many pixels
- The sizes with the real backdrop and with pages that have content
- A screen reader
- A physical keyboard in WebKitGTK (keys were simulated there)

Zoom at 4K: the root size follows the window, so browser zoom enlarges text less than it says there. Twice the text size needs about 320% zoom. In a 1080p or smaller window 200% is 200%.

## Fix round 1: the 39 findings of the review

Commits after `93a86a6`: `5637ac7` (1 to 7), `4e63a5a` and `97ed480` (shared parts and words), `36608cb` (three worlds), `835cb30` (the contract of `8abf945`).
At `835cb30`: `npm run check` 0 errors and 0 warnings, 127 unit tests pass, the build works. All 43 browser checks passed on the same code but for two small changes to the gallery; the four checks that touch those ran again after them and pass.
"Browser" is a check in `e2e/shell.mjs`, "unit" one in `npm run web:test`.

| # | What I did | The check that proves it, and its result |
| :- | :- | :- |
| 1 | A failure belongs to the visit on which it was asked for. Other pages do not show it, and it is asked again when somebody comes back. "Try again" forgets what nobody looks at any more. | Unit: "tells about a failed answer only where it was wanted…", "forgets a failure of something that is not on screen…": failed before, pass now |
| 2 | `library.outdated`: "What you see is from before the last change", also when only the list of accounts fails after a refresh | Unit: "says that the old figures are old…", "is out of date when the list of accounts cannot be read", "does not hide that the figures are old…"; browser: "a history that cannot be read…": failed before, pass now |
| 3 | `newest()` takes only the answer to the last question, and an overtaken question waits for it | Unit: "keeps the newest list…", "keeps the newest state of the catalog": failed before, pass now |
| 4 | The bar shows no account button until the accounts are there | Browser: "nobody is told that there is no account while the accounts are still loading": passes |
| 5 | The link dialog and `start()` carry the game of the failed refresh | Unit: "reads a link for the game it was asked for, whichever is open"; browser: "a failed refresh says what to do next": pass |
| 6 | Accounts have a goal per game, and the game is taken at the click | Browser: "quick picks end on the account that was picked last…": passes, and fails with either half of the fix taken out |
| 7 | `onclose` runs once per closing, however it closed | Browser: "a dialog keeps focus inside, closes in every way…" counts 4 of 4 |
| 8 to 11 | Open. Decided: success is a toast, one strip at a time, errors are never pushed out | |
| 12 | Done with the contract: only accounts and items have to be there. The rest is told above the page | Unit: "opens without the state of the catalog, but not without its items"; browser: "nobody is kept from their history by banners that cannot be read": pass |
| 13 | The control stands at the edge of its panel, the buttons of a message at the edge of the message | Browser: "a switch and the buttons of a message stand at the edge of their box": passes |
| 14 | The cut corner is back on panels, buttons, dialogs and messages, with a line along the cut. The surface with the cut lies behind the content, so focus rings stay whole. WebKitGTK does not know `corner-shape`, so it is a `clip-path` | Browser: "each game keeps its own hand…" reads real pixels: the corner is empty in Star Rail and filled in Zenless, the ring is there above both. It fails when I take the cut out, and when I clip the button itself. Chromium and WebKitGTK 2.52.6 look the same at four times the size |
| 15 | `Tabs` takes a snippet per tab. Its text is its name | Browser: "tabs that hold more than a word say all of it…": passes |
| 16 | The seven parts: `PullsSaved` (with `NumberField`), `Outcome`, `ItemPity`, `Guarantee` (with `Explain`), `TextField type="password"`, `SidePanel`, `Facts` | Browser: five checks, "the pulls somebody saved…", "what is not known…", "details open beside…" and "…over…", "a passphrase can be looked at…": pass |
| 17 | `info.r5` and friends are the only names: S-Rank and A-Rank in Zenless, 5★ and 4★ in the others. The README has a table of every helper | Unit: `games.test.ts`, `outcome.test.ts`: pass |
| Question 1 | All five: tiles in their own game's face, corner and colour; a mark per game under the chosen tab; the game's words; 2 px lines in Zenless; a size correction per face in the font files' own `size-adjust` | Browser: "each game keeps its own hand…": passes |
| 18 to 20 | Open | |
| 21 | The dot has the accent colour, in the rail and in tabs | Seen in light and dark of all three games |
| 22, 23 | Open | |
| 24 | `.panels` takes the most columns a page is made for, and panels of one row end together | Seen at 700, 1280, 2560; the size checks pass |
| 25 to 27 | Open | |
| 28 | Title and tabs share one line, and `--display-shift` centres each display face in its box | Browser: "each game keeps its own hand…" measures both baselines: at most 1 px apart. It fails without the rule |
| 29 to 31 | Open | |
| 32 | Ids are `{controls}-tab-{id}`, so two sets of tabs cannot meet, and a page can name its panel after them | Browser: "tabs that hold more than a word…, and no two share an id": passes |
| 33, 34, 36, 37 | Open | |
| 35 | Stays at 80 px, as you decided. A deviation from the plan's 76 | |
| 38 | "Up to 40 characters." | Read |
| 39 | Philosopher has weight 700 now. Beside bold labels 400 did look like the smaller text | Compared both at 1280 in light and dark |

### The new contract

- Banners: `catalog.running` and `catalog.upcoming` are `null` until they are there, asked for per game and server zone. The conversion in `domain/banners.ts` is gone.
- `ItemPity` writes "14+" and says "at least 14 pulls"; `Guarantee` gives the reason that fits; `planNotes` turns the assumptions of a plan into sentences; the refresh strip tells about removed doubles.
- The mock has every case. The table in `src/README.md` says which account or address shows it.
- `library` and `catalog` now share one class for answers that are asked for when read, `lib/state/answers.svelte.ts`.

### Good to know

- Not confirmed: what Zenless calls the level of a W-Engine that copies raise. It still says "Refinement", as the plan does.
- `refresh.linkOpen` is now `openLink(game?)`, `closeLink()` and `linkGame`.
- The mock's Bangboo channel used to give agents. It gives Bangboo now, which the catalog does not have, so they come without an id and a picture.
