# What the owner wants

Their words as they stand today; dates and the older ones are in the [ledger](progress.md). The newest word wins.

**The work**
1. An "optimized, better, enhanced, and improved app and codebase". Full freedom over architecture, look and process: "just go with what you think is best", without approval gates.
2. "All implementations must be the best implementation, not just 'good enough'. Doesnt matter how complex." What that means: [standard.md](briefs/standard.md).
3. Beautiful, and no stutter. Endless and complex animations are welcome.
4. Design from the player: what do they want to see, at a glance, without scrolling far?
5. "No phone width anymore. This is a desktop app." From 640 by 480 to 4K, windowed, fullscreen, custom sizes, ultrawide and upright: "always, always".
6. Zenless: a W-Engine's duplicate is "Overclock", shown as stars. One copy is one star, up to five.
7. **Build, review, correct, look again, done** (26 December): "nitpicky but not so much that a super slight nitpick is considered too", and not a test of its own tests or a check of its own checks. How: [step.md](briefs/step.md); what counts as a finding: [review.md](briefs/review.md). Every finding that counts is corrected. This replaces "every finding, whatever its weight".

**How**
1. The main session directs, agents build and review. The strong model for complex tasks, the middle one at high effort for medium tasks and for reviews, the small one for searching (26 December). Which job is which: [step.md](briefs/step.md).
2. **One agent at a time**, builder or reviewer: "And next time, one agent at a time only" (26 December; two before that, since the PC crashed on the 24th).
3. Only the 13 skills of [skills.md](briefs/skills.md). `icm-architect` is for the director's papers.
4. Search with ripgrep, never grep. The newest functions, crates and APIs; look up their changelogs.
5. Tests first, once, and the real output of the last run in the report before anything is called done.
6. Ask before installing something. Log what changes outside the code and `docs` before doing it.

**What must not happen**
1. Nothing reaches `main` before the owner has reviewed everything. No pull request unless they ask. Pushing to `claude/blissful-bell-az7t4c` is allowed.
2. Papers never reach `main`, history included: `docs/handoff/`, `docs/review/`, `docs/superpowers/`, `docs/design/`, `docs/progress.md`, `docs/decisions.md`, `docs/skills-review.md`, `.ux-profile.md`. Guides for users may.
3. What a test or debug run makes never reaches `main`. Test source files may.
4. The real pull history is not opened, read or copied. A look at real data needs a new yes each time.
5. Texts that are pushed name no model, except the attribution line of a commit. `catalog/catalog-signing-key.pem` and `.env` are never committed.
