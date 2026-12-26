# Fourth look at the interface foundation: the third round of fixes

Reviewed: `348f85c..11b0559` in `D:/wishtory-wt/ui`, on 24 and 25 December 2026, by a reviewer who did not build it. The interface ran on its mock in Edge, on port 1491. The desktop app was never started and no data folder was opened. No project file was changed.
Scripts and pictures are in `D:/wishtory-wt/ui/e2e/out/round3/`. Paths below are from `D:/wishtory-wt/ui`.

## In short

- **To verify:** R1 to R8, R10, R11. **10 addressed, 0 not addressed.** R9 stays with the pages by decision.
- **New faults:** 5. Critical 0, important 0, minor 5.
- **Check of the look:** passes. 0 P0, 0 HIGH.
- **Can the pages build on this as it is?** **Yes, on 11b0559.** None of the five changes what a page calls. S2 and S4 are worth fixing before a page puts a `<form>` or a second dialog into a dialog.

## New faults in the change

| No. | Severity | Sure | Where | What a person notices | What would fix it |
| --- | --- | --- | --- | --- | --- |
| S1 | minor | proven | `src/lib/ui/Dialog.svelte`, `keepInView` (`came` calls `show`, about `:46-58`) | A click on the lowest few pixels of a checkbox that is partly below the edge of the dialog's body does nothing. Pressing the button gives focus, the body scrolls at once, and the release lands elsewhere. At 640x480 with a one-line error 18 of 44 px show: a click 2 or 4 px above the edge is lost, 6 px and higher works (`n15`). With 13 px showing, the middle is lost (`n16`). A second click works. Radios in the trial dialog were never lost | Do not scroll when focus came from the pointer (`lastByKey()` is there), or scroll after `pointerup` |
| S2 | minor | proven | `src/lib/ui/hand-on.ts`, the branch that puts focus back on the field (about `:45-50`) | Enter held on the cross of the only message in a dialog: the message closes, focus returns to the field, and the key's repeats go on into it. A dialog with a `<form>` was sent 5 times (`n11`). The link dialog is guarded by its own `!e.repeat`; the kit does nothing for a page's form | Swallow repeated Enter in `Dialog.svelte` (`e.repeat && e.preventDefault()`), so that no page has to know |
| S3 | minor | proven | `src/lib/state/toasts.svelte.ts`, `inDialog` | With two errors in a dialog, a double click on the cross closes both: the second comes to the same place before the second click. It was never read and is gone (`n11`, 640x480 and 1280x720) | Ignore a click with `detail > 1` on the cross, or do not let the next message take clicks for a moment |
| S4 | minor | proven; unsure whether a page will ever do it | `toasts.svelte.ts`, `#isShown` | With a dialog over a dialog, the lower one's message counts as shown. Its ten seconds run behind the upper dialog and it leaves unseen (`n11`). No dialog in the app opens a second today | Count a message as shown only in the topmost dialog |
| S5 | minor | proven | `toasts.svelte.ts` with `inDialog`; `ToastList.svelte` | "Copy error details" in a dialog puts "Error details copied." in the error's place, by key and by mouse. The error cannot be read for ten seconds, which is when somebody may want to compare it; then it comes back and is announced again (`n11`, `n19`) | Say "copied" on the button or beside it in a dialog, not as a message that takes the place |

## Every row to verify

| No. | Verdict | What shows it |
| --- | --- | --- |
| R1 | ADDRESSED | `n1`, `n2`: wrong address, Enter, one or two errors or a success, at 490x480, 640x480, 960x504, 1280x640, 1280x720: the field, its name and its words stay in view; one message stands, with its own space above it (`a-field-error-640.png`, `a-field-error-960.png`) |
| R2 | ADDRESSED | Forced colours, dark and light: an unchecked box is empty, a checked one has its tick, Space toggles (`j-checkbox-active.png`, `f-gallery-dark.png`, `f-gallery-light.png`). `Switch` on and off differ by the knob's place and by fill, also when not available |
| R3 | ADDRESSED | `n1`: a note that comes after four errors is the one that stands and is in view. See "Unsure" for what that hides |
| R4 | ADDRESSED | `n1`, `n2`, `n3`: after a click on a cross, focus goes to no other message; notes expire (0 left after a mouse close with the pointer away) |
| R5 | ADDRESSED | `n7`: the chosen radio gets focus and Space keeps it; a link and a disabled control are passed over; `data-autofocus` is obeyed |
| R6 | ADDRESSED | The upgrade strip reads as decided (`f-shell-light.png`); warning titles in `refresh-help.ts` follow the decision. See "Outside" |
| R7 | ADDRESSED | `m1`: a long line that mixes type sizes, is split into flex items or stands in a textarea is now found. Still passed over: short lines centred by flex, and two one-line paragraphs, both by intent of the rule |
| R8 | ADDRESSED | `n10`: the name of `Checkbox` and `Switch` is the label alone, the hint is the description |
| R10 | ADDRESSED | `n5`: no misfits in the gallery at 375 and 490 |
| R11 | ADDRESSED | `n1`: a click on the empty header or rail with the list open leaves focus on the body; a click on the page gives it to the page |

### The other things the builder reports

| Thing | Verdict | What shows it |
| --- | --- | --- |
| After the last message in a dialog, focus returns to the field | holds | `n1`, `n11`; a dialog without a field takes it itself, with a ring (`i-dialog-focused.png`); a field that has gone: the dialog takes it |
| Held Enter | holds in the link dialog and on crosses | `n11`; `n19`: held Enter on a cross closes one of three, in the corner and in a dialog. See S2 |
| A quoted file name stays in one piece | holds | `failed-light-640x480.png`, `failed-dark-490x480.png` |
| README: accent text not on the purple wash | there | `src/README.md` |

## The orders tried

| Order | What happened |
| --- | --- |
| A success after an error | The success stands, the error is behind it with no sign; after 10 s the error is back and is announced again |
| An older message said again while another is in front | It comes to the front, once |
| A fifth message with errors in front | The oldest note is dropped although it was never seen (the limit of four) |
| A dialog over a dialog | S4 |
| A dialog closed while a message is read, by key and by pointer | Focus back on the account button, the note leaves 10 s later |
| A field that goes away | Focus on the dialog |
| Enter held down | S2 |

## Contrast themes

Forced colours as Edge draws them, dark and light (`f-gallery-*.png`, `f-shell-*.png`, `f-menu-*.png`). What is chosen can be told from what is not: the `Choice`, the switches, the checkboxes, the slider, the tabs and pool tabs (the mark under the chosen one), the current game in the rail, the chosen account in the menu (its tick). Two things that are not about choosing are under "Outside".

## The look of what this round changed

Code and my own pictures: three games, dark and light, at 490x480, 640x480, 1280x720, 1920x1080, 3440x1440, 3840x2160, 1080x1920 and 1440x2560 (link dialog with a message, failed start), plus the contrast themes.

| Item | Result | Evidence |
| --- | --- | --- |
| No banned purple without a source | PASS | No new colour; override below |
| No gradient text, one gradient at most | PASS | None added |
| Display face, weights, scale | PASS | No new face, size or weight (override) |
| P0 Landmarks and `lang` | PASS | Unchanged |
| P0 Real controls | PASS | No click handler on a non-control added |
| P0 Overlays are dialogs, close on Escape | PASS | Tried |
| P0 Custom inputs follow their pattern | PASS | Native checkbox, radios and range |
| P0 Icon buttons have names | PASS | No new one without a name |
| P0 No secrets, no raw HTML | PASS | The quoted name is rendered as text |
| P0 Data through a store | PASS | `toasts` |
| Contrast 4.5:1 | PASS | `c1.mjs`, real pixels, six looks: lowest 4.73 (failed start, Zenless light) |
| Focus visible | PASS | Rings seen on field, checkbox and the dialog itself |
| Controls have labels | PASS | R8 closed |
| Validation states | PASS | The words stay with the field; R1 closed |
| Colour is never the only sign | PASS | Signs, words, shape |
| Text centred, line length | PASS | Nothing centred over one line; 68 letters at most ("about 65") |
| No hype, generic calls, placeholders, emoji, glass | PASS | Diff and pictures |
| Motion in the table, still when asked | PASS | No new motion in the diff |
| Sections, card grids, images | N-A | None in the change |
| Tells counted | 0 P0, 0 HIGH | |

Overrides, unchanged and valid: the purple values of `src/lib/themes.ts` of 0.8.1; three text weights from `.ux-profile.md`.

## Unsure about

- One message at a time means an unread error can stand behind a later success with no count or sign. It comes back after 10 s, or goes to the corner when the dialog closes. This is as decided; a person may still think the error was withdrawn.
- The limit of four can drop a note that was behind errors and never seen.
- That a returning message is announced again follows from its being added anew to the live region. Not heard with a screen reader.
- `start()` prefers the chosen radio, but a dialog whose first control is a tab would focus the first tab, not the chosen one. No dialog has tabs today; not tried.
- At 490x480 with a long error the link dialog's body shows its help text cut through a line, and the checkbox is scrolled out of view. The field is what was decided to stay.

## Outside this round

- Warning titles: `refresh-help.ts` matches sentences that differ from those now in `wt/core` ("could not be read." without a bracket) and "An older link" exists only in `wt/io`; codes are decided for the join.
- Contrast themes: a `Checkbox` that is not available looks like one that is (`Checkbox.svelte`, `var(--off)` is replaced); older than this round.
- Contrast themes: the news dots (`Rail.svelte`, `Tabs.svelte`) are drawn by `background` alone and vanish; older than this round.

## Not tested

- The real app, WebView2 and WebKitGTK; real Windows contrast themes (only Edge's forced colours); a screen reader; a touch screen.
- The unit tests and the type check (the coordinator ran both on 11b0559), the browser suites and the build.
- Whether the builder's new browser checks can fail: not mutated this round.
- A text field clicked while partly hidden, for where the caret lands (the cause of S1 could move it).

## Good, and not to be lost

- One message in a dialog keeps the field and its words in view at every size tried.
- A click no longer moves focus somewhere unseen.
- The contrast themes now show every choice in the kit and the shell.
