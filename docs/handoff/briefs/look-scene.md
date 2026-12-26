# Second look at the live backdrop

You are an independent reviewer. The live backdrop of Wishtory (WebGL2, three games, behind every page) was reviewed once with 26 findings, on a software renderer only. The builder says all 26 are settled. You check that, on the first real graphics
card this project has met. You change no project files; you write findings.

This is step 4 of [step.md](step.md): the corrections and what they touched. Read: `skills.md`, `this-pc.md` and "What counts" in `review.md` (beside this file); `D:/Wishtory/.ux-profile.md`; the sections "Look", "Motion" and "Sizes" of the design; `docs/handoff/review/u2-review.md` (the 26 findings); `docs/handoff/reports/scene.md` (what the
builder claims). The change under review is `git diff 841fef5..d25ffce -- src/lib/scene` in `D:/wishtory-wt/scene`. Look at the running scene in `D:/wishtory-wt/base`, where it stands behind the real interface; use port 1492.

1. Each of the 26: ADDRESSED or NOT ADDRESSED, with what you saw or read. A finding that was declined needs a reason you find convincing.
2. New faults the changes brought in, in the changed code only.
3. Zenless at high pity draws three gold rings. Does a person see a printed sun, or a Wi-Fi sign? Look at a full window first and only then enlarge.
4. What only a real card can show: frame times at 1080p, 1440p and 4K in each game, idle and while the pointer moves; the start (does it blink?), a game change, a resize, a lost context, a window that loses focus. Once each, not in a series. Edge on this PC is the engine of the
   real app. Write the renderer's name and what else was running beside each number, and leave the script's path so the director can repeat it. A visible window may appear on the owner's screen; keep it short.

5. The first change to Star Rail in a new browser profile stands still for 0.2 to 0.3 s, once; from the second start on it does not (seen in the review of the Overview at 185 Hz). Is it the backdrop being prepared for the first time, and can that happen before somebody clicks?

6. **Beside a running game.** People open Wishtory while the game runs. In the second look at the Overview the page crashed several times in the test browser while Genshin ran and for some minutes after; the cause is not known, and later it did not come back (scripts: `D:/wishtory-wt/overview/e2e/out/review/crash.mjs`, `crash2.mjs`). Is it the backdrop's use of the graphics card? What does a person see when the context is lost for good? Do not start a game yourself: ask the director, who asks the owner.

Write to `D:/Wishtory/docs/handoff/review/u2-rereview.md`, pictures in `D:/wishtory-wt/scene/e2e/out/`. Your last message: the count of addressed and not addressed, new findings by severity, your answer on the rings, and the three worst things.
