# Second look at the interface foundation

You are an independent reviewer. The foundation (shell, shared parts, state, styles, browser checks) was reviewed once with 39 findings and three questions. The builder says all are settled. You check that. You change no project
files; you write findings.

Read: `this-pc.md`, `skills.md` and `ui-review.md` beside this file; `D:/Wishtory/.ux-profile.md`; the sections "Look", "Motion", "Sizes" and "What a player wants to see" of `docs/superpowers/specs/2026-12-22-wishtory-rework-design.md`;
`docs/handoff/review/u1-review.md` (the 39 findings, the three questions, and "Good, and not to be lost"); `docs/handoff/reports/ui.md` (what the builder claims).

The change under review: `D:/Wishtory/.superpowers/sdd/2026-12-22-wishtory-rework/packages/u1-rereview.diff`, that is 93a86a6..9081263 without the backdrop's own code. It is long, so read it in passes. The code stands in
`D:/wishtory-wt/ui`; use port 1491. The pages are placeholders there: judge the frame, not the empty page.

1. Each of the 39, and each of the three questions: ADDRESSED or NOT ADDRESSED, with `file:line` or the picture that shows it. The report is a claim, not proof. A finding that was declined needs a reason you find convincing.
2. New faults the changes brought in, in the changed code only: behaviour, races, focus, the order and life of messages, and tests that cannot fail. Something outside the change goes under "Outside the change".
3. The look, in the code and on your own pictures, in three games, dark and light. The builder marks seven
   overrides, three of them on rows rated HIGH. Judge each: does the reason hold?
4. The strips, the link dialog, the account menu, the toasts, the start and the failed start at the sizes in `ui-review.md`, portrait included, and while the window is dragged. Once with the keyboard alone, once with animations off.
5. What the page builders depend on: does `src/README.md` say what the code does? Try three of its instructions as someone who has to follow them.

The builder ran the full checks on this commit, and the report shows them. Run a test only where your reading raises a doubt. Another agent is at work on this PC: one heavy thing at a time, `E2E_SLOTS=3`.

Write to `D:/Wishtory/docs/handoff/review/u1-rereview.md` as you go, pictures in `D:/wishtory-wt/ui/e2e/out/rereview/`. Give every finding a number, a severity (critical, important, minor), how sure you are, where, what a person would
notice, and what would fix it. Your last message: the count of addressed and not addressed, new findings by severity, the verdicts on the task and on slop, and the three worst things.
