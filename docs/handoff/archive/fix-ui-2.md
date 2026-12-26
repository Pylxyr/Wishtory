# Interface foundation, fix round 2

The second review is `docs/handoff/review/u1-rereview.md`: 38 of the 39 are settled, one was declined for a good reason, and there are 14 new faults, 4 older ones and three open rows in the check of the look. Settle all of
them in `D:/wishtory-wt/ui` (branch `wt/ui`, from 9081263, port 1482). The section "When the fixes are done" of the review is your list to check against. Each fix of behaviour gets a check that you have seen fail without it.

## Decided

| No. | Decision |
| :--- | :--- |
| C1 | Star Rail's light accent goes back to the owner's own `#4A4FD1` from 0.8.1, in `themes.ts` and in the scene's demo. The design already says so. Measure contrast again, on the washes and on the real backdrop too |
| T8, N7, N9 | No line of text is longer than about 65 characters, in the strip and in the list. A strip is 56 px high from 1280 px wide upwards for every message we write ourselves. One way there: the title on the first line, the text under it at 14 px, the buttons beside both. Shorten our own words to fit, for example "Genshin could not be refreshed: the sign-in has ended" and "In Genshin, open Wish, then History, let it load and refresh again." What to do next stays readable without a click. Longer words from the core may take more lines. If another arrangement looks better, take it and say why |
| T6 | Text of more than one line is never centred, here and in `EmptyState` for every page. A heading or a single line may be |
| N1 | Only on the pages of a game |
| N4 | A running refresh comes first |
| N5 | Say what failed. If only the status is missing, nobody loses anything they can see, so ask yourself whether it needs a message at all |
| N6 | Title, tabs, account and Refresh stand on one baseline, within 1 px, in all three games |
| N14 | What cannot be used loses its colour and its line everywhere, the switch and the lone icon button included. One rule, no exception in the README |
| O1 | Messages are usable while a dialog is open, by pointer and by keyboard, and neither closes the dialog nor covers its buttons |
| O2, O4 | As the review says, with a check at every size with the core's longest sentence |
| O3 | You keep "Try again". The core will open the history anew on the next call; that is the task of `wt/io`. Let the mock fail once and then work, so that the way back is checked |
| F3 | "Download all pulls again" in the link dialog becomes a checkbox, because it only counts after "Read pulls" |
| I14, MO14 | Stay: the rail's letters are set in each game's hand, and things close at once by decision. Write them down as recorded, not as overrides |
| Overrides | The source of "Violet" is `src/lib/themes.ts` of 0.8.1. SEC2, FM4, the view transition and the arrow pointer need none |

N2, N3, N8, N10 to N13 as the review proposes, or better. The three smaller notes under the table of new faults and the two on wording ("history" four times in the open list, "Import or export"): fix them, or say in one line each why not.
A short panel beside a tall one is mostly empty now (24): one sentence in the README tells page builders to put panels of like height side by side.

## Handing back

The full checks on the last commit, `E2E_SLOTS=3`, one heavy thing at a time. Look at your own pictures of the strip, the list, a message over a dialog and the failed start, in three games, dark and light, from 490 wide to 5120 and in portrait, and
ask yourself whether you are satisfied. Then bring `docs/handoff/reports/ui.md` up to date: what holds now, a table of this round with the check that proves each row, and the gate again. Commit after every step, do not push. Another reviewer looks at
exactly this round afterwards.
