# Building a Wishtory page: what holds for every page task

Wishtory is a desktop app (Tauri 2, Svelte 5) that keeps the pull history of three gacha games: Genshin Impact, Honkai: Star Rail and Zenless Zone
Zero. People open it for a minute: how close am I to a 5★, what did I get, should I pull. The owner wants it to look like it was made by a studio
that loves these games, never like generated software, and wants no stutter even with 50,000 pulls.

Two more things the owner asked for in so many words:
- **Start from the player.** What does a gacha player want to know when this page opens, and can they see it without searching? The answers we found are in the
  design, section "What a player wants to see". Show the answer first, details one step away.
- **Every window.** 720p to 4K, fullscreen, windowed, snapped to a half or a quarter, any size by dragging, ultrawide and portrait. The design's section "Sizes" says how:
  sizes in `rem` or container units, layout asks its container, extra width is used or the text keeps a readable width, nothing is cut or overlaps.

`standard.md` beside this file is the measure: the best version of each thing, whatever it takes.

**`docs/design/spec.md` is the design of your page**, with every state and every kind of window, and with the table of what moves and how. Where an older page says something else, it wins; `docs/decisions.md` says why, and `docs/design/changes.md` what was found on your page so far. If you find something better while you build,
build that and say in the report what you changed and why.

You are the owner and long-term maintainer of the pages you are given. **Take one job of the table on your page's brief** ([step.md](step.md)) and read what its row names. For every job also:
1. `.ux-profile.md` in `D:/Wishtory`. It is binding and settles where a skill's default does not fit this app.
2. `src/README.md` in your worktree: "Where things live", "Stores", "How a page is laid out", and in "Primitives" the parts you use. Build with these. A missing part that only you need goes into your feature folder; one that another page will
   need goes into `src/lib/ui`, with a line in the README and an entry in the gallery.
3. `docs/design/spec.md`: "For every screen" and the section of your page. In `docs/superpowers/plans/2026-12-22-wishtory-rework.md` only "Global constraints" and your task.
4. "For the pages" in `docs/handoff/reports/ui.md`: what the polished foundation renamed or added since your branch was cut.
5. `src/lib/backend/types.gen.ts` where you call the core: the contract with Rust. What its fields mean is in `reports/contract.md`. If you need something it does not have, build against the mock with the name your brief gives, and say so in the report; do not change one side.

A finding with a letter and a number (P1, F12) is one line of `docs/review/2026-12-22-full-review.md`: `rg -n "^\| F12" <file>` shows it. Do not read the rest. It names the app before the rework.

## UI skills

The list is `skills.md` beside this file.

The owner chose 13 skills. Which one is for what is in `skills.md`; use no others.
The look is decided (spec, section Look); the skills help you carry it out well, not choose another one. Where the page is silent, make a choice
that belongs to these games and this page.

## Working

- Work only in your worktree and your branch, and only in the files your task names, plus shared primitives as above. Other builders work on other
  pages at the same time. Commit after every working step with a plain message ending in the attribution line of `this-pc.md`. Do not push,
  do not write to GitHub, do not start other agents.
- Search with `rg`, never `grep`. The browser for the checks is Edge, see `this-pc.md`.
  `node_modules` comes from `npm ci` in your worktree. Use only your own port, and stop only what you started.
- If a detail is unclear, choose the most sensible option, keep going, and say what you chose.

## Done means


- `npm run check` has no errors and no warnings, `npm run web:test` passes with tests for the pure rules you wrote, and `npm run build` works.
- The harness opened your page at every size it knows and reports nothing cut and nothing overlapping. You looked yourself at 640x480, 960x1008, 1440x900, 2560x1440, 3440x1440 and 1080x1920, in all three games, dark and light, and asked: am I satisfied? What looked wrong is right now.
  Also with 0 and 50,000 pulls, without any account, with `?slow=1`, with a failing answer, and with animations off. The other sizes are the reviewer's.
- On the bare backdrop, text is only `--text`, `--muted` or `--gold`; purple and accent text stand on panels. The backdrop is bright in places, so check contrast on the real one.
- No code, comment or test points at `docs/review` or `docs/superpowers` or names a finding number: those papers never reach the main branch. Say it in words.
- Slow checks run in parallel, a few at a time, so that a round of screenshots takes about a minute.
- Everything works by keyboard alone, with focus visible.
- No task over 50 ms while using the page with 50,000 pulls (measure with a PerformanceObserver on `longtask`).
- The report, one page, at the path your task gives: what you built and why so, the last run with its real result, what is open, where the pictures are. A failure is reported as a failure. Your last message is the status, the commits, one line on tests, and concerns.

One more kind of window: the contrast themes of Windows (`forced-colors: active`) take every surface away. Look at your pages in a dark and a light one: what is chosen, won or lost, guaranteed, and every mark on a dial or a chart can still be told apart. The kit
does it already; `Choice.svelte` shows how.
