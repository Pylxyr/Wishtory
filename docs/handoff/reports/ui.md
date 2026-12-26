# U1, interface foundation

Branch `wt/ui`, worktree `D:/wishtory-wt/ui`, 25 commits on top of `wt/base` (`f854292`), tip `11b0559`. Nothing is pushed or merged. Page builders start with `src/README.md` there.

All three reviews are settled: the 39 findings of the first, the second round, and R1 to R11 of the third (R9 stays with the pages, by decision). The commits of the third round are `ce517cf` to `11b0559`.

## Polish, job B

Seven commits of this job in `5055ab8..034b2c7`, not pushed: `1f46649`, `ca7054f`, `58376b4`, `57c592e`, and the tests `6c588dd`, `70a63e4`, `034b2c7`. The other three (`606fcd0`, `02a1421`, `0c8dd99`) belong to a separate step.

| Row | What changed | Commit |
| :--- | :--- | :--- |
| What opens can turn round | Menu, Strips' list, "Why?", dialog and shade, side panel, tooltip and messages use transitions, with a shorter way out. The click decides the state; a closing dialog lets clicks and focus through | `ca7054f` |
| Menus from their button, tooltips | Genshin grows, Star Rail opens along its edge, Zenless in steps, 150 ms. The next tooltip is there at once | `ca7054f` |
| Curves, reduced motion | `--ease-in` is gone. The system's setting keeps fades up to 150 ms; "Show animations" off turns off everything | `1f46649` |
| S1, S2 | A dialog does not scroll under a press. Enter held down sends nothing | `58376b4` |
| S3 | The second click of a double click presses nothing that has come into the same place | `57c592e` |
| S4 | A message counts as shown only in the dialog in front (unit test) | `57c592e` |
| S5 | "Copied" stands on the button itself, announced once | `57c592e` |
| An error and what comes after it | An error knows its action and goes for good once that works. No other message hides it | `57c592e` |
| Many unread errors | They fold into one with "3 more" and stay clear of the page bar | `57c592e` |

**Last run:** on `034b2c7` `e2e:shell` 106/106 and `e2e:overview` 92/92. On `0c8dd99`, which differs only in one browser check: `check` 0 errors, 0 warnings; `web:test` 307/307; `build` passes, and its CSS keeps `transition-behavior`, `@starting-style` and `overlay`. The new checks were seen failing first. Full runs before this one each had one to six failures. Three were checks that looked at the wrong moment, now corrected: the scroll place (`6c588dd`), a stage not painted yet (`70a63e4`), a list whose 150 ms were already over (`034b2c7`).

**Open:**
- "A picture that changes back while the next one fades in…, chronicled" can still fail on a busy PC. With four windows at once it failed 4 of 15 times on the code of `0c8dd99`, and 0 of 20 on `5055ab8`. It also failed in the full run on `0c8dd99`, and passed in the one on `034b2c7` and 10 of 10 alone there. So something since `5055ab8` makes it more likely; the cause is not proven.
- Not tried: a real WebKitGTK (only imitated, without `overlay` and `@starting-style`: things are simply there and gone, nothing in a wrong place) and the real app.
- At 640x480, in a dialog with a note above a four-line error, "3 more" is just below the edge until the note goes after ten seconds.
- Idea: an error text that appears on leaving a field can shift what is below it between press and release.

**For the pages:**
- `toasts.ok/info/error` take `{ about }`, and `toasts.settled(about)` is new. Give an error its `about` wherever somebody can try again. Today that is `wt/history` `features/history/History.svelte:69-71` and `wt/settings` `features/about/About.svelte:33`.
- `copyErrorDetails` returns `Promise<boolean>` and says nothing itself. Use `<CopyDetails {problem} />`, with `words` on an empty page. To change: `wt/settings` `lib/ui/Problem.svelte:16`.
- `toasts.inDialog` is now `toasts.standing(place)`; `hold`, `release` and `ToastList` take a place.
- `--ease-in-out` replaces `--ease-in`. `data-motion` is `on`, `less` or `off`; keyframes that move stand under `:root[data-motion='on']`.
- What opens has the class `opens` and `transition:opens`, never keyframes. `by-key` lasts one second.
- A Dialog swallows a repeated Enter and a second click that was not aimed; pages need no guard of their own.

**Pictures**, in `D:/wishtory-wt/ui/e2e/out/`: `polish-b-menu-halfway-genshin.png`, `-dialog-halfway-zenless.png`, `-side-panel-halfway-star-rail.png`, `-tooltip-halfway-genshin.png`, `-error-beside-message-{1440,640}.png`, `-errors-folded-{1440,640}.png`.

**Skills opened:** `tdd`, `principle-prove-it-works`, `principle-foundational-thinking`, `principle-experience-first`, `emil-design-eng`, `animate`, `typescript-best-practices` at the start; `tdd` and the three principles again after each summary, the second time only during the last run.

## Polish, job A

Eleven commits, `a490a00..5055ab8`, not pushed.

| Row | What changed | Commit |
| :--- | :--- | :--- |
| Refresh in its own place | It grows leftwards into free room: what is read, how many, Cancel. The account now stands after the pages, with an icon. The count says "read", because it includes pulls already saved | `a9bfcfb` |
| Nothing pushes the page | No strip for a running refresh; catalog and upgrade news come with the next page, a dot in the rail meanwhile | `745641d` |
| Window waits for fonts | At most 1 s; fonts preloaded; figures asked before the page is drawn, the other games' too; the title keeps one width | `dfab0c4`, `5055ab8` |
| A key moves nothing | No page or tab transition after a key | `dfab0c4` |
| Marks in the rail | Wish star in a ring, ringed planet, screen with aerial. Taken over a falling wish, tracks and a broken zero, which at real size read as other things; two bare stars read as the usual "AI" sign | `aa4e962` |
| Gold in the light look | Shaded faces, hollow ticks to come. Taken over flat bright gold: what is reached and what is coming cannot be confused. Dark unchanged | `0c6cf95`, `4c50379` |
| `::backdrop` | The shade is written beside the token | `ce9e0b8` |
| Swatches | `lib/ui/Swatches`, in the gallery and in Settings | `d68f1e7` |
| Contrast themes | Star Rail's tabs, news dots, a disabled checkbox | `9ba09a4` |

**Last run, on `5055ab8`:** `check` 0 errors, 0 warnings; `web:test` 305/305; `e2e:shell` 98/98 (jumps also at 1080x1920); `e2e:overview` 92/92; `build` passes. One Overview check was changed: it now counts only the open game's reads of the figures.

**Open:** no WebKitGTK here, so the backdrop was tried only with the token taken away; contrast themes only as Edge simulates them; the real app not started. The jump check reads the Overview's stage from painted frames, because Chrome counts shifts inside `ResizeObserver` that are never painted; during a refresh it leaves out the progress words, the pool tabs and what is new. Idea: the mock forgets a cancel sent before the refresh has begun.

**For the pages:**
- "Theme" is a group of radio buttons, not a select. `wt/settings` has the same `Look.svelte`, and its check must use `getByRole('radio', { name: 'Ocean' }).check()` instead of `selectOption`.
- A running refresh is no longer a message (`running` is gone); what stands above the page is `messages.shown`.
- `GameInfo.abbr` is gone (`GameMark` draws the tile). `shortPool` lives in `domain/games`, still exported where it was.
- New: `library.ahead`, `catalog.ahead`, `session.accountIn` and `timezoneIn`, the root class `by-key`, `--gold-bright` for gold that is a sign.

**Pictures**, in `D:/wishtory-wt/ui/e2e/out/`: `polish-a-marks-{genshin,star_rail,zenless}-{dark,light}.png` (the versions not taken: `-marks-a` to `-d-`), `polish-a-gold-final-*.png` and `-gold-small-*.png`, `polish-a-swatches-*.png`, `polish-a-refresh-1440x900.png` and `-640x480.png`.

**Skills opened:** `tdd`, `principle-prove-it-works`, `principle-foundational-thinking`, `typescript-best-practices`, `principle-experience-first`, `emil-design-eng` before the first edit; `animate` before the growing button; `tdd` and the three principles again after a summary.

## Final checks

These ran on the tree of `11b0559`, on Windows 11 with Edge, while another agent built Rust. Where a row says something else, it holds for the tree it names.

| Check | Result |
| :--- | :--- |
| `npm run check` | 307 files, 0 errors, 0 warnings |
| `npm run web:test` | 31 files, 271 of 271 pass |
| `npm run e2e:shell`, `E2E_SLOTS=3` | 82 of 82 pass, twice in a row |
| `npm run build` | passes; JS 215.30 kB (82.45 kB gzip), CSS 33.21 kB (7.32 kB gzip) |
| `git diff --check` | clean |
| Each fix of this round taken out again, one at a time, 36 in all | its check fails every time (`e2e/out/r3/mutations.txt`). Six were missed at first; their checks were made sharper |
| The mutations of the second round (on `8c7fb1e`) | 29 of 35 are noticed as before. Four aim at code that this round replaced and have a new version among those above; the other two are first versions that a later one in the same list replaces |
| The reviewer's scripts `n1` to `n10`, on `4a62dac`, `n4` on the tip | the faults they showed are gone. One step of `n1` ("C") stops for want of a button, and does so on `348f85c` too; the same step in `n2` passes |
| Looked at | the link dialog with a wrong value and a message at 490x480, 640x480, 960x504, 1280x720, 1080x1920 and 320x240, two looks each; the failed start at the same sizes; the fields in a dark and a light contrast theme. The pictures were taken before the last commits, which changed the slider in contrast themes (looked at by itself), the moment a dialog opens and one title |

Two full runs before the last one each found something. In one, a field was out of view under its message: a fault, see R3. In the other, the check of the page bar gave up after two seconds: with the processor slowed six times, the change to Star Rail in a window of 1080x1920 took two to four seconds and never stuck, so that check waits longer now.

The measurements of the second round (smallest target 36 px, smallest text 14 px, lowest contrast 5.04) were not repeated: outside contrast themes no colour changed, and no size of text anywhere.

## Third round

"Unit" is a check in `npm run web:test`, "browser" one in `e2e/shell.mjs`. Each was seen failing without its fix.

| No. | What was done | The check that proves it |
| :- | :- | :- |
| R1 | In a dialog one message stands at a time, the one that came last. When it goes, the one before it comes back. The time of a message that waits behind another does not run, so nothing leaves unseen. What is unread goes on in the corner | Browser: "what is said while a dialog is open…"; unit: "stands in a dialog one at a time, and its time runs only while it does" |
| R3 | The field with focus stays in view with its label and its words, also when a message takes room and when the words only come after sending. It holds for every field: text, radios, boxes. A full run found a gap I had left: when a message came in the moment the dialog opened, the field stayed hidden for good. Fixed | Browser: "the field somebody is in stays in view…" at 490x480, 640x480, 960x504 and the 13 usual sizes from there on; "every field of a dialog is in view…" at the three low ones and 1080x1920; "the field of a dialog is in view also when a message comes in the moment it opens" |
| R2 | The tick shows only in a ticked box. `Switch` uses the system's colours. The same fault stood in four more places, so I fixed it there too: the chosen option of `Choice`, the mark of a tab, the open game in the rail, and the slider, which could not be seen at all | Browser: "what is on can be told from what is off in the contrast themes of Windows", in a dark and a light one, by the share of pixels that change |
| R4 | After a key, focus goes on to the next message. After a click it lands on no other message, and focus that shows no ring no longer keeps messages waiting | Browser: "a message closed by a click leaves focus on nothing a key would press…" |
| R11 | A click beside the open list closes it and leaves focus alone; Escape still gives it back to "2 more" | Browser: "a click beside the list of messages closes it…" |
| R5 | A dialog starts on its first field that can be used, in a group of radios on the chosen one, never on a link. `data-autofocus` on a field or around it says otherwise | Browser: "a dialog starts where nothing is lost by the next key…" |
| R6 | "120 doubled pulls from a Paimon.moe file were removed", under it "Totals and pity may have changed. A safety copy is kept." After a refresh: "12 doubled pulls from a file were removed". Each warning the core can send has a title that names it, see below | Unit: "a warning of a finished refresh has a title…", "name what has gone and what is kept…" |
| R7 | `misfits` puts the pieces of a line together by overlap, whatever box or size they have. It finds centring by flex and grid, and long lines in a `textarea` | Browser: "the size check sees a long or centred text however it is put together": seven faulty texts, and three good ones that it must leave alone |
| R8 | `Checkbox` and `Switch` are named by the words of their label alone; the hint is read once, as their description | Browser: "a hint is read out after the name of its field, and not in it as well" |
| R9 | Not here: the pages say it, by decision | |
| R10 | A strip can get as narrow as its panel. The gallery fits 375. A second cause was a wide painting, whose hidden part made the page scroll | Browser: "every part of the kit fits every window…", now at 375 too; "a painting wider than its place…" |
| Focus after the last message | Back in the field the person was in. After a click on a switch or a box it goes to the dialog itself, because focus would come back there without a ring and Space would change the box | Browser: "what is said while a dialog is open…", "closing the message of a dialog sends nothing and changes nothing" |
| A held Enter | New with the row above: Enter held down on the cross would have gone on in the field and sent the form. It does not | Browser: the same check |
| A file name in quotes | Stays in one piece, at 490x480 too. The characters are the same for whoever copies them | Browser: "a start that fails fits every window…", from 640x480 on; seen at 490x480 |
| Accent on the purple wash | The README forbids it now | Read |

**The core's warnings** are sentences without a code, joined with spaces, so their titles are found by their wording:

| The core says | The title |
| :--- | :--- |
| "An older link from the game's cache was used, …" | These pulls may belong to another account |
| "… Saved 3 of 5 wishes. Refresh again to fetch the rest." | Not all pulls could be read |
| "Exclusive Rescreening could not be told apart from the ordinary channel, …" | Exclusive Rescreening was not saved |
| "Exclusive Rescreening could not be read (…)." | Exclusive Rescreening could not be read |
| "7 pulls could not be read and were not saved." | the sentence itself, without a text under it |
| Anything else | Genshin was refreshed, but not everything went well |

If somebody changes one of these sentences in Rust, its title falls back to the last row and no test notices. **A code for each warning, sent by the core, would end that**; I suggest it for `wt/io`.

## Second round

"Unit" is a check in `npm run web:test`, "browser" one in `e2e/shell.mjs`. Each of these checks was seen failing without its fix. Rows that say "Read" or "Seen" have none.

| No. | What was done | The check that proves it |
| :- | :- | :- |
| C1 | Star Rail's light accent is `#4a4fd1` of 0.8.1 again, in `themes.ts` and in the scene's demo. Contrast: 5.04 on the page, 5.74 on a panel, 4.92 on a row under the pointer, 5.04 for words on it. On the purple wash it has 4.20, on the gold one 4.58, and straight on the moving backdrop 3.86; no text in the accent stands on the first or the last, and the README forbids both | Unit: "every theme is readable", "an accent is purple only where the owner chose it…" |
| T8, N7 | What happened stands on the first line, what to do under it, at 14 px, and the buttons beside both. The longest line of our own words has 68 letters (what to do when Zenless's sign-in has ended). The strip is 56 px high from 1280 px on, in all three games, for each of the six known reasons | Browser: "a message in our own words has a line for what happened…"; every size check now also finds lines of more than 80 letters |
| T6 | `EmptyState` stands in the middle as a block, and its lines begin at one edge | Every size check now finds text centred over more than one line |
| N1 | Figures and banners are spoken of only on the pages of a game | Unit: "speak of figures and banners only on the pages that show them" |
| N2 | A button in a closed list hands focus to the button that opens the list | Browser: "a dialog opened from the list of messages…" |
| N3 | The list stays open and follows the first message, whatever its height. After Escape focus goes to "2 more", also when that button was drawn anew | Browser: "the list of the other messages stays under the first one…" |
| N4 | A running refresh comes first | Browser: "a refresh that runs can always be stopped…" |
| N5 | The message says which part failed: "The banners could not be loaded", or "New names and pictures could not be loaded". The state of the catalog alone makes no message: only Settings shows it | Unit: "do not speak of a catalog whose state alone could not be read", "opens without the state of the catalog…" |
| N6 | Title, tabs, account and Refresh share one baseline, in all three games and also while the button turns. In a narrow window the tabs have a row of their own | Browser: "title, tabs, account and button of the bar stand on one line…", 1 px at most, six windows |
| N8 | "2 more" says open only while the list is | Browser: "the button for the other messages says open only while they are" |
| N9, N10 | The sign stands on the first line, here and in the corner. Rows of the list have no corners of their own, and all their buttons begin at one place | Browser: "one message stands above the page…" |
| N11 | A message that comes while the others are being read stays with them | Unit: "stays as well when it comes…", "lets the next one go after the last was closed under the pointer…" |
| N12 | 8 px between two rows of pool tabs | Browser: "a row of tabs stays clear of the mark of the row above it" |
| N13 | "Up to 40 characters." in the README | Read |
| N14 | One rule without exception: what cannot be used loses its colour and its line, and nothing goes half transparent | Browser: "what cannot be used has lost its colour and its line, whichever part it is" |
| O1 | A message that comes while a dialog is open stands in the dialog, above its buttons. When the dialog closes first, it goes on in the corner. How many stand there, and what stays in view, was decided anew in the third round | Browser: "what is said while a dialog is open stands in it…", "a message in a dialog covers none of its buttons, in every window"; unit: "comes to the dialog that is in front…" |
| O2, O4 | The failed start fits every window, also at 200 % zoom, and its title is an `h1`. A long path breaks after a slash, so `wishtory.sqlite` stays whole. A name in quotes stays whole as well, see the third round | Browser: "a start that fails fits every window…" and "…a window that was zoomed in" |
| O3 | "Try again" stays. `?start=fails` in the mock fails once with the core's longest sentence, then works | Browser: "trying again after a start that failed leads into the app" |
| F3 | A new part, `Checkbox`, for what counts when the form's button is pressed. `Switch` is for what applies at once | Browser: "the link a person pastes does not stay in the window" |
| 24 | The README says to put panels of about the same height side by side | Read |
| Account menu and scrolling | The menu closes only when the box scrolls that its button stands in | Browser: "a menu goes when what it belongs to does…" |
| A notice in a narrow panel | Its buttons go below the words before the words get narrower than 20 rem | Seen at 375 and in the gallery |
| "History" four times | Three now: the core's own sentence, the game's page of that name, and "Use a history link" | three times, and each is another thing |
| "Import or export pulls" | "Import or export" | Browser: "the account menu works with the keyboard…" |
| `Menu.svelte`, the place in the list as key | Stays: two rows can have the same words, and a row remembers nothing | |

**Found on the way and fixed:**

- Words on a filled button dropped to 4.22 under the pointer with the owner's accent, because the lift took the colour of the words. It takes the opposite one now.
- A link in a row under the pointer had 4.49 in Graphite light. The hover layer went from 9 to 8 %.
- In a very low window a dialog began on its scroll box instead of its first field.

**Where I did something else than the brief says, and why:**

- *"In Genshin, open Wish, then History, let it load and refresh again."* has 67 letters, and 76 in Zenless, which is two lines. It says "In Genshin, open Wish, then History. Refresh once it loads."
- *`--measure`* is `47ch`, not `65ch`. A `ch` is the width of a 0, which is wide in Onest: `65ch` held more than 85 letters. Measured, 47 hold about 65.
- *N1* leaves one gap. When the list of accounts cannot be read again, the strip used to say so on Accounts and Import too. Those pages have to say it now, with `library.accountsError`. See "For the pages".

## The 39 findings

Rows marked with a star are from the first round of fixes.

| # | What was done | The check that proves it |
| :- | :- | :- |
| 1 | A failed answer is shown only on the visit that asked for it, and is asked again when somebody comes back | Unit: "tells about a failed answer only where it was wanted…" |
| 2 | `library.outdated`: "What you see is from before the last change" | Unit: "says that the old figures are old…"; browser: "a history that cannot be read…" |
| 3 | `newest()` takes only the answer to the last question | Unit: "keeps the newest list…", "keeps the newest state of the catalog" |
| 4 | No account button until the accounts are there | Browser: "nobody is told that there is no account while…" |
| 5 | The link dialog carries the game of the failed refresh | Unit: "reads a link for the game it was asked for…"; browser: "a failed refresh says what to do next" |
| 6 | A goal per game for accounts, taken at the click | Browser: "quick picks end on the account that was picked last…" |
| 7 | `onclose` runs once for each closing, however it closed | Browser: "a dialog keeps focus inside, closes in every way…" |
| 8* | One strip above the page, the most urgent one, 56 px high from 1280 px on. The others wait behind "2 more" and open as one list over the page. What went well is a toast | Browser: "one message stands above the page…", "a refresh ends with a short message and leaves the page where it was", "messages leave room for the page…"; unit: "stand in the order of how much they matter now" |
| 9* | Only the oldest message that is not an error makes room. An unread error is never pushed out | Unit: "never pushes out an error, however much comes after it" |
| 10* | Closing a message with a key moves focus to the next one, else to the page. After a click see R4 | Browser: "focus goes on when a message is closed…" |
| 11* | An update note goes when the version has changed; one that is not whole, a check time in the future and an impossible number of pulls are dropped | Unit: "forgets what it knew about the version before…", "asks again when the last time it asked lies in the future", "take a number of pulls only if it can be one", "take what is known about a newer version only if all of it is there" |
| 12 | Only accounts and items have to be there for a start | Unit: "opens without the state of the catalog…"; browser: "nobody is kept from their history by banners…" |
| 13 | A control stands at the edge of its panel. In a strip the buttons follow the words, and closing stands at the edge | Browser: "a switch and the buttons of a message stand at the edge…" |
| 14 | Star Rail's cut corner is back, as a `clip-path` behind the content, so focus rings stay whole | Browser: "each game keeps its own hand…" reads the pixels |
| 15 | `Tabs` takes a snippet for each tab | Browser: "tabs that hold more than a word…" |
| 16 | The seven shared parts exist | Browser: five checks of the gallery |
| 17 | `info.r5` and friends are the only names; a table of helpers in the README | Unit: `games.test.ts`, `outcome.test.ts` |
| 18* | Numbers go by the place of the key, letters by what is written on it, and by place where the letters are not Latin. Works for French, Czech and Russian | Unit: "go by the letter that is written on the key…" |
| 19* | A menu closes when its page, its account or its button goes, and when the page scrolls. Focus stays with its button | Browser: "a menu goes when what it belongs to does…" |
| 20* | After a failed start only `Ctrl+R` does something: it tries again, like the button on that screen. While loading, the keys do what the visible buttons do. This is more than the review asked ("only when ready"), because a key that is dead while its button works would be a new fault | Unit: "try again after a failed start…" |
| 21 | The dot for news has the accent colour | Seen in light and dark |
| 22* | The round portraits of Star Rail and Zenless are enlarged until they fill their tile. The side effect: they are cropped tighter | Unit: "the portraits of two games are round pictures, and nothing else is"; seen in six looks |
| 23* | One sign for "opens a list", always after the words | Browser: "whatever opens a list says so with the same sign…", "the arrow of a select field stands inside its box…" |
| 24 | `.panels` takes as many columns as the page is made for; panels of one row end together | Size checks |
| 25* | The number of pulls stands at the right edge of the menu, apart from the server time | Browser: "a menu keeps its signs on the line of their words, and what is counted at the edge" |
| 26* | The dialog says each thing once. Its cross is "Close" | nothing is said three times; browser: the dialog checks look for the new words |
| 27* | Worded anew in the third round, see R6 | Unit and browser: the strip checks use the text |
| 28 | Title, tabs, account and Refresh share a baseline | See N6 above |
| 29* | Signs in a menu are centred on the line of their words | Browser: the check of row 25 measures both |
| 30* | A remembered place waits for content that comes later, until it is reached or the person scrolls | Browser: "scroll comes back also when the content arrives after its page" |
| 31* | `comfortable`, `pullView`, `groupByDay` and `newestFirst` are gone. No page branch uses them | Unit: "keep every choice made in 0.8 that still means something…"; types |
| 32 | Ids are `{controls}-tab-{id}` | Browser: "…and no two share an id" |
| 33* | One call, `scenery.stage(ids)`: who stands on stage. Colour comes from those items, warmth from the pool that is open | Unit: "the light of the scene", three checks |
| 34* | See below | Browser: "a message is read out once…" |
| 35 | Stays at 80 px by decision; the plan says 76 | |
| 36* | The strip, the page bar and the page share their edges at every width | Browser: "messages leave room for the page, and stand on its edges, in every window" |
| 37* | Each page has its own outline until the first answers are there | Browser: "while the first answers are on their way, a page shows its own outline, and it fits" (failed first: one outline instead of five) |
| 38 | "Up to 40 characters." | Read |
| 39 | Philosopher has weight 700 | Compared at 1280 |
| Question 1 | All five parts of the three hands | Browser: "each game keeps its own hand…" |

**34, the choice.** WAI-ARIA 1.2 defines what happens when a live region changes: `status` is polite and atomic, and for `aria-atomic` a program walks up to the nearest ancestor that has it. It does not say what happens when a role with a live meaning is put inside another live region. So the only case the specification covers is one region for each message. A `Notice` that appears in a place with `aria-live` is a `group` named by its words, and the place reads it out. Standing alone it is `alert` or `status`. This was read, not heard: there is no screen reader here.

Everything in the review's list "Good, and not to be lost" is still there; its checks still pass.

## What else changed

- New tokens: `--off`, `--shade` (behind a dialog), `--gold-soft` (ticks of soft pity, 3:1 on the bare backdrop in all looks).
- **Movement follows who asked for it.** A list opened with a key is there at once; one opened with the pointer comes from its button. Hover exists only for a real pointer, so a finger leaves nothing behind.
- **With animations off nothing moves.** The shade behind a dialog still faded; found by measuring, fixed in `base.css`.
- **A message has one way out** (`action`) and, for a fault inside Wishtory or a server, "Copy error details". Several tries can run at once, each with its own state.
- **The runner of the browser checks** fails when no check matches the words it was given. Before, a typing mistake counted as a pass.
- One fault of my own from the first round of fixes: the arrow of a select field had left its box. Found on a picture, fixed, and now checked.

## For the pages

What to change when a page branch merges `wt/ui`:

| Was | Is now |
| :--- | :--- |
| An effect of the page that set `scenery.light` | `$effect(() => scenery.stage(ids))`. `scenery.light` is gone. `library.pool` is the pool that is open |
| `prefs.comfortable`, `pullView`, `groupByDay`, `newestFirst` | Gone |
| `RefreshStatus`, `LoadError`, `UpgradeNotice` | Gone. `App.svelte` uses `Strips` and `Outline`; messages are made in `src/shell/messages.svelte.ts` |
| `refresh.state` with the phase `cancelled` | `idle`, and a toast tells it |
| A `Button` with `icon="down"` before its words | Same props; the sign now stands after the words by itself |
| Tests that look for `role=alert` or `status` in the shell | `role=group` |
| "Close this window" | "Close" |
| "Download the whole history again" | "Download all pulls again"; the field of the link dialog is "Address" |
| `:hover` rules of a page | Inside `@media (hover: hover) and (pointer: fine)` |
| Own colours for soft pity, a shade, something unavailable | `--gold-soft`, `--shade`, `--off` |

New with the second round:

| What | What a page does |
| :--- | :--- |
| `catalog.status` can be missing without a message above the page | Settings says so itself: `catalog.statusError`, and `catalog.reloadStatus()` for "Try again". `Catalog.svelte:48` in `wt/settings` shows a skeleton while `!catalog.error`; it has to ask `catalog.statusError`, or it waits for ever |
| No message about figures on Accounts, Import, Settings and About | Accounts and Import say it themselves when `library.accountsError` is set, with `library.reload()` for "Try again" |
| `misfits` and `atEverySize` also find lines of more than 80 letters and text centred over several lines | A page's own checks can now report these. That is meant; I have not run them on the page branches |
| `--measure` is `47ch` | Paragraphs and hints end earlier, at about 65 letters |
| `EmptyState` is left-aligned, in the middle as a block | Nothing; a text that was centred by hand around it goes |
| `Checkbox` | For a choice that counts with the button of its form; the import dialogs may have one |
| A toast stands in the dialog that is open, one at a time, the last one | Nothing. Say it before or after closing the dialog, both work. A test that expects two at once in a dialog finds one |
| `Dialog` starts on its first field that can be used, in a group of radios on the chosen one, never on a link | No `autofocus`. To start elsewhere, `data-autofocus` on the field or around it |
| The field with focus stays in view with its label and its words | Nothing, if the field is a part of the kit. One built by hand needs a `label`, a `fieldset` or the class `field` around it |
| `misfits` puts the pieces of a line together, whatever box or size they have, and reads `textarea`s | A page's own checks can report more than before. Not run on the page branches |
| In a contrast theme of Windows every surface has one colour | What says by its surface alone that it is chosen needs `forced-color-adjust: none` and system colours; see `Choice` |
| A strip's title and text are two parts; `text` can be missing | Only for whoever adds a message in `shell/messages.svelte.ts` |
| Words that tests may look for | "The banners could not be loaded", "This account’s pulls could not be loaded", "120 doubled pulls from a Paimon.moe file were removed", "12 doubled pulls from a file were removed", "Show the safety copy", "Import or export" |

Trial merges with `git merge-tree`; no branch was touched:

| Branch | Conflicts | What to do |
| :--- | :--- | :--- |
| `wt/overview` (`cd217c5`) | `src/README.md`, `scenery.svelte.ts`, `Art.svelte`, `Dial.svelte`, `MiniDial.svelte`, `Tabs.svelte` | `Art`: take its side; it has the same fix (`overflow: clip`) already. `scenery`: take `wt/ui` and call `scenery.stage(ids)` where `measureArt` was. Dials: `.soft` uses `--gold-soft`, its own rule for light looks goes, the rest of its changes stay. `Tabs`: keep its `--tab-*` properties and put the hover rules inside the media query. README: the row on `scenery` from here, the text on `Art` from there |
| `wt/history` (`6b7d313`) | none | |
| `wt/settings` (`5e258ec`) | `src/README.md`, `src/dev/Gallery.svelte` | Keep both sides. In the gallery both added parts |
| `wt/io` (`4467cbe`) | `package.json`, `types.gen.ts` | Not from this round: it stands on an older contract. `package.json`: `"web:test": "vitest run"` and its two lines `types:gen` and `types:check`. Then write `types.gen.ts` anew with `types:gen` |

`docs/using.md` still describes the old interface ("the arrow next to Refresh", "whole history again", `Alt` with 1 to 3). That belongs to the documentation task.

## Decided against, and why

- **Hiding the rail in a narrow window.** 64 px keep every game one press away, and this width only happens when zooming.
- **Removing `clip-path` from two game transitions.** The design names these two.
- **Exit animations for menus and dialogs.** They close at once, which feels faster and avoids trouble with focus.
- **A tooltip on disabled buttons.** Menus say the reason as text.
- **A skip link and page addresses.** There are few stops before the page, and it is a desktop app.
- **Keeping a draft of the history link.** It holds a login key.
- **The file name in the upgrade message.** It is long and only helps once the folder is open.

## Still true from the first half

- Every window from 640x480 to 5120x1440: one `rem` is 16 px up to 1080p, 19.2 at 1440p, 25.6 at 4K. The shell was looked at in portrait at 1080x1920, 1440x2560 and 2160x3840. `atEverySize` and `misfits` in `e2e/harness.mjs` are for the pages.
- `window_ready` is called once, when the content is there or after 400 ms with the outline of the page.
- The gear always opens Settings. Numbers in running text are proportional; the class `digits` lines up columns.
- `navigate(change, move?)` takes the change first. A transition is skipped when the engine needs more than 250 ms to begin it.
- Build targets `chrome130` and `safari26` are my assumption.
- What copies of a W-Engine raise is called "Overclock", as the owner decided. `games.ts` here still says "Refinement" for Zenless; the right word and its test are in `wt/history` and come with its merge (note by the director).
- `src/README.md` is in my commits. If it may not reach main, it has to come out before that merge.

## Concerns

1. **A running refresh is a strip**, so the page moves down when it starts and up when it ends. A place kept free would avoid that and cost 56 px all the time. The builder of the refresh page (U7) should decide it with the real thing.
2. **Many unread errors** in the corner can cover the right side of the page bar. They scroll. This follows from the decision that errors are never pushed out.
3. **The backdrop asks for `library.pity`**, so when that fails, its message stands above every page of the game, also where no pity is shown.
4. **`::backdrop` uses tokens.** An older WebKitGTK does not pass them on there and would show no shade. From memory this is 2.44 or later; not verified.
5. Zenless portraits are cropped tight by row 22.
6. **A message in a dialog makes the dialog higher**, so its buttons move down by half the height of the message when it comes. Since only one stands there at a time, that happens once and not with each. The other ways cover a button or put the message out of reach. In a window zoomed to 200 % all of the dialog scrolls, and a message can be below the visible part until the person scrolls to the buttons.
7. **"Use a history link" is offered after every failed refresh**, also when the server did not answer, where it cannot help. The text there says to refresh again. For whoever builds U7.

8. **"Try again" on a failed start does nothing in the real app yet.** `src-tauri/src/commands.rs` keeps the first error in its `OnceCell`. That is a fix for `wt/io`; in the mock it works.
9. **After a click on empty space beside the list of messages** focus is on nothing, and Tab begins at the top of the window. The other choice was to move it unseen.
10. **Contrast themes** were only simulated in Edge, and only the fields, tabs and rail were looked at. Dials, charts and the marks of a history row have not been checked in them.

## Not tested

- The real app, on purpose: this PC has a real history. The Rust side, the `art` scheme and `window_ready` ran on the mock only
- WebKitGTK: there is none here. The parts of both rounds have only been seen in Edge. The new ones lean on `popover`, `:has()`, `lh` and `ResizeObserver`
- A screen reader, a real French or Russian keyboard, a touch screen (all three were simulated)
- A real monitor above 1080p, and Windows display scaling

Pictures of the third round: `D:/wishtory-wt/ui/e2e/out/r3/`. `s2.png` and `s4.png` are the dialog with a wrong value and a message, and the failed start; `s5.png` the contrast themes with tabs and rail (`s3.png` is before that), `s6.png` the slider; single ones in `c/`.

Pictures of the second round: `D:/wishtory-wt/ui/e2e/out/r2/`, joined in `s4.png` to `s10.png`. `s9.png` is the list at its real size in three games, `s10.png` the dialog with messages, the corner and the failed start on the last commit; single ones in `e/`. Of the first round: `e2e/out/now/`, the state before in `before/`, and side by side in `b3.png` to `b14.png`.
