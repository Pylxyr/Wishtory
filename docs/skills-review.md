# The 13 skills, checked on 25 December 2026

All lie in `$HOME\.claude\skills` and were read in full from there. Twelve were installed. `animate` was missing; the owner then said "install that animate", so it was
added from `emilkowalski/skills`, the source of the other motion skills. The files of the other twelve did not change (compared by checksum). No other skill is used.

## What each one does

**ui-ux-pro-max.** A searchable collection of styles, palettes, font pairs, UX rules and rules per framework, with a script that puts together a design system.
Use it for a new screen or a whole look, and for single questions (`--domain ux`, `--stack svelte`). Needs Python 3 (`python` on Windows), no packages and no network.

**emil-design-eng.** Principles and exact values for interface polish: when to animate, curves, durations, pressed states, where a popover grows from, tooltips.
Use it to build or review a component when no narrower skill fits. Needs nothing. Reviews come as one table: Before, After, Why.

**animate.** Builds one animation in a fixed order: should it move at all, why, with which tool, which properties, which curve and time, how it is interrupted, how it leaves.
Use it for new movement, with `RECIPES.md` for common parts. Needs the project's own motion tokens; adds no library for something simple.

**review-animations.** A strict review of movement in code against ten rules, with values in `STANDARDS.md`. It ends in a table and in Block or Approve.
Use it on every change that moves something. It reviews only and needs the code with line numbers.

**interrupt-ui.** Interrupts every animation at 30 and 70 percent, five times in a second and with Escape, and finds jumps, restarts, lost clicks and blocked pages.
Use it for dialogs, menus, tabs, toggles and messages. Needs a running page with demo data and a browser that can record each frame.

**fix-layout-shift.** Loads every page on a slow connection without a cache at a phone's and a desktop's width, records what moves, fixes the cause and proves it with a video before and after.
Use it for content that jumps, on load and later. Needs a browser through Playwright and `ffmpeg`; both are here (Edge, and ffmpeg on the path).

**animation-performance.** Finds why an animation drops frames: property, busy main thread, inherited CSS variables, large blur. Names the cause before it changes anything.
Use it for whatever runs on scroll or in every frame. Needs a recording on a real screen; a fast PC alone proves nothing.

**hallmark.** Keeps pages from looking generated, with a list of gates and a checker (`sloplint.mjs`). Here only `audit`, which reports and changes nothing, in its scope for app screens.
Use it because the prompt names it; on an existing design it must be named. Needs Node, and `puppeteer-core` for its own pictures, which is not installed.

**tdd.** A test that fails for the right reason, then the smallest fix, then the test again. The report names both runs.
Use it when tests first are asked for, as they are here, or for a bug with a cheap test. Needs a test path that exists.

**principle-prove-it-works.** Before something counts as done, check the real thing: run it, read the value, look at the difference. "It compiles" is no proof.
Use it at the end of every task. Needs a check that can be repeated, best as a script.

**principle-experience-first.** Where convenience for the builder and delight for the user collide, choose delight. Fewer things, finished ones; every control needs a reason.
Use it for decisions on product, screens and scope. Needs nothing.

**principle-foundational-thinking.** Get the shape of the data right before the logic, and ask what happens when two parties change it at once.
Use it when a requirement is unclear or a central type is chosen. Needs nothing.

**typescript-best-practices.** Rules for types: variants with a `kind`, branded values, `unknown` for foreign data, no `as`, complete switches, real tests instead of mocks.
Use it for every `.ts` file and the script part of `.svelte` files. Examples in `references/patterns.md`. Needs TypeScript.

## Where a skill conflicts with the prompt

| Skill | Conflict | What holds here |
| :--- | :--- | :--- |
| **tdd** | It skips the test when one is expensive or impractical. The prompt wants the failing test first | The prompt. For something only the eye can judge, the failing check is a measurement in the browser, and the log says so |
| **typescript-best-practices** | Its first line asks for `type-system-discipline`, and it points to `boundary-discipline`. Neither is on the list or installed | Its own table and examples are used, those two are not |
| **ui-ux-pro-max** | It writes to `design-system/` in the project root and wants an existing design left alone. The prompt wants the output in `docs/design/` | `--output-dir docs/design`. The decided look of the app stays; its output is a second opinion, and `design/spec.md` says what was taken from it |
| **hallmark** | Its rules for new pages (a dealt theme, a hero, four questions first) contradict an existing app | Only `audit`, scope `app`. No theme, no redesign. Its folder `.hallmark/` is not created |
| **fix-layout-shift, ui-ux-pro-max** | They test at a phone's width. The owner then decided: "no phone width anymore. This is a desktop app" | 960 by 1008 (half a 1080p screen) and 1440 by 900, and all window sizes of the app from 640 by 480 up |
| **fix-layout-shift** | It installs `playwright-core` and a recorder, and puts videos into the project | The project's Playwright and the installed Edge are used. Videos go to `e2e/out/`, which git ignores |
| **tdd, review-animations, typescript-best-practices** and the three **principle-** skills | They are marked so that only a person can start them. The prompt tells me to use them, one of them "by name" | Started by name where the app allows it, otherwise read from their file and followed |

## Where the skills disagree with each other, or with the app

- **Leaving:** `ui-ux-pro-max` wants acceleration for things that leave; the four motion skills ban `ease-in`. The motion skills hold, because the prompt lets them check the design.
- **Buttons while something runs:** `ui-ux-pro-max` disables them, `interrupt-ui` never makes anybody wait for an animation. Both hold: a button waits for the work, never for a movement.
- **Endless movement:** `review-animations` blocks what only looks good on something seen often. The owner welcomed endless, complex animations. So the backdrop and the 5★ reveal may be rich, and everything people press all day stays quick or still.
- **Fonts, icons and libraries** that `ui-ux-pro-max` proposes (Google Fonts by link, Phosphor for React, GSAP) are not taken: the app has no network in its window, uses Svelte, and has its own fonts and icons.
- Other skills they point to (`choreograph`, `gestures`, `break-ui`, `remove-animations`, `pick-ui-library`, `improve-animations`, `find-animation-opportunities`, `animate-expo`) are neither installed nor used.

## Added later: `icm-architect` (25 December, 23:43)

- **What:** designs or repairs folders of plain text so that an agent with no memory finds its way: a small entry page, one job for each folder, exact inputs, a check at the end of every step.
- **When:** the director's papers, a new project, a grown pile of notes. Not for builders or reviewers; their list stays at 13.
- **Needs:** nothing; Python only for its four small scripts, which read and write local files. `viz.py` makes a page that loads two scripts from the internet.
- **Conflict:** it wants `AGENTS.md` at the root and approval before moving files. Here the entry page is `docs/handoff/HANDOFF.md`, and the owner gave the director a free hand over the process. All its own rules may be broken with a reason written down; the reasons stand in `decisions.md`.
