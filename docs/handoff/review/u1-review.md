# Review of U1, the interface foundation

Reviewed: `WORKTREES/ui` at `93a86a6`. File names below are relative to it. Pictures are in
`docs/handoff/review/u1-check/shots/`, scripts one folder up.

**How it was checked.** Code read, and the app used on the mock in Chromium: three games, dark and light, the 15 sizes, 490 wide, all states.
Some pictures and one script also in WebKitGTK 2.52 with the builder's viewer (software drawing). To see whether the README leads a builder to the
right page, I wrote three trial pages (History, Insights, Accounts) in my own copy, `u1-check/app`, with the real backdrop from `wt/scene`
(`c324ae8`). Nothing in the project was edited; Vite and Vitest wrote only their ignored caches.

"Seen" means I reproduced it or have a picture. "Code" means it follows from the source and was not run.

## Findings

No critical finding.

### Important

| # | Sure | Where | What a person notices | Fix |
| :- | :- | :- | :- | :- |
| 1 | Seen | `src/lib/state/library.svelte.ts:42-47`, `:53-60` | One answer that failed once (say Insights) leaves "This account's history could not be loaded" on every page of that game. "Try again" on another page does nothing, although the backend works again: only fields on screen are asked again, and the old error stays. The notice has no cross either. | In `error`, count only entries of the current era; in `reload()`, drop entries that hold an error. |
| 2 | Seen | `library.svelte.ts:86-87`, `refresh.svelte.ts:68-77` | After a refresh whose figures cannot be read again, the old pity stays, beside "10 new pulls saved." (`b-stale-after-refresh.png`). When the account list fails there, only a toast says so, and the page looks current. | Say it: "These figures are from before the last refresh." Mark `library` as out of date also when `accounts.load()` fails. |
| 3 | Seen | `accounts.svelte.ts:10`, `catalog.svelte.ts` `load()` | Two loads at once: the older, slower answer wins. In my test an account that was gone came back, with its old nickname. | Number each load and ignore any answer but the newest. |
| 4 | Seen | `src/shell/AccountMenu.svelte:31` | While loading, the bar says "No account yet" to somebody with 1,200 pulls (0.7 s with `?slow=1`). | Show nothing, or a skeleton, until `startup.phase` is `ready`. |
| 5 | Seen | `features/refresh/RefreshStatus.svelte:31`, `LinkDialog.svelte:61`, `refresh.svelte.ts:32` | "Genshin could not be refreshed", then "Use a history link" while Star Rail is open: the dialog asks for the Star Rail page, and the Genshin link is sent as Star Rail. The core refuses such a link (test in `wt/io`), so no wrong data is saved, but the offered way out fails. | Give the dialog and `start()` the game of the failed refresh. |
| 6 | Seen | `session.svelte.ts:69-72` | Picking account A, B, A quickly ends on B. Picking an account in the moment of a game change saves a Genshin UID as Star Rail's choice. | Compare with a goal, as `#go` does, and take the game when the click happens. |
| 7 | Seen | `src/lib/ui/Dialog.svelte:12-13`, `:38-42` | The comment says `onclose` "runs whenever it closes, however that happened". It does not run when a button sets `open = false`. In my trial the typed passphrase was still there at the next opening. U6 will build passphrase dialogs on this. | Call `onclose` from the attachment's cleanup, once, or correct the comment and the README. |
| 8 | Seen | `src/App.svelte:64`, `:94-97` | Messages take the page. Three of them use 270 of 648 px at 1280x720; at 640x480 the page starts below the window (`f-three-640.png`), and `main` and `.page` both scroll, which the profile bans. One finished refresh takes 56 px and stays until it is closed, so a one-screen Overview no longer fits. | Success as a toast. One strip at a time, the most urgent first, "2 more" behind it. |
| 9 | Seen | `src/lib/state/toasts.svelte.ts:49`, `stores.svelte.test.ts` "never piles up" | Four successes push out an unread error, though errors "stay until closed" (F10). The test pins this behaviour. | Drop the oldest message that is not an error first. |
| 10 | Seen | `Toasts`, `Notice` | Closing a toast or a notice with the keyboard drops focus to the page body, so the next Tab starts at the rail. The profile asks for focus to return. | Move focus to the next message, else to `#page`. |
| 11 | Seen | `startup.svelte.ts:83-89`, `prefs.svelte.ts:57-62` | After updating to 0.9.0 while offline, the gear says "Wishtory 0.9.0 is available". A damaged entry gives "Wishtory undefined is available". A check time in the future stops all checks. `pullsToSpend` accepts -5.5. | Clear `appUpdate` when the version changed, before asking. Check its fields. Treat a future time as never. Keep whole numbers from 0 up. |
| 12 | Seen | `catalog.svelte.ts:72-75`, `startup.svelte.ts:25` | If only the catalog status or the banners cannot be read, "Wishtory could not start", and the person cannot reach their own history. | Only the accounts and the items have to be there; report the rest and go on. |
| 13 | Seen | `src/lib/ui/Switch.svelte`, `Notice.svelte` (`.words`) | In a wide panel the switch stands about 160 px short of the edge, in line with nothing (`a-settings-*`). In a wide notice the button hangs in mid-strip. It is on the only finished page, so it will be copied. | `margin-left: auto` on the control, or the control right after its words. |
| 14 | Seen | `src/styles/games.css`, `src/lib/ui/Panel.svelte:16` | Star Rail has no cut corner, though the design's Look table asks for one. Commit `bcc0397` removed it; the report does not list it. The class `cut` is left without a style. | Bring it back with a `clip-path` that WebKitGTK draws too, or have the design changed. |
| 15 | Code | `src/lib/ui/Tabs.svelte` | A tab can only be a word. The Overview's pool strip needs a small dial, two lines and faces in each tab, so U3 would rebuild the arrow keys. | An optional snippet per tab. |
| 16 | Code | plan, tasks U3 to U7 | Parts that two builders would each invent; list under question 2. `Dial`, `MiniDial` and `Art` come from U3, but U4, U5 and U7 use them while all five start together. | Add the small ones now. Build U3's three first, or agree on stubs with fixed props. |
| 17 | Seen | `src/README.md` | It never names `info.r5`, `info.r4`, `rankLabel`, `percent`, `plural`, `groupDigits`, `ago`, `dayLabel`, `matcher`, `csvRow`, `inSoftPity` or `pityBar`. Following it, my Zenless filter read "S-rank" beside "5★ and 4★" (`tt-history.png`). | One table of helpers, and one rule for what a 5★ is called in each game. |

### Minor

| # | Sure | Where | What a person notices | Fix |
| :- | :- | :- | :- | :- |
| 18 | Seen | `shortcuts.ts:17-20` | Ctrl+1 to 3 do nothing on a French keyboard, where the key gives "&", "é", `"` (sent as an event, no real keyboard). | Use `e.code` for digits. |
| 19 | Seen | `AccountMenu.svelte`, `Menu.svelte` | Ctrl+2 leaves the account menu open over the other game. A menu also stays put while the page scrolls away under it. | Close on a change of `session.view` and on scroll. |
| 20 | Seen | `shortcuts.ts:22` | After a failed start, Ctrl+R starts a refresh behind the error screen. | Shortcuts only when `startup.phase` is `ready`. |
| 21 | Seen | `Rail.svelte:37`, `Tabs.svelte:54` | The dot for news is gold, which the design keeps for 5★. In light looks it is a brown speck. | Accent or text colour. |
| 22 | Seen | `src/lib/ui/ItemIcon.svelte` | Star Rail and Zenless faces are round pictures in square tiles, with coloured corners showing (`cc-items.png`). | Scale the picture up inside the tile. |
| 23 | Seen | `Button`, `SelectField.svelte:23`, `AccountMenu` | Three arrows for "opens a list": left of the word, right of it, and a filled triangle. | One chevron, always on the right. |
| 24 | Seen | `.panels` in `src/styles` | Panels of different height leave ragged holes (`tt-insights.png`). This is the one place that looks generated. | Let a page name its columns, or stretch the rows. |
| 25 | Seen | `AccountMenu` | "UTC+8, 1,200 pulls": the comma between facts is also the comma in the number. | Put the pulls on the right, or write "1,200 pulls, UTC+8". |
| 26 | Seen | `LinkDialog.svelte`, `Dialog.svelte:66` | "link" and "history" are repeated in almost every line; hint and error say the same and end in "https://."; "Close this window" can be read as closing the app. | See "Wording". "Close" for the cross. |
| 27 | Seen | `UpgradeNotice.svelte` | "Once from a file and once from the game. Every pull is now kept once": three times "once", two meanings. | "They came from a Paimon.moe file and from the game. The doubles are gone, …" |
| 28 | Seen | `games.css` | Title and tabs share no line: the title's baseline is about 2 px lower in Genshin, level in Star Rail, 4 px lower in Zenless. Star Rail panel titles sit 3 px above their button. | A small shift per display face. |
| 29 | Seen | `Menu.svelte` | Menu icons sit 2 to 3 px above the middle of their words. | Centre them on the line. |
| 30 | Seen | `rememberScroll` | If the content arrives after the page, the saved place is replaced by 0. The cache makes this rare. | Do not save until the place was restored or the person scrolled. |
| 31 | Seen | `prefs.svelte.ts:11-17` | `comfortable`, `pullView`, `groupByDay` and `newestFirst` have no user in the code. The plan's History does group by day. | Say in the README which are meant for U4; drop the rest. |
| 32 | Code | `Tabs.svelte` | Two sets of tabs with the same ids on one page give double ids and wrong names for a screen reader. | Prefix with `$props.id()`. |
| 33 | Code | `scenery.svelte.ts:20-24` | The light warms with the character pool even when the weapon pool is on stage. | Take the pool on stage. |
| 34 | Unsure | `App.svelte:64`, `Notice` | A `role=status` inside an `aria-live` box may be read twice. No screen reader here. | One of the two. |
| 35 | Seen | `App.svelte:91` | The rail is 80 px, the plan says 76; not listed as a deviation. | List it or change it. |
| 36 | Seen | `App.svelte:95` | On ultrawide windows notices are centred while the page bar starts far left, so their edges do not meet (`z-account-3440x1440.png`). | Line both up with the page. |
| 37 | Seen | `App.svelte:80` | At the start every page shows the same grey slab, which looks like none of them. | An outline per page, or nothing for the first 400 ms. |
| 38 | Seen | `Gallery.svelte` | The example hint "Shown in place of the UID." is wrong now: without a nickname the app says "Account 2". | Change the example. |
| 39 | Taste | `games.css` | Genshin's thin panel titles look weaker than the bold labels under them. | Weight 700 for that face. |

### Suspected and not so

- **A late event of an earlier refresh:** a second one cannot start before the first has ended, and `cancelled` is handled.
- **Another account's figures after quick changes:** the lookup by account holds, and the test for it can fail.
- **Things that move without need:** in 3 idle seconds no frame was asked for, no element changed, no animation ran.

## The three questions

**1. Three worlds or three colour themes?** One app with three themes, for now. With the real backdrop the Overview can become three worlds. On History,
Insights and Accounts only colour, typeface and corners change (`tt-history.png`). Within the profile, in this order:
- Star Rail's cut corner back.
- Each rail tile always in its own game's typeface, corner and colour; today all three take those of the open game.
- An own mark under the chosen tab: a small four-point star in Genshin, a thin line with an end tick in Star Rail, a thick slab in Zenless.
- Each game's own words: Constellation, Eidolon, Mindscape; Wish, Warp, Signal Search.
- Stronger lines in Zenless, and a size correction per typeface: Dela Gothic One looks much larger than Josefin Sans.

**2. Is every component needed, is one missing?** Every component has a user in the plan. Missing:
- a number field for "pulls saved" (Overview and Insights, the same saved value), with a slider for Insights
- one set of words and colours for won, lost, guaranteed and not known (Overview, History, Insights, reveal)
- a face with its pity under it (Overview, History, Insights, reveal)
- the sentence about the guarantee, with "Not known yet"
- a password field with show and hide (Import and export)
- a side panel (Collection)
- a list of names and values (Accounts, About, side panel)

**3. Can wrong data still show?** Figures of another account: no, not in any test. Still possible: a late account list brings a deleted account back (3),
old figures look current after a failed reload (2), quick clicks end on the wrong account (6), damaged or old choices give false update messages (11),
and "No account yet" is false during the start (4).

## The skills

**anti-slop, S1 to S15.** No match in the code or the pictures; the profile's bans were searched again on the tip. S4 is the closest: the rail lets 45% of
the backdrop through, without blur. The newer parts: sizes in `rem` hold from 640 to 5120 wide and in WebKitGTK; the darker light gold passes, but as a
dot it is a brown speck (21); the upgrade notice has 13 and 27; the start of the window is sound. What would give it away as generated: the `panels`
grid with its holes (24), a switch in line with nothing (13), and one layout in three colours (question 1).

**ux-audit.**

| Gate | Result | Why |
| :- | :- | :- |
| 1 Banned looks | pass | search and pictures; the nested scrolling is under 9 |
| 2 Dialog or inline | pass | dialogs only for the link and for questions |
| 3 Rename without a jump | not here | Accounts builder |
| 4 Questions before a loss | pass | names account and number, focus on the safe button |
| 5 Wording | pass with 25 to 27 | |
| 6 Check on leaving a field | code only | not run again |
| 7 Motion | pass | nothing runs when idle; two `clip-path` changes are in the design |
| 8 Page pattern | not here | pages are empty |
| 9 Widths | fail | no sideways scroll at any size, but nested scrolling with messages (8) |
| 10 Finish | fail | 13, 24 |

Domain skills. Fail: spacing (13, 28, 29), viewports (8), keyboard (10, 19), loaders (4, 37). Pass with a note: colour-palette (21), typography (39), verbs and
labels (26), errors (5), defaults (11), icon-buttons, surfaces (7), motion, transitions, reduced-motion, anti-slop, forms. For the page builders: page-patterns, empty-states.
Colour share, by eye: the accent is far below 10% in the shell; it can only be judged with full pages.

**Heuristics.** H1 status: 2, 4. H2 real world: 17. H3 control: 6, 19. H4 consistency: 23, 28. H5 errors avoided: 5. H6 recognition: no finding; tooltips carry
name and shortcut. H7 speed: 18. H8 restraint: 8. H9 recovery: 1, 5, 9. H10 help: no finding; a failed refresh says what to do in the game.

**Accessibility.** Contrast in all ten themes, both modes: muted text at least 6.5 on panels, accent 5.4, error 6.1, control edges 3.1. One pair is under 4.5: purple text on
the purple wash (4.35, Eridu, dark), so page builders should not write on it. On the real backdrop with strong colours, muted text reaches 5.7 or more (first
percentile of the pixels behind it, 4 frames per look). By keyboard alone every stop in the shell and the gallery has a visible ring, menus and tabs take arrows, and dialogs
return the focus. Failing: 10. To hear: 34.

**Wording of the link dialog.** Now: "Use a history link / Use this when Wishtory cannot find the Star Rail history page by itself. The link stays … / History
link / The whole address … / Download the whole history again / Read pulls from link". Better: "Use a history link / For when Wishtory cannot find your Star Rail
pulls by itself. What you paste stays on this PC and goes only to the game's own servers. / Address / Starts with https:// / Download everything again / Read pulls".

**The player.** In the first minute they look for pity, the guarantee and what is on now. The shell leaves the room for that and asks for one click at most, to
change the game. In their way: the false "No account yet" (4), and strips that push the dial down after each refresh (8). Nobody asked for the arrows and dots.

## The code

Tests: 102 of 102 pass in the worktree. I read those of `library` and the other stores: none that cannot fail, but one pins finding 9. With 50,000 pulls
the main thread was busy for 563 ms at the start and 442 ms at a game change; the mock makes its data on the same thread, so this is an upper limit, not
the app's own time. Dragging in 16 steps from 1280 to 490 and up to 1900 broke nothing.

## Good, and not to be lost

- Answers are kept per account and looked up by the open one; a page is built anew for each account.
- A quick change of game compares with where the person is heading.
- Names wrap and are never cut; the UID stays off the pages people share.
- One `rem` for every window, and `atEverySize` to prove it.
- Dialog care: safe button first, typed text protected, late close events ignored.
- One real tooltip, with shortcuts, also above dialogs.
- A typed command list shared by client and mock, and a mock with gaps, late and failing answers.
- Quiet panels, one accent, bundled fonts, no banned looks, one switch for all motion.

## Not tested

- WebView2, the real Tauri app, a real graphics card, a real high-density screen, a screen reader, a real French keyboard.
- Speed in WebKitGTK: software drawing on a shared machine says nothing about it.
- `npm run check`, `npm run build` and `e2e:shell` were not run again. The tests in `lib/domain` were run, not read; of `refresh`, `session` and `prefs` I read only the names.
- The trial pages used the real backdrop at `c324ae8`, which is still being changed.

## Verdicts

1. **Does it meet the task? Not yet.** The structure is right and can stay. Before the page builders start: 1 to 7, because every page stands on them, and 13 to 17, because every page would copy or work around them. 8 to 12 can be fixed beside them.
2. **Is it free of slop? Nearly.** No banned look and no match on S1 to S15. The loose switch and notice (13), the ragged panel grid (24) and the sameness of the three games outside the Overview have to go first, or five pages repeat them.
