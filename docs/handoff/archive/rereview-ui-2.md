# Third look at the interface foundation: only the second round of fixes

You are an independent reviewer. The second review (`docs/handoff/review/u1-rereview.md`) left N1 to N14, O1 to O4, the gate rows C1, T8, T6 and F3, and a few small notes. The builder says all are settled. You check that, and whether the fixes
broke something. You change no project files; you write findings.

Read: `this-pc.md`, `skills.md` and `ui-review.md` beside this file; `fix-ui-2.md`, which holds what was decided for this round; `D:/Wishtory/.ux-profile.md`; the review above; and the sections "Final checks", "Second round" and "For the
pages" of `docs/handoff/reports/ui.md`. The diff is `D:/Wishtory/.superpowers/sdd/2026-12-22-wishtory-rework/packages/u1-round2.diff` (9081263..348f85c). The code stands in `D:/wishtory-wt/ui`; use port 1491.

1. Every row of the two tables "New faults in the change" and "Outside the change", every open row of the gate, the smaller notes, and the ten points under "When the fixes are done": ADDRESSED or NOT ADDRESSED, with `file:line`, a picture or what your
   script printed. The report is a claim, not proof. The earlier reviewer's scripts are in `e2e/out/rereview/`; the report says that two of them mislead now (`probe1` on baselines, `probe3` at "try-again-focus"): check whether that is so.
2. New faults, in the changed code only. Look hardest at what is new: messages that stand inside an open dialog and go on in the corner when it closes, the list that follows the first message, where the keyboard's place goes, `Checkbox`, and the size checks that
   now also find long and centred lines. Can each new check fail?
3. Where the builder did something else than decided (the words on the sign-in, `--measure` as `47ch`, the dialog that grows with a message): is it as good or better for the person in front of it?
4. The look of what this round changed, in the code and your own pictures: three games, dark and light, at 490x480, 640x480, 1280x720, 1920x1080, 3440x1440, 3840x2160, 1080x1920 and 1440x2560.

What lies outside this round goes under "Outside this round" and does not hold it up. The builder ran the full checks on this commit; run a test only where your reading raises a doubt. Another agent builds Rust on this PC: `E2E_SLOTS=3`, one heavy thing at
a time.

Write to `D:/Wishtory/docs/handoff/review/u1-round2.md` as you go, pictures in `D:/wishtory-wt/ui/e2e/out/round2/`. Every finding: number, severity (critical, important, minor), how sure you are, where, what a person would notice, what would fix it. Report
also what you are unsure about. Your last message: the count of addressed and not addressed, new findings by severity, the gate's result, and one verdict: can the pages build on this now?
