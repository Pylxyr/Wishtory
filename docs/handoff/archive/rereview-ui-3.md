# Interface foundation, look at the third round

A short, scoped look. You reviewed round 2 and found R1 to R11 (`docs/handoff/review/u1-round2.md`). The builder has settled them on `wt/ui`, 348f85c..11b0559, nine commits. Every page is built on this next.

Read: `fix-ui-3.md` beside this file, which holds the decisions; the section "Third round" of `docs/handoff/reports/ui.md`; the diff `D:/Wishtory/.superpowers/sdd/2026-12-22-wishtory-rework/packages/u1-round3.diff`. Port 1491, `E2E_SLOTS=3`. Change no project file.

1. R1 to R8, R10 and R11: ADDRESSED or NOT ADDRESSED, with what shows it. Use your own scripts again. R9 stays with the pages, by decision.
2. What is new and touches every page: which message stands in a dialog and when its time runs (`toasts.svelte.ts`), where focus goes after a key and after a click (`hand-on.ts`), what keeps a field in view and where a dialog starts (`Dialog.svelte`). Think of orders the
   builder may not have tried: a success after an error, the same message twice while another stands in front, a dialog over a dialog, a dialog that closes while a message is being read, a field that goes away, Enter held down.
3. Contrast themes, dark and light: what is chosen can be told from what is not, everywhere in the kit and the shell.
4. The look of what this round changed.
5. New faults in this diff. What lies outside it goes in one line at the end.

Write `docs/handoff/review/u1-round3.md` as you go, in the form of the last one. End with the count, new findings by severity, and whether the pages can build on 11b0559 as it is.
