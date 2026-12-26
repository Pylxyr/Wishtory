# Third look at the interface foundation: the second round of fixes

Reviewed: `9081263..348f85c` in `D:/wishtory-wt/ui`, on 24 December 2026, by a reviewer who did not build it. The interface ran on its mock in Edge, on port 1491. The desktop app was never started and no data folder was opened. No project file was changed.
Scripts and pictures are in `D:/wishtory-wt/ui/e2e/out/round2/`. Paths below are from `D:/wishtory-wt/ui`.

## In short

- **To verify:** 37 rows and points. **37 addressed, 0 not addressed.**
- **New faults:** 11. Critical 0, important 2, minor 9.
- **Check of the look:** passes. 0 P0, 0 HIGH.
- **Can the pages build on this now?** **Yes.** The two important faults sit in `Dialog.svelte` and `Checkbox.svelte` and can be fixed without changing what a page calls.

## New faults in the change

| No. | Severity | Sure | Where | What a person notices | What would fix it |
| --- | --- | --- | --- | --- | --- |
| R1 | important | proven | `src/lib/ui/Dialog.svelte:81-84`, `:103-108` | Messages in a dialog take the body's room and only the field itself is kept in view. After a wrong address and Enter, the words that say what is wrong are scrolled away: at 640x480 and 960x504 with two errors, at 490x480 with one long one (`a-field-error-640.png`: the field has a red edge and no words). The hint and "Download all pulls again" go the same way, at 640x480 already with one short and one long message (`d-genshin-dark-640x480.png`). The message box is also cut through a message, and the first one touches the field | Keep the field's whole block in view (field and its words), not only the control, also when the words appear. Give the messages less height in a low window, for example only the newest with a count |
| R2 | important | proven | `src/lib/ui/Checkbox.svelte:31`, `:34` | In a Windows contrast theme (forced colours) an **unchecked** box shows a tick, so "Download all pulls again" looks switched on. The tick is hidden only by `color: transparent`, which forced colours replaces (`sheet7.png`) | Hide the sign with `visibility` and show it under `input:checked` |
| R3 | minor | proven | `Dialog.svelte:84` with `ToastList.svelte:27-28` | A success or note that arrives in a dialog after errors is not seen. It goes into the upper live box, and the list is scrolled to its bottom. After four errors the note stood at y -93 to -21 in a box from 209 to 411 (960x504); also at 640x480 and 1280x720 | Scroll the message that came last into view, not the end of the box |
| R4 | minor | proven | `src/lib/state/toasts.svelte.ts:62-70`, `:86`, with `hand-on.ts:34` | Three toasts, the error in the middle closed with the mouse, pointer moved away: focus goes unseen to a note; when the other note expires and takes focus with it, the last one is held. It never leaves, and neither does any later note, until something else is clicked (a later note was still there after 60 s). The handing on of focus is older; holding every later note is new with N11 | Hold for keyboard focus only when the ring shows, or hand on focus only when it came by keyboard |
| R5 | minor | proven | `Dialog.svelte:44-45` | A dialog now focuses the first control in the page's order. With a `Choice` whose second option is chosen, focus goes to the first, unchosen one, and Space changes the choice from b to a. A link in the help text takes focus from the field below it. A page cannot say otherwise, because `autofocus` is overridden. No dialog on a page branch has either today (`n7.mjs`) | Prefer `input:checked` in a radio group, leave links out, skip disabled ones, and honour a mark such as `data-autofocus` |
| R6 | minor | sure | `src/shell/messages.svelte.ts:84`, `:93-94` | Two sentences say less than before. "Genshin was refreshed, with one thing to know" names nothing. The upgrade message no longer says that the history from before is kept, so "Show the safety copy" is not explained | Title the first by what happened ("One banner could not be read"). "The doubles are gone. A safety copy from before is kept." |
| R7 | minor | proven | `e2e/harness.mjs:113-131`, `e2e/shell.mjs` ("covers none of its buttons", "stays in view") | The new checks can fail (below), but they miss: a long line that mixes type sizes or is split into flex items, centring by flex, text in a textarea. The dialog checks look at buttons and at the field, not at a checkbox or the field's error, which is why R1 passes | Group pieces of a line by overlap, not by their bottom edge. Add the field's words and every `input` to the dialog check, with a wrong value and two messages |
| R8 | minor | proven | `Checkbox.svelte:17-21` (the same in `Switch.svelte`, older) | A screen reader hears the hint twice. The name is "Count everything again Takes a minute." and the description "Takes a minute." | `aria-labelledby` on the words of the label alone |
| R9 | minor | proven | `messages.svelte.ts:46-52`, `library.svelte.ts:19` | When the list of accounts cannot be read again, Accounts and Import now say nothing. The report admits it and leaves it to the pages | Keep the strip on these two pages until the pages say it, or make it a named task for U-pages |
| R10 | minor | proven; unsure whether new | `src/lib/ui/Notice.svelte:56-63`, gallery | At 375 wide the gallery scrolls sideways (317 in 311): a strip `Notice` in a panel is 22 px wider than the panel. Nothing happens at 490, the narrowest width the profile asks for | Let `.words` and `.buttons` shrink, and check the gallery at 375 |
| R11 | minor | proven | `src/shell/Strips.svelte:30-32` | A click on the empty header or rail with the list open closes it and puts focus, without a ring, on "2 more". Space or Enter then opens it again | Give focus back only after Escape or when the focused row has gone |

## Every row to verify

### "New faults in the change"

| No. | Verdict | What shows it |
| --- | --- | --- |
| N1 | ADDRESSED | `messages.svelte.ts:46-48`, `:69`. `probe2`: nothing on settings, about, transfer, accounts. See R9 |
| N2 | ADDRESSED | `hand-on.ts:14-18`. `probe1`: after Escape focus is on "2 more". Submitting the dialog from the list: focus on the page, not the body |
| N3 | ADDRESSED | `Strips.svelte:15-26`. `probe3`: gap 4 px at 640 and 1280. The gap stays 4 px after Ctrl+2, Ctrl+, and F1 with the list open, also with a running refresh first |
| N4 | ADDRESSED | `messages.svelte.ts:40`. `probe2`: `stopVisible: true` |
| N5 | ADDRESSED | `catalog.svelte.ts:61-75`, `messages.svelte.ts:68-75`. `probe2`: only the status fails, no strip; 828 items, 3 banners |
| N6 | ADDRESSED | `PageBar.svelte:33`. Title, tab, account and Refresh equal at 960, 1366, 3440, 3840 and 1080x1920 in all games. At 490 and 640 the tabs have their own row and the other three are equal |
| N7 | ADDRESSED | `n4.mjs`: 30 messages of our own (six reasons, refreshed, warning, running, upgrade; three games) at 1280, 1366, 1920, 3440, 3840, 1080x1920, 1440x2560: none above 56 px (at the 16 px base), longest line 68 letters. The core's long sentences make 74.8 px, as decided |
| N8 | ADDRESSED | `Strips.svelte:22-25`. `probe1`: `expanded: "false"`, `reallyOpen: false` |
| N9 | ADDRESSED | `Notice.svelte:52`. Sign on the first line in strip, list and toasts (`sheet2.png`, `sheet3.png`) |
| N10 | ADDRESSED | `Strips.svelte:69-72`. Straight lines between rows in all three games |
| N11 | ADDRESSED | `toasts.svelte.ts:62-70`, `:86`. `probe2`: both messages left after 11 s under the pointer. See R4 |
| N12 | ADDRESSED | `Tabs.svelte:68`. `sheet8.png`: the mark ends above the next row |
| N13 | ADDRESSED | `src/README.md:158` |
| N14 | ADDRESSED | `IconButton.svelte:25`, `Switch.svelte:31-34`, `Checkbox.svelte:34-37`; no half-transparency left but the skeleton's. Menu rows use `--muted` (`Menu.svelte:135`), which also has no colour |

### "Outside the change", of the second review

| No. | Verdict | What shows it |
| --- | --- | --- |
| O1 | ADDRESSED | `Dialog.svelte:83-84`, `toasts.svelte.ts:49-57`. `probe1`, `probe2`: the cross closes its message, the dialog stays, "Read pulls" is not covered at 640, 960, 1280. A note said in a dialog goes on in the corner when it closes and still leaves after 10 s. A message from before the dialog stays outside it, dimmed, like the page. See R1, R3 |
| O2 | ADDRESSED | `App.svelte:50-52`, `EmptyState.svelte`. 16 pictures from 490x480 to 3840x2160 and upright, dark and light: no misfits, "Try again" reachable (`sheet5.png`) |
| O3 | ADDRESSED for this round | `mock/index.ts:102-106`. Tab, Enter on a failed start leads into the app. The real core is not fixed yet, see "Outside this round" |
| O4 | ADDRESSED | `App.svelte:50`, `level={1}`: one `h1`, "Wishtory could not start" |

### Open rows of the gate

| Row | Verdict | What shows it |
| --- | --- | --- |
| C1 | ADDRESSED | `themes.ts:20` and `scene/demo/themes.ts:8` hold `#4a4fd1`; `git show origin/main:src/lib/themes.ts` has `#4A4FD1` at line 13. Measured on real pixels in Star Rail light: 5.04 at least |
| T8 | ADDRESSED | `tokens.css:39`. Longest line: 68 in strip and list, 63 in the dialog, 66 on the failed start |
| T6 | ADDRESSED | `EmptyState.svelte:22`. No centred text of more than one line in any state |
| F3 | ADDRESSED | `LinkDialog.svelte:33`, `Checkbox.svelte`. Space toggles it. See R2 |

### Smaller notes

| Note | Verdict | What shows it |
| --- | --- | --- |
| The account menu closes when the box of messages scrolls | ADDRESSED | `Menu.svelte:103`; `probe3`: the menu is still there |
| `Menu.svelte` uses the place as key | ADDRESSED, declined with a reason that holds | Two rows can have the same words and a row keeps no state |
| A notice in a narrow panel breaks its title | ADDRESSED | `sheet8.png`: the buttons go below. See R10 for 375 |
| "History" four times in the open list | ADDRESSED | Three now: the core's sentence, the game's page, "Use a history link" |
| "Import or export" | ADDRESSED | `AccountMenu.svelte:17` |

### The ten points under "When the fixes are done"

| Point | Verdict | From |
| --- | --- | --- |
| 1 No message about the history on Settings, About, Import, Accounts | ADDRESSED | N1 |
| 2 Focus after Escape is on something visible | ADDRESSED | N2 |
| 3 List and first message never overlap | ADDRESSED | N3 |
| 4 "Stop refresh" is seen whenever a refresh runs | ADDRESSED | N4 |
| 5 Only the status fails: no false words | ADDRESSED | N5 |
| 6 One baseline | ADDRESSED | N6 |
| 7 A message over a dialog closes by pointer and key, the dialog stays | ADDRESSED | O1 |
| 8 The failed start passes with the longest sentence | ADDRESSED | O2 |
| 9 No line longer than the measure, nothing centred | ADDRESSED | "About 65": 68 at most |
| 10 Star Rail's light accent is the owner's | ADDRESSED | C1 |

## The two scripts the report calls misleading

Both claims are true.

- `probe1`, baselines: prints 41.4, 39, 41.4, 40.7. It prepends its marker to the box, and a flex box moves it. `probe3` and my own measure, which put the marker in the line, print four equal numbers.
- `probe3`, "try-again-focus": in 6 runs of it, 3 stopped with "waiting for the button Try again" (a race: the fault ends before the page has asked) and 3 passed, with focus on `#page`.

## Where the builder did something else than decided

- **Words on the sign-in** ("Refresh once it loads."): as good. One line in all three games, and it still says what to do. "It" can only be the history just opened.
- **`--measure: 47ch`:** better. It gives the decided 65 letters; `65ch` gave more than 85.
- **The dialog grows with a message:** good in a tall window. The buttons move by half the message's height when it comes and again when a success leaves after 10 s, which is small. In a low window the dialog cannot grow and the body pays: R1. There it is worse than what was decided for, "covers no button and loses nothing".

## Can each new check fail?

Yes for the two new size rules: injected into the page, `misfits` reported a line of 99 signs (plain, and split by `<b>`, and in a button) and centred text of two lines. What it misses is in R7. For the behaviour checks I read `e2e/out/r2/mutations.txt` and the diff of `shell.mjs` and found none that cannot fail; I did not repeat the 34 mutations or run the suites.

## The look of what this round changed

Code and my own pictures: three games, dark and light, at 490x480, 640x480, 1280x720, 1920x1080, 3440x1440, 3840x2160, 1080x1920 and 1440x2560 (strip, list, dialog with messages; the failed start in both looks).

| Item | Result | Evidence |
| --- | --- | --- |
| No banned purple without a source | PASS | C1; override below |
| No gradient text, one gradient at most | PASS | This round adds none |
| Display face, weights, scale | PASS | No new face or size; 400, 500, 600 and the display weights (override) |
| Contrast 4.5:1 | PASS | `c1.mjs`, real pixels under strip, header, list, dialog, failed start, six looks: lowest 4.74 (failed start, Zenless light, still backdrop) |
| Widths and section padding vary; full-bleed | N-A | No page sections |
| No repeated 3-column grid; one dominant element | N-A | None in the change |
| Radius is a scale | PASS | The game tokens; list rows have none by intent |
| No scaling hover, no glass, no emoji | PASS | Diff and pictures |
| No hype, generic calls, placeholders | PASS | Diff read; wording points in R6 are not tells |
| Metrics real or labelled | PASS | Counts come from the stores |
| Sample content labelled | N-A | The gallery is not in the build |
| P0 Landmarks and `lang` | PASS | `main`, `nav`, `header`, `lang="en"`; a desktop window has no footer |
| P0 Real controls | PASS | No click handler on a non-control beyond the dialog's click outside |
| P0 Overlays are dialogs, close on Escape | PASS | Tried |
| P0 Custom inputs follow their pattern | PASS | `Checkbox` is a native checkbox; R2 is how it is drawn |
| P0 Icon buttons have names | PASS | New ones are the same `IconButton` |
| P0 No secrets, no raw HTML | PASS | The path on the failed start is rendered as text with `<wbr>` |
| P0 Data through a store | PASS | `catalog`, `library`, `toasts` |
| Images have `alt` | N-A | No image in the change |
| Focus visible | PASS | Checkbox has a ring; a dialog that takes focus shows one (`i-dialog-focused.png`) |
| Controls have labels | PASS | R8 is a doubling, not a missing label |
| Validation states | PASS | The message exists and is tied to the field; R1 is that it can be scrolled away |
| Colour is never the only sign | PASS | Signs and words |
| Motion in the table, still when asked | PASS | `probe3`: nothing above 1 ms with animations off |
| Text contrast row C7 | PASS | As above |
| Tells counted | 0 P0, 0 HIGH | T8, T6, C1 closed. MEDIUM F3 closed |
| Another brand could take it | No warning | Three faces, corners and marks |

Overrides, both valid: the purple values of `src/lib/themes.ts` of 0.8.1; three text weights from `.ux-profile.md`. I14 (letters in the rail) and MO14 (things close at once) are recorded and stay.

## Unsure about

- A toast that moves from a closing dialog into the corner is new in that live region, so a screen reader may read it a second time. Not heard.
- After the last message in a dialog is closed, the whole dialog gets a focus ring. It is deliberate; a person with a keyboard may take it for a selection.
- At 490x480 the open list ends below the window and scrolls; the headless browser hides the bar, so I could not see how it shows.

## Outside this round

- **"Try again" on the real core:** `wt/io`, `src-tauri/src/commands.rs:32-59`, still keeps the first error in its `OnceCell`. Until that changes the button cannot help in the real app. It must not be forgotten.
- **Forced colours, `Switch`:** on and off cannot be told apart and the knob is gone (`sheet7.png`). Older than this round; same fix as R2.
- **Purple wash:** accent text on `--purple-wash` measures 4.20 in Star Rail light (the builder's figure). `src/README.md:272` keeps accent text off the bare backdrop and says nothing about the wash.
- **Name of the safety copy:** breaks as `2026-12-23-` / `1830.db` at 640x480, admitted.
- The report's skills table says the list now repeats no word three times; its own row says "history" stands there three times.

## Not tested

- The real app, WebView2 and WebKitGTK; a screen reader; a touch screen; real monitors above 1080p.
- The unit and browser suites, type check and build: the builder's run on this commit was trusted.
- Dragging the window while a dialog with messages is open.
- The tests of `src/lib/domain` and the mock's data line by line.

## Good, and not to be lost

- Strip and list in three games read as one system, the buttons on one edge.
- The failed start now reads well at every size.
- Answers, focus hand-on and the running refresh behave as the second review asked, under the same scripts that broke them.
