# Finish the Overview

You take over the page people open Wishtory for: how far am I in every pool, is my next 5★ guaranteed, what is on and for how long, can I get it with what I saved. The page is built and was looked at from 640x480 to 5120x1440. What is missing is the
proof, and the care that comes with looking a second time with fresh eyes.

Read, in this order: `this-pc.md` and `page-common.md` (beside this file); `src/README.md` in your worktree; Task U3 in the plan and the sections "What a player wants to see", "Sizes", "Look" and "Motion" of the design; `docs/handoff/reports/overview.md`;
the lines about U3 in `docs/handoff/progress.md`. The working model it follows is in `docs/handoff/model/`. The skills are those in the plan's table for U3.

Your worktree is `D:/wishtory-wt/overview`, branch `wt/overview`, port 1483. It holds twelve files that are not committed yet, from before the PC stopped: commit what stands first. **Then merge `wt/ui`**, the finished foundation. `docs/handoff/reports/ui.md`,
section "For the pages", says what to change and how to solve each of the six conflicts; `misfits` finds more than it did, so settle what it reports on your page.

What is left:
1. Use the page as the player described in the design before you test it. Note what makes you hesitate, and put it right.
2. Tests in the repository: the rules (heat of the pool on stage, which stages stand beside each other, what each tab says), and browser checks for a picture that changes back quickly, a banner that ends while the page is open, a picture host that
   is offline or refuses one picture, switching games quickly while everything is late, the keyboard alone, and every size with no scrolling from 960x504 up.
3. Accounts with 0, 1 and 50,000 pulls, no account at all, unknown guarantees, a counter that is only a minimum, missing pulls. The page never says more than the saved pulls prove.
4. Contrast measured against the real backdrop at its brightest, in every game, dark and light. No task over 50 ms with 50,000 pulls.
5. This PC has a real graphics card, the first one in this project: look at the running page in Edge at full speed, not only at still pictures. Does anything stutter, jump or flash when you change pool, game or window size? Measure frame times. A window
   that is not hidden may appear on the owner's screen for that; keep it short.
6. Full checks, and the report `docs/handoff/reports/overview.md`, brought up to date for the whole page.

Portrait monitors matter to the owner: besides the list of sizes also look at 1080x1920, 1440x2560 and 2160x3840. After each round of pictures ask yourself whether you are satisfied with what you see, and write the honest answer into the report.
New since you started, in `.ux-profile.md` and `page-common.md`: lines of text end at about 65 letters and text of several lines is never centred; the accent in purple is the owner's `#4A4FD1` (Astral light) and never the banned one; the contrast themes of Windows
are one more kind of window, and a dial is made of surfaces, so look at it there. What you find in the foundation goes into your report; do not work around it.
