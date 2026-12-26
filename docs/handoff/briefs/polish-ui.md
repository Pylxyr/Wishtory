# Interface foundation, small things after its last review

The fourth look (`docs/handoff/review/u1-round3.md`) passed the foundation at 11b0559 with five minor faults. Since 26 December `wt/ui` also holds the finished Overview (a490a00): it is the first page that has to stay as good as it is. Settle them in `D:/wishtory-wt/ui` (branch `wt/ui`, port 1482) before the Settings pages are finished, because those put forms into dialogs. Change nothing a
page calls. Each fix of behaviour gets a check that you have seen fail without it. `this-pc.md` and `skills.md` beside this file hold.

## Jobs

One builder each, one after the other, because they share files ([step.md](step.md)). All in `D:/wishtory-wt/ui`. For every step also: `.ux-profile.md`, and `src/README.md` in the worktree for the parts of the kit it touches.

| Job | Does | Reads | Ends when |
| :--- | :--- | :--- | :--- |
| A | **Nothing jumps, and the looks:** refresh in its own place, nothing pushes the page by itself, the window waits for its fonts, a key moves nothing; marks in the rail, gold, `::backdrop`, swatches, Star Rail's tabs in contrast themes | The rows of these names in the tables below; `docs/design/spec.md`: "For every screen", "1. The frame", and "10. Settings" for the swatches; `docs/design/changes.md`: "Measured" and "Layout" | A check in `e2e:shell` sees no layout shift through a start, a refresh and a change of game by key; pictures of the marks, the golds and the swatches |
| B | **What opens can turn round, messages and dialogs:** transitions and ways out, menus, tooltips, curves, reduced motion; S1 to S5, an error and what comes after it, many unread errors | The other rows below; `docs/design/spec.md`: "Motion"; `docs/design/changes.md`: "Motion"; `docs/handoff/review/u1-round3.md`: "New faults in the change" | One check for each of S1 to S5 and for the two on errors; everything that opens closes again halfway with a click |

Then one review of both ([review.md](review.md)). The motion skills are the reviewer's.

Job A is built: a490a00..5055ab8, part "Polish, job A" in `docs/handoff/reports/ui.md`. Seen by the director, for the review: in the theme picker the wide first swatch pushes the first row out of line with the rows below.

Job B is built: 5055ab8..034b2c7, part "Polish, job B" there. For the review: the Overview check "a picture that changes back while the next one fades in", chronicled, fails now and then with four windows at once and did not before job B. The question is whether a person could ever see that fault, not whether the check can be made calm.

| No. | Decision |
| :--- | :--- |
| S1 | A click never makes the body scroll between press and release: scroll for the keyboard, and after a click only when it is over |
| S2 | As proposed, in `Dialog.svelte`, so that no page has to know |
| S3 | The second click of a double click closes nothing it was not aimed at |
| S4 | A message counts as shown only in the dialog that is in front |
| S5 | "Copy error details" says "Copied" on the button itself, in the corner too, and is announced once. No message of its own |
| Contrast themes | A `Checkbox` that is not available looks like it; the news dots of the rail and the tabs can be seen |

## Raised to the best version (`standard.md`)

| What | The version we want |
| :--- | :--- |
| An error and what comes after it | A message knows which action it is about. When that action works on the second try, its error goes for good. Any other message never hides an unread error: it stands with it, or a count says that one is waiting |
| Many unread errors | They fold into one with "3 more" and never cover the page bar |
| Menus, dialogs and messages leave as they come | A short way out, in each game's own hand. Nobody waits for it: focus and the next click count at once |
| The marks in the rail | "GI", "SR" and "ZZ" are what anybody would write. Draw a mark of our own for each game, in its own shapes, no copy of a logo. Put both in front of you at real size, in six looks, and take the better one; say why |
| Gold in the light look | It looks like bronze. Gold as a surface and as a sign may shine; only small text needs the dark one. Two values, each measured |
| `::backdrop` | A shade in every engine the app runs in, also an older WebKitGTK that hands no tokens to it |
| Star Rail's tabs in contrast themes | The mark of the chosen one can be seen (found by the builder of Overview) |

Then all checks once, a part "Polish" with these rows in `docs/handoff/reports/ui.md`, a commit after every step, no push.

## From the design and the motion pass (`docs/design/spec.md` and `docs/design/changes.md`)

These come first, because all pages stand on them. Every row of `changes.md` with "polish" in its last column is yours; the values stand in the table "Motion" of the spec. In short:

| What | Done means |
| :--- | :--- |
| Refresh shows its progress in its own place | "Character, 143 new" and Cancel where the button was, growing to the left into the free part of the bar. At 640 wide the number and a cross. The strip `running` goes. A check records layout shifts from the click to the end: none. The other strips stay |
| Nothing pushes the page by itself | News that nobody asked for (catalog, upgrade) comes with the first content or with the next change of page or game. Until then the dot in the rail |
| The window waits for its fonts | `window_ready` is called when Onest and all three display faces are loaded, with an end after 1 s in case one never comes. In a browser they are preloaded. A check: the page tabs do not move during the start or the first change to another game. Today they move by up to 13 px |
| A key moves nothing | `Ctrl+1` to `3`, `Ctrl+,`, `F1` and the arrows change at once: no view transition starts |
| What opens can turn round | Menu, Strips' list, "Why?", dialog and its shade, side panel, tooltip and toasts with transitions and `@starting-style`, and a way out shorter than the way in. The state changes with the click, never when a movement ends; a closing dialog lets clicks through. Then `interrupt-ui` with a real pointer: at 30% and 70%, five times in a second, Escape halfway, a click on the page behind. On WebKitGTK `overlay` may not exist, so what leaves the top layer must still look right there |
| Menus grow from their button | Genshin from 0.97, Star Rail opens along its edge, Zenless in three steps. All within 150 ms |
| Tooltips | From 0.97 at their control; the next one beside it at once and without movement |
| Curves | `--ease-in` goes, `--ease-in-out: cubic-bezier(0.77, 0, 0.175, 1)` comes for what changes its place |
| Reduced motion | The system's setting keeps fades of at most 150 ms and drops movement; "Show animations" off turns off everything. `motionOn()` stays the question for movement |
| Swatches | A choice whose options are pictures of themselves, for the ten themes in Settings: base and accent, the name below, arrows, a contrast theme. In the kit, with a place in the gallery |

`review-animations` and `interrupt-ui` run in the review.
