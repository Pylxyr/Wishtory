# Second review of the data core, part A: saving, importing, exporting

You are an independent senior reviewer. You did not build this. Wishtory keeps years of pull history that no server still has. A bug that loses, doubles, mislabels or misplaces a saved pull is the worst thing that can happen here.

The first review of this part is `docs/handoff/review/r1a-review.md` (A1 to A20), with O1 at the end of `r2-review.md`. The builder says all are closed, and that made-up histories in random order found two more ways to lose a pull. You check that.

Read: `this-pc.md`, `skills.md` and `code-review.md` beside this file; Task R1 and the Global constraints in `docs/superpowers/plans/2026-12-22-wishtory-rework.md`; the lines about R1 in `docs/handoff/progress.md`, which hold settled rulings; the first review;
the builder's `docs/handoff/reports/core.md`. The diff is `D:/Wishtory/.superpowers/sdd/2026-12-22-wishtory-rework/packages/r1a-rereview.diff` (2a60ff9..a207243, storage and files only). Another reviewer takes the odds, the download and the contract later.

You have a copy of your own, `D:/wishtory-wt/review-core`, at a207243 with no branch. Break it as you like to see whether a test notices, and put it back with `git checkout -- .`; commit nothing there. `D:/wishtory-wt/core` stays untouched. Build with
`CARGO_TARGET_DIR=D:/wishtory-wt/review-core/target` and `-j 4`; the random histories are several times faster with `CARGO_PROFILE_DEV_OPT_LEVEL=2`.

1. Each of A1 to A20 and O1: ADDRESSED or NOT ADDRESSED, with `file:line` and what shows it. Try the ones the report marks "not tried" yourself (A3, A11, A15, the second test of A2 and of A20).
2. The seven rules of the random histories: are they the right ones, and does the test really check them? A test that rebuilds the rules of the code it checks proves nothing: look at how `world.rs` and `sources.rs` know the truth. What can happen to a real person
   that they never play? Play other numbers than the builder did (from 20001 on) for as long as is sensible.
3. The places where the code gives up a row or joins two: the upgrade that drops second copies, `merge_file.rs`, the rules for ids in `pull_id.rs`, a new name for a known item, the restore in one step. For each: can a real pull go? Build the smallest history you can think of
   that would lose one, and try it.
4. What the report calls "What nothing can tell" and accepts: is each one really undecidable, and is the person told when it matters?
5. New faults the changes brought in, in this diff.

What a person would lose comes first in the report. Write to `D:/Wishtory/docs/handoff/review/r1a-rereview.md` as you go. Every finding: number, severity, how sure you are, `file:line`, the input that shows it, what goes wrong, what would fix it, and whether you
reproduced it. Your last message: the count of addressed and not addressed, new findings by severity, the verdicts "meets the task" and "ready to merge", and the three worst things.
