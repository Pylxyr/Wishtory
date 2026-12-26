# Finish the data core

You take over the data core of Wishtory, a desktop app that keeps years of pull history of three gacha games. For most of that history no server has a copy any more, so a bug that loses, doubles or
mislabels a saved pull is the worst thing that can happen here. An earlier builder fixed the findings of two independent reviews and stopped before the proof was complete. You complete it.

Read, in this order: `this-pc.md` (beside this file); Task R1 and the Global constraints in `docs/superpowers/plans/2026-12-22-wishtory-rework.md`; `docs/handoff/reports/core.md` and `contract.md`;
`docs/handoff/review/r1a-review.md` (storage, import, export) and `r1b-review.md` (odds, download, contract); the lines about R1 in `docs/handoff/progress.md`, which hold rulings that are settled. Then `git log 2a60ff9..HEAD` in
your worktree `D:/wishtory-wt/core` (branch `wt/core`, a9e1374), whose last commit is marked unfinished.

What is left:
1. Look at the unfinished commit first: is it whole, and right?
2. The random histories: longer ones, more kinds of events (files from several tools, refreshes, gaps, clears, restores, languages, both orders), a fixed seed for the ordinary run and a way to run many more. State the rules they
   must keep (every pull exactly once, never a row nobody sent, ids of the game never replaced). When one fails, shrink it, fix the cause, and keep it as a named test.
3. A test that fails without the fix for A4, A6, A7, A8, A9, A14, A17, A19, B20, and for gaps between sources. Show for each that it can fail: undo the fix, see it fail, put it back.
4. Every other finding of A and B, and O1 at the end of `r2-review.md`: say whether it is really closed, with the test or the reason.
5. All checks of the project, `npm run types:check` included (`npm ci` first). On this PC a baseline ran on 2026-12-24; its result is in your task message.
6. Speed: the table in `core.md` measured again in a release build. The director reruns it on a quiet machine, so leave the command in the report.
7. Bring `reports/core.md` up to date: what holds now, not a second history below the first. The owner reads its first section.

`src/lib/backend/types.gen.ts` is a contract that the interface is already built on. If it has to change, say so in the report and in your last message.
`wt/io` is being finished at the same time and merges your branch afterwards; its files are named in Task R2, so stay out of them.
