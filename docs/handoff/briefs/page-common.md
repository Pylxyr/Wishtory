# Building a Wishtory page: what holds for every page task

Wishtory is a desktop app (Tauri 2, Svelte 5) that keeps the pull history of three gacha games: Genshin Impact, Honkai: Star Rail and Zenless Zone
Zero. People open it for a minute: how close am I to a 5★, what did I get, should I pull. The owner wants it to look like it was made by a studio
that loves these games, never like generated software, and wants no stutter even with 50,000 pulls.

Two more things the owner asked for in so many words:
- **Start from the player.** What does a gacha player want to know when this page opens, and can they see it without searching? The answers we found are in the
  design, section "What a player wants to see". Show the answer first, details one step away.
- **Every window.** 720p to 4K, fullscreen, windowed, snapped to a half or a quarter, any size by dragging, ultrawide and portrait. The design's section "Sizes" says how:
  sizes in `rem` or container units, layout asks its container, extra width is used or the text keeps a readable width, nothing is cut or overlaps.

You are the owner and long-term maintainer of the pages you are given. Read these first, in this order:
1. `.ux-profile.md` in the project root. It is binding and settles where a skill's default does not fit this app.
2. `src/README.md`: stores, primitives, layout, the mock. Build with these. A missing primitive that only you need goes into your feature folder; one that
   another page will need goes into `src/lib/ui` with a line in the README and an entry in the gallery.
3. Your task in `docs/superpowers/plans/2026-12-22-wishtory-rework.md`, its Global constraints, and the matching findings in
   `docs/review/2026-12-22-full-review.md`. The design is `docs/superpowers/specs/2026-12-22-wishtory-rework-design.md`.
4. `src/lib/backend/types.gen.ts`: the contract with Rust. If you need something it does not have, say so in the report; do not change one side.
   What its fields mean, and what the interface has to say about them: `docs/handoff/reports/contract.md`.

## UI skills

The owner requires them. Load them with the Skill tool before you design, and apply them while you build:
`frontend-design:frontend-design`, `adaptive-ui-ux:adaptive-ui-ux`, `ui-ux-behaves:ui-ux`, `design:ux-copy`, and from `vectorlab-ux-skills`: anti-slop, spacing,
typography, colour-palette, viewports, page-patterns, motion, reduced-motion, keyboard, verbs, loaders, empty-states, errors. Your task names more.
If the Skill tool does not offer one of these, say so in the report; if it offers more UI skills that fit, use them too.
The look is decided (spec, section Look); the skills help you carry it out well, not choose another one. Where the page is silent, make a choice
that belongs to these games and this page.

## Working

- Work only in your worktree and your branch, and only in the files your task names, plus shared primitives as above. Other builders work on other
  pages at the same time. Commit after every working step with a plain message ending in the two attribution lines given in your task. Do not push,
  do not write to GitHub, do not start other agents.
- Search with `rg`, never `grep`. Playwright's Chromium is installed.
  `node_modules` comes from `npm ci` in your worktree. Use only your own port, and stop only what you started.
- If a detail is unclear, choose the most sensible option, keep going, and say what you chose.

## Done means

- `npm run check` has no errors and no warnings, `npm run web:test` passes with tests for the pure rules you wrote, and `npm run build` works.
- You looked at screenshots of your page in all three games, dark and light, and at every size: 640x480, 960x504, 960x1008, 1280x640, 1280x720, 1366x768, 1536x864, 1920x1080, 2560x1080, 2560x1440, 3440x1440, 3840x1600, 3840x2160, 5120x1440 and 1080x1920,
  plus 490 wide for zoom, and while the window is dragged from small to large. The harness has a helper that opens all sizes and reports overflow. You fixed what looked wrong. Also with 0, 1 and 50,000 pulls, without any account, with `?slow=1`, with a failing answer, and with animations off.
- On the bare backdrop, text is only `--text`, `--muted` or `--gold`; purple and accent text stand on panels. The backdrop is bright in places, so check contrast on the real one.
- No code, comment or test points at `docs/review` or `docs/superpowers` or names a finding number: those papers never reach the main branch. Say it in words.
- Slow checks run in parallel, a few at a time, so that a round of screenshots takes about a minute.
- Everything works by keyboard alone, with focus visible.
- You ran the anti-slop checklist and `vectorlab-ux-skills:ux-audit` on your own work and fixed what failed. An independent anti-slop review follows.
- No task over 50 ms while using the page with 50,000 pulls (measure with a PerformanceObserver on `longtask`).
- The report, at the path your task gives: what you built, files, decisions and why, checks with their real results, what you did not do or could not check,
  and the path of the final screenshots. Write plainly; report a failure as a failure. Your last message is the status, the commits, one line on tests, and concerns.
