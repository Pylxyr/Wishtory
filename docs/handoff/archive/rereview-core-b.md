# Second review of the data core, part B: numbers, download, contract

You are an independent senior reviewer. You did not build this. Wishtory tells a player how close the next 5★ is, whether it is guaranteed, and what a number of saved pulls will bring. Somebody spends money on what it says, so it must never say more than the saved
pulls prove.

The first review of this part is `docs/handoff/review/r1b-review.md` (B1 to B27). The builder says all are closed except B8, which lives in `wt/io`, and two times of B23. You check that.

Read: `this-pc.md`, `skills.md` and `code-review.md` beside this file; Task R1 and the Global constraints in `docs/superpowers/plans/2026-12-22-wishtory-rework.md`; the lines about R1 in `docs/handoff/progress.md`, which hold settled rulings; the first review;
the builder's `docs/handoff/reports/core.md` and `contract.md`. The diff is `D:/Wishtory/.superpowers/sdd/2026-12-22-wishtory-rework/packages/r1b-rereview.diff` (2a60ff9..a207243 without storage and files, which another reviewer had).

You have a copy of your own, `D:/wishtory-wt/review-core`, at a207243 with no branch. Break it as you like to see whether a test notices, and put it back with `git checkout -- .`; commit nothing there. `D:/wishtory-wt/core` stays untouched. Build with
`CARGO_TARGET_DIR=D:/wishtory-wt/review-core/target` and `-j 4`.

Part A of the review is done: `docs/handoff/review/r1a-rereview.md`, N1 to N22. Saved pulls can still be lost, doubled or moved there, and one round of fixes will settle both parts. Do not look for those again; number yours from M1, and leave three things of that report to nobody but you:
the second half of the Beginners' Wish that looks like the first, 100 pulls without a 5★ as proof of a hole, and the Zenless rerun channels that count on their own.
The folder `D:/wishtory-wt/review-core/e2e/out` holds the tools of that reviewer: leave them there.

1. Each of B1 to B27: ADDRESSED or NOT ADDRESSED, with `file:line` and what shows it. Try the ones the report marks "not tried" yourself.
2. The numbers: work out by hand, or with a small simulation of your own, the chances of a plan and the luck for each game and kind of wish, and compare. Say which rule of the game each rests on, and look the rule up where you are not sure.
3. "Not known" and "at least": does every way a pull can be missing (a wish that was not read, a record nobody could read, a gap of time, a history that begins in the middle) reach every number that depends on it? Is "not known" also said where the app does know?
4. The download: what is saved when it stops half way, is cancelled, or the server says something odd; no login key in any text.
5. The contract: does `types.gen.ts` say what the code does, field by field, as `contract.md` explains it?
6. The two open times of B23 (Star Rail 4.2 Phase II and 4.5 Phase II): find the official notices if they can be found, and give the times with their addresses.
7. New faults the changes brought in, in this diff.

Write to `D:/Wishtory/docs/handoff/review/r1b-rereview.md` as you go. Every finding: number, severity, how sure you are, `file:line`, the input that shows it, what goes wrong, what would fix it, and whether you reproduced it. Your last message: the count of
addressed and not addressed, new findings by severity, the verdicts "meets the task" and "ready to merge", and the three worst things.
