# Second review of the interface foundation

Reviewed: `93a86a6..9081263` in `D:/wishtory-wt/ui`, without the backdrop's code, on 24 December 2026, by a reviewer who did not build it. The interface ran on its mock in Edge, on port 1491. The desktop app was never started and no data folder was opened. No project file was changed.

Scripts and pictures are in `D:/wishtory-wt/ui/e2e/out/rereview/`. That folder is ignored by Git. Paths below are from `D:/wishtory-wt/ui` unless they say otherwise.

## In short

- **The 39 earlier findings:** 38 addressed, 1 declined with a reason that convinces me (35). None is open. The three questions are answered too.
- **New faults from the change:** 14. Five are important, nine are minor. All five important ones are in the messages above the page.
- **Outside the change:** 3 important, 1 minor.
- **Meets the task: not yet.** N1 to N5 first, because every page stands under these messages.
- **Free of slop: no.** Three rows of the check of the look are open. All three are small fixes.

## The 39 findings and the three questions

"Tried" means that I did it again in the browser (`probe1.mjs` to `probe6.mjs`). "Read" means code and tests only.

| No. | Verdict | What shows it |
| --- | --- | --- |
| 1 | ADDRESSED | `library.svelte.ts:44`. Tried: the error shows on the page that asked, not on another one, and "Try again" clears it. Its removal brought in N1 |
| 2 | ADDRESSED | `library.svelte.ts:53`. Tried with failing figures and with a failing account list: both say "What you see is from before the last change" |
| 3 | ADDRESSED | `src/lib/state/newest.ts:7`. Tried: two loads at once, the newest answer stays |
| 4 | ADDRESSED | `src/shell/AccountMenu.svelte:24`. Tried with `?slow=1`: "No account yet" never appears |
| 5 | ADDRESSED | `refresh.svelte.ts:58`. Tried: with Star Rail open, the dialog names Genshin and sends `genshin` |
| 6 | ADDRESSED | `session.svelte.ts:75`. Tried: A, B, A ends on A. A choice during a change of game does not reach Star Rail |
| 7 | ADDRESSED | `Dialog.svelte:43`. Tried in a form of my own: `onclose` ran once, the text was forgotten |
| 8 | ADDRESSED | One strip, a list behind "2 more", success as a toast. 18 windows from 490x480 to 5120x1440: no nested scrolling. New faults: N3, N4, N7 |
| 9 | ADDRESSED | `toasts.svelte.ts:51`. Tried: the unread error stays, with the three newest successes |
| 10 | ADDRESSED | `src/lib/ui/hand-on.ts:11`. Tried by keyboard: next message, then the page. One way is left open: N2 |
| 11 | ADDRESSED | `startup.svelte.ts:90`, `:99`. Tried: offline after an update, a damaged entry, and a check time in the future |
| 12 | ADDRESSED | `catalog.svelte.ts:65`. Tried: the app starts without status, banners, notice or version. See N5 |
| 13 | ADDRESSED | `Switch.svelte:25`. Seen: the switch stands at the edge of the panel, the button follows the words |
| 14 | ADDRESSED | `src/styles/games.css:20`. Seen: Star Rail has its cut corner |
| 15 | ADDRESSED | `Tabs.svelte:15`, a snippet for each tab. Seen in the gallery. See N12 |
| 16 | ADDRESSED | NumberField, PullsSaved, Outcome, ItemPity, Guarantee, a password field, SidePanel, Facts. Seen in the gallery |
| 17 | ADDRESSED | `src/README.md:123`, a table of the helpers. See N13, N14 |
| 18 | ADDRESSED | `src/shell/shortcuts.ts:15`. Tried with French, Czech and Russian key events; AltGr and the number block do nothing |
| 19 | ADDRESSED | `Menu.svelte:78`, `:103`. Tried: no menu left after a change of game or a scroll |
| 20 | ADDRESSED | `shortcuts.ts:41`. Tried: after a failed start Ctrl+R loads the page again and starts no refresh. See O3 |
| 21 | ADDRESSED | `Tabs.svelte:74`. Seen in both looks |
| 22 | ADDRESSED | `ItemIcon.svelte:49`. Seen: the faces fill their tiles. Zenless is cropped tight, as the report says |
| 23 | ADDRESSED | `Button.svelte:23`. Seen: one chevron, always after the words |
| 24 | ADDRESSED | `src/styles/base.css:45`. Seen: rows end together. A short panel beside a tall one is now mostly empty, which page builders should know |
| 25 | ADDRESSED | `AccountMenu.svelte:12`. Seen: the pulls stand on the right |
| 26 | ADDRESSED | `LinkDialog.svelte:28-33`. The rendered text repeats no word three times |
| 27 | ADDRESSED | `messages.svelte.ts`, `#upgrade`. Seen |
| 28 | ADDRESSED | `games.css`, `--display-shift`. Measured: title and tabs share a line, panel titles are within 0.5 px of their button in all games. Brought in N6 |
| 29 | ADDRESSED | `Menu.svelte:136`. Measured: 0 px off |
| 30 | ADDRESSED | `src/lib/state/scroll.ts:27`. Tried: late content comes back at 900 px |
| 31 | ADDRESSED | The unused choices are gone from the code |
| 32 | ADDRESSED | `Tabs.svelte:18`. Read. No name points to a missing element on five pages, except a menu that is not open |
| 33 | ADDRESSED | `scenery.svelte.ts:22`. Read |
| 34 | ADDRESSED | `Notice.svelte:26`. Read: no live region inside another. Not heard with a screen reader |
| 35 | DECLINED, convincing | The 80 px were accepted by the director: `D:/Wishtory/docs/handoff/progress.md:96` |
| 36 | ADDRESSED | Measured: strip, bar and page share both edges, up to 5120 px |
| 37 | ADDRESSED | `src/shell/Outline.svelte`. Seen: five different outlines (`s-o.png`) |
| 38 | ADDRESSED | `src/dev/Gallery.svelte:74`. The same wrong hint lives on in the README: N13 |
| 39 | ADDRESSED | `games.css:5`, weight 700. Seen |
| Question 1, three worlds | ADDRESSED | Tile hands, marks, cut corner, 2 px lines, own words and size corrections are all there. Seen in the gallery and in the shell |
| Question 2, missing parts | ADDRESSED | All of them exist, see 16 |
| Question 3, wrong data | ADDRESSED | No wrong figure in any test. One message says something false: N5 |

## New faults in the change

Each proven one was made to happen by a script. What the scripts printed follows the table.

| No. | Severity | Sure | Where | What a person notices | What would fix it |
| --- | --- | --- | --- | --- | --- |
| N1 | important | proven | `messages.svelte.ts:37`. The old `LoadError.svelte` asked `isGamePage(session.page)`; that is gone | "This account's history could not be loaded" also stands on Settings, About, Import and Accounts, where no figure and no account is shown. The report admits it for game pages only | Ask again whether a game page is open |
| N2 | important | proven | `Dialog.svelte:36`, `Strips.svelte` | Open "Use a history link" from the list behind "2 more", then press Escape: the keyboard's place is lost. The opener still exists but is hidden, so `focus()` does nothing | When the opener cannot take focus, go to the "more" button or `#page` |
| N3 | important | proven | `Strips.svelte:14`, `:43` | The list stays where it was when the first message changes under it. After "Try again" by keyboard it covers half of the new first message and its button | Close the list, or place it again, when `first` changes |
| N4 | important | proven | `messages.svelte.ts:34`, order figures, failed, running | While a refresh runs and the history cannot be read, its progress and "Stop refresh" are hidden behind "1 more" | Put the running refresh first |
| N5 | important | proven | `catalog.svelte.ts:57`, `:66`; `messages.svelte.ts:67` | If only the status of the catalog cannot be read, the strip says "The game catalog could not be loaded. Banners may be missing". All 828 items and 3 banners are there. It stays after the status was read | Say what failed, and clear the error in `reloadStatus()` |
| N6 | minor | proven | `src/shell/PageBar.svelte:40` | Title and tabs stand 4 px higher than the account name and "Refresh" on the same bar. The check compares only title and tabs | One baseline for all four, and check all four |
| N7 | minor | proven | `Strips.svelte`, `Notice.svelte` | A failed refresh, the most usual message, is 81 px high at 1280 and 1366 wide, and 102 px at 960. The page moves by that much. One line is reached from 1536 wide | Shorter words |
| N8 | minor | proven | `Strips.svelte:43` | When the list empties while it is open, the next "1 more" tells a screen reader that it is open, while it is closed | Set `open` to false when `others` is empty |
| N9 | minor | seen | `Notice.svelte:41` | In a message of several lines the sign stands beside the gap between text and button (`s-c-list.png`, `s-n.png`) | Put it on the first line |
| N10 | minor | seen | `Strips.svelte:57` | The line between two messages of the list bends down at both ends in Genshin, a little in Star Rail | No corner radius on the rows |
| N11 | minor | proven | `toasts.svelte.ts:40` | A message that arrives while the pointer rests on the others goes after 10 s, though the comment says every message is kept. Older than the change; the test covers only a message that was there before | Remember that it is held |
| N12 | minor | seen | `Tabs.svelte:73` | When the pool tabs wrap, Genshin's star reaches 6 px into the next row and touches "Standard Wish" (`h-tabs-genshin.png`) | More room between the rows |
| N13 | minor | proven | `src/README.md:157` | The example hint "Shown in place of the UID." is wrong, as finding 38 said. Page builders will copy it | Same words as in the gallery |
| N14 | minor | seen | `Switch.svelte:22`, `IconButton.svelte:25` | README and report say that what cannot be used loses its colour and its line. These two still go half transparent | Same rule, or say so in the README |

Smaller notes, no action needed now:

- When the box of messages scrolls because a new one arrives, an open account menu closes.
- `Menu.svelte:108` uses the place in the list as key.
- A notice inside a narrow panel breaks its title after about 16 letters (`s-h.png`).

Admitted by the builder, and I agree with how it was weighed: many unread errors cover "Refresh" (11 at 960x504, `b-many-errors.png`), and the page moves when a refresh starts and ends.

Printed output:

- N1, `probe2.mjs`: on `settings`, `about`, `transfer`, `accounts` the strip says `This account's history could not be loaded. The history file is damaged.`
- N2, `probe1.mjs`: `{"listOpenBehindDialog":false,"focus":"BODY","expanded":"false"}`
- N3, `probe3.mjs`, top and bottom in px: 1280 wide `"strip":[72,153],"list":[132,236]`; 640 wide `"strip":[100,223],"list":[185,310]`; picture `b-first-goes-1280.png`
- N4, `probe2.mjs`: `"stopVisible":false`; picture `b-running-hidden.png`
- N5, `probe2.mjs`: `"items":828,"banners":3`, with the strip still there after `reloadStatus()` had succeeded
- N6: baselines at 1280x720 `title 37, tab 37, account 41.4, refresh 41`, the same in all games; at 960x504 `29, 29, 33.4, 33`
- N7, `shots2.mjs`: 960x504 102, 1280x720 81, 1366x768 81, 1536x864 56, 1920x1080 56, 1080x1920 102
- N8, `probe1.mjs`: `"expanded":"true","reallyOpen":false`
- N11, `probe3.mjs`: after 11 s with the pointer on the box only `First.` was left

## Outside the change

| No. | Severity | Sure | Where | What a person notices | What would fix it |
| --- | --- | --- | --- | --- | --- |
| O1 | important | proven | `src/lib/ui/Toasts.svelte:12` | A message over an open dialog can be seen and not used, by pointer or key, because a modal dialog makes everything outside it inert. The click goes to what lies under it: with nothing typed it closes the dialog. At 640 and 960 wide an error covers "Read pulls" (`b-toast-over-dialog.png`) | Draw the messages inside the open dialog |
| O2 | important | proven | `src/lib/ui/EmptyState.svelte:19` | The reason for a failed start is cut off at the edge. With the core's own sentence, which names a path twice, the text runs from -37 to 528 px in a window of 490, and to 688 in one of 640 with a Windows name of 20 letters. Nothing scrolls sideways (`s-f.png`). No check covers this screen's size | `overflow-wrap: anywhere`, and a check at every size |
| O3 | important | read, not run | `src/App.svelte:52` | "Try again" after a failed start can never help. It loads the page again, but the core opens the history once and keeps the error: `src-tauri/src/main.rs:34` here, `OnceCell` in `src-tauri/src/commands.rs:36` on `wt/io`. The core's own text says to close Wishtory and open it again | Let the core try again, or offer "Close Wishtory" |
| O4 | minor | proven | `src/App.svelte`, `EmptyState.svelte` | The screen of a failed start has no main heading for a screen reader, only an `h2` | An `h1` there |

## Every size, while dragging, by keyboard, without animations

- **Sizes:** 18 windows, among them 490x480, 490x1008, 1080x1920 and 1440x2560, each with seven states. `misfits` found nothing and there were no page errors. 375x812 and 320x240, which is 640x480 at 200 %, work as well: every button can be reached.
- **While the window is dragged:** 1900x1000 to 487x478 in 91 steps, with page, list, dialog and start open: 0 misfits. The list closes at the first step, which is fine.
- **Keyboard alone:** every stop has a visible ring, in the order rail, gear, tabs, account, Refresh, strip, page. List, menu and dialog can be opened, used and closed. The one break is N2.
- **Animations off:** nothing runs longer than 1 ms. On: the longest gap during a change of game was 100 ms.
- **Data:** no account, 0 pulls and 50,000 pulls at 1280 and 490 wide: no misfits, no errors. Slow answers: no false words. A retry that fails again keeps the focus on its button and says so in the strip.

The failed start is the exception in all of this: O2.

## The README, tried as a page builder

All its examples were put word for word into a trial file. The type check found no error, and it did find one that I put in on purpose. I built three pages from its text alone:

1. **A form in a dialog:** check, focus on the wrong field, no closing by a click beside it, one `onclose`, text forgotten, focus back. Works.
2. **A list of 50,000 rows that remembers its place:** 31 rows drawn, the place kept, one scroll area. Works.
3. **Panels in two columns with an own cut surface and notices:** equal widths, one column at 490, no misfits. Works.

The size check from the README ran unchanged and passed. Two sentences are wrong: N13 and N14.

## The look

Both catalogues were gone through row by row, against the code and my own pictures of three games in dark and light.

### Open rows

| Row | Severity | Where | Why it is open | What would fix it |
| --- | --- | --- | --- | --- |
| C1 | P0 | `src/lib/domain/themes.ts:20` | Star Rail's light accent `#4048c4` is an indigo. One is accepted only when the value comes from something the owner supplied. The released 0.8.1 has `#4A4FD1` (`git show origin/main:src/lib/themes.ts`, line 13). `#4048c4` appears first in the design, which Claude wrote | Use `#4A4FD1`. It keeps the rework's contrast: 5.04 at least on every surface, and 5.04 for text on it. Or the owner names `#4048c4` as his colour |
| T8 | HIGH | `Strips.svelte`, the list and the wide strip | Lines of up to 186 characters at 1920 and wider, and about 150 at 1280. The row allows 65 | Limit the text to `--measure` in the list. For the strip the profile would have to say so |
| T6 | HIGH | `EmptyState.svelte:19` | Running text is centred. The failed start is up to six centred lines with instructions and paths. The builder did not list it | Left-aligned text, a centred heading at most |

**The gate blocks twice:** one open P0 is enough, and three open P0 and HIGH together are too.

### The builder's seven overrides

| Override | My verdict |
| --- | --- |
| Violet, theme "Violet" (`#a990ff`, `#5a35c8`) | Valid. Both values stand unchanged in 0.8.1. The override should name that file, not the rework's own `themes.ts` |
| Violet, Star Rail light (`#4048c4`) | Not valid: C1 above |
| Weights | Valid. `D:/Wishtory/.ux-profile.md` allows it, and the row starts at five weights on a page |
| View transition with a scale | Not needed: 300 ms is inside the motion table |
| **T8, HIGH** | Not valid. "Decided by the director" is no reason. The decision itself says one line high, not how long the line may be. It also does not cover the list, which has room for more lines |
| Arrow pointer on what cannot be used | Not needed: no row is broken |
| **SEC2, HIGH** | Not an open row. The one `console.error` in the error boundary is sensible |
| **FM4, HIGH** | Not an open row, for the same reason. Enter sends, the field has a label and says what is wrong. The reason given, that a web view may remember a form with a login key, is sound |

### The delivery gate

| Item | Result | Evidence |
| --- | --- | --- |
| No banned purple without a source | **FAIL** | C1 |
| No gradient text, one gradient at most | PASS | Searched and seen |
| Display face, weights, scale | PASS | A face for each game, Onest for text, three weights |
| Contrast | PASS | 86 texts in each of six looks against the real pixels: 5.06 at least |
| Widths and spacing vary; no repeated 3-column grid | N-A | The pages are placeholders |
| Radius is a scale | PASS | 18 and 12, 4, 0: the design's corners for each game |
| No scaling hover, no glass, no emoji | PASS | Searched and seen |
| No hype, no placeholder, no invented figures | PASS | The gallery's data is sample data and not in the app |
| Landmarks and language | PASS | `main`, `nav`, `header`, `lang="en"`; a desktop app has no footer |
| Real controls | PASS | No click on anything that is not a control |
| Overlays are dialogs and close on Escape | PASS | Tried |
| Custom inputs follow their pattern | PASS | Tabs and menu tried by keyboard |
| Icon buttons have names | PASS | Read from the accessibility tree |
| No secrets, no raw HTML | PASS | Searched |
| Loading of data | PASS | Stores with a cache, no chains |
| Alt text, focus, labels, validation, not colour alone | PASS | Tried and seen |
| Motion in the table, still when asked | PASS | Measured |
| Text measure and alignment | **FAIL** | T8, T6 |
| Tells counted | **1 P0, 2 HIGH: block** | Above |
| Swap the logo | No warning | Three games with their own faces, corners and words |

Recorded, not blocking:

- F3 (MEDIUM): in the link dialog, "Download all pulls again" is a switch that only counts after "Read pulls". A checkbox says that better.
- I14: letters as signs in the rail (GI, SR, ZZ). They are set in each game's hand, so I would keep them.
- MO14: things open with a movement and close without one, by decision.

## When the fixes are done

1. With a history that cannot be read, Settings, About, Import and Accounts show no message about it.
2. After Escape in a dialog opened from the list, the focus is on something visible, never on the body.
3. While the list is open and the first message changes, the two never overlap.
4. "Stop refresh" can be seen whenever a refresh runs.
5. If only the status of the catalog fails, no message says that banners are missing, and the message goes when the status is read.
6. Title, tabs, account and "Refresh" share one baseline within 1 px.
7. A message over a dialog can be closed by pointer and by keyboard, and the dialog stays open.
8. The failed start passes the size check with the core's longest sentence.
9. No text in the list of messages is longer than the measure, and no running text is centred.
10. Star Rail's light accent is a value the owner supplied.

## Good, and not to be lost

- Answers belong to an account, and late ones are dropped. Quick choices always end where the person meant.
- Focus is handed on when a message is closed, to the next one and then to the page.
- The dialog protects what was typed, sets the focus and tells its owner once.
- The keyboard works throughout, also on keyboards that are not English.
- With animations off everything is still.
- One root size for all windows, and `atEverySize` with `misfits`, which found nothing in 18 sizes and while dragging.
- The three games have their own hand, down to the tiles of the rail and the signs on the tabs.
- An outline for each page instead of one grey slab.
- Contrast is well above what is needed in all six looks.
- The README's examples pass the type check and work.
- The mock can fail and be slow, and unexpected errors offer "Copy error details".
- The store tests and `e2e/shell.mjs`: I read them and found none that cannot fail.

## Not tested

- The real app, WebView2 and WebKitGTK. O3 comes from reading only.
- A screen reader, a touch screen and real foreign keyboards. Key events were simulated.
- Real monitors above 1080p. Those sizes were emulated.
- The full unit and browser suites. I trusted the builder's run on this commit.
- I did not read the changes to the mock's made-up data and the tests of `src/lib/domain` line by line.

## Verdicts

1. **Does it meet the task? Not yet.** The 39 findings are settled and the frame is sound. But the new messages above the page show on pages they do not belong to (N1), lose the keyboard's place (N2), cover each other (N3), hide a running refresh (N4) and say something false (N5). These are small fixes in `messages.svelte.ts`, `Strips.svelte`, `Dialog.svelte` and `catalog.svelte.ts`. O1 to O3 are older, but they belong in the same round, because each page will show toasts and dialogs.
2. **Is it free of slop? No.** C1, T8 and T6 are open. With the released accent, a limit on the length of lines and left-aligned text, nothing would block.
