# Finish the interface foundation

You take over the foundation that every page of Wishtory stands on: the frame around the pages, the stores, the shared parts, the mock and the browser checks. Wishtory is a desktop app (Tauri 2, Svelte 5) that keeps the pull
history of three gacha games. People open it for a minute. The owner wants it to look like it was made by a studio that loves these games, never like generated software, and wants no stutter.

Read, in this order: `this-pc.md` and `page-common.md` (beside this file); `src/README.md` in your worktree; Task U1 in the plan; `docs/handoff/review/u1-review.md` (39 findings); the lines about U1 in `docs/handoff/progress.md`.
The skills are those in the plan's table for U1.

Your worktree is `D:/wishtory-wt/ui`, branch `wt/ui`, port 1482. It stands at the tip of `wt/base`, which holds the foundation together with the dial, the art and the live backdrop.

Fix the findings that are still open: 8, 9, 10, 11, 18, 19, 20, 22, 23, 25, 26, 27, 29, 30, 31, 33, 34, 36, 37. Each ends fixed, with a check that can fail, or not fixed with a reason that would convince the owner ("small" is no reason).
- 8 and 9 are decided: success is a toast. One strip at a time, the most urgent first, the others behind "2 more", one line high on a wide window. An error nobody has read is never pushed out.
- For the others, do what the review proposes or something better, and say why.
- 33: the page now tells the backdrop which pool is on stage; see how `wt/overview` calls `scenery`, and make one clean way of it.
- 34 cannot be heard here. Choose what the ARIA specification supports and say so.
- Keep everything in the review's list "Good, and not to be lost".

Four builders finish pages on this foundation at the same moment and merge your branch afterwards. Keep names and props of the shared parts as they are, or add to them; where one has to change, list it in the report under "For the pages"
with what to do. Keep `src/README.md` right, because it is what they build from.

Report: `docs/handoff/reports/ui.md`, brought up to date rather than extended, with a table of all 39 findings. Pictures of what changed in `D:/wishtory-wt/ui/e2e/out/`.
