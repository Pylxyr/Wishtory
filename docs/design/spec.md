# Wishtory: every screen

This is what gets built, screen by screen, with every state. It stands on the design of 22 December (`docs/superpowers/specs/2026-12-22-wishtory-rework-design.md`) and on `.ux-profile.md`; where this page says something else, this page wins, and `docs/decisions.md` has the reason.
How things move is in the section Motion, and what the motion pass changed is in `docs/design/changes.md`. The generated design system (`design-system/wishtory/MASTER.md`) is a second opinion; what was taken from it is in `docs/decisions.md`.

A desktop app: no phone layout. The windows it is designed for:

| Name | Size | Stands for |
| :--- | :--- | :--- |
| Desktop | 1440 by 900 | The usual window; every drawing below |
| Half | 960 by 1008 | Snapped to half of a 1080p screen |
| Small | 640 by 480 | A quarter of a small screen, the least the window can be |
| Wide | 2560 by 1080 to 5120 by 1440 | 21:9 and 32:9 |
| Upright | 1080 by 1920 and up | A turned monitor |
| 4K | 3840 by 2160 | Everything grows with the root size; no layout of its own |

All fifteen sizes of the harness are checked, these are the ones to think with.

## For every screen

**One question.** Each screen is opened with a question. Its answer is the largest thing on it, can be read without a click, and says no more than the saved pulls prove. What does not serve the question or the way to the next one is not on the screen.

**States**

| State | Rule |
| :--- | :--- |
| Loading, up to 100 ms | Nothing is shown. The core answers from the disk of this PC, so this is the usual case |
| Loading, longer | An outline in the exact size and place of what is coming. It stands still. Nothing moves when the content arrives |
| Loading again | What was there stays and is replaced when the new answer is there. Never back to an outline |
| Waiting for a network | Words that say what is happening, a number that grows, and Cancel. Where the button was pressed |
| Empty | What will stand here, and the one button that starts it. No drawing |
| Nothing matches | Which filters are on, and a button that takes them off |
| Error | What happened, what it means for the person's history, and a button that solves it. At the place where it happened. What is still true stays on the screen. "Copy error details" only when the reason is not one of ours |
| Not known | "At least 12", "Not known yet", with the reason one press away. Never a guess, never an empty place |
| No picture | The game's own emblem with the first letter, in the size the picture would have. Tried again when the network is back |

**Nothing jumps.** A place is reserved for everything that comes later: pictures, numbers (tabular figures), messages of a field, scroll bars. A message that nobody asked for never pushes the page away under the pointer: it comes with the first content after the start or with the next change of page, and until then a dot in the rail says that there is news.

**Everything can be undone.** Where something is removed or replaced, the message that says so has the button that puts it back.

**Keys.** `Ctrl+1` to `3` for the games, `Ctrl+R`, `Ctrl+F`, `Ctrl+,`, `F1`; arrows in tabs, lists and the wall; `Escape` closes what is in front. What a key does happens at once, without movement.

## 1. The frame

Rail (three games, the app's own pages below), page bar (game, four pages, account, Refresh), page. It never scrolls.

- **Rail.** Each game's own mark, always in its own colour and corners. A dot says that there is news behind the last button (a catalog update that waits, a new version).
- **Refresh** answers where it was pressed. While it runs, the button's place holds "Character, 143 new" and Cancel; it grows to the left into the free part of the bar, over nothing. At Small it is the number and a cross. The strip above the page that said this before goes away: it pushed the page down and up again.
- **Strips** (one line with a title, one with what to do, one button) are left for what has to be settled: a refresh that failed, figures that could not be loaded, a history that was put in order after an update.
- **Toasts**, lower right, for what worked. At most three, the rest as "2 more". An error in a toast stays until it is read or its action works.
- **Half**: the same. **Small**: the game's short name, pages as a menu button when they do not fit. **Wide**: the bar's content keeps to the page's width.

| State | What is there |
| :--- | :--- |
| Starting | The window shows itself once its fonts and its first content are there, in the base colour before that. No splash |
| No account | "No account yet" in the bar; Refresh works |
| Several accounts | The menu shows each with its pulls, the open one marked |
| Offline | Nothing changes: the app works without a network. Only what needs it says so when it is used |

## 2. The history could not be opened

*Is my history gone?* The first line answers that. Today the page explains how to rename files by hand; a button does it.

```
              Your saved history is damaged
              Nothing was changed. The newest safety copy is from
              Dec 23, 18:30, and has 4,440 pulls.

              [ Restore this copy ]   Choose another copy
              The damaged file is kept beside it.

              Try again     Show the folder     Copy error details
```

| Cause | What it says and does |
| :--- | :--- |
| Damaged, with copies | As drawn. "Choose another copy" lists all with date and pulls; one that cannot be read says so |
| Damaged, no copy | "There is no safety copy on this PC." Buttons: Restore from the cloud, Import a file, Start with an empty history. The damaged file is kept in each case |
| In use by another program | "Another program is using it." Try again, and it tries by itself every few seconds |
| Saved by a newer Wishtory | "This PC has an older Wishtory than the one that saved your history." Open the download page |
| No right to write, disk full | Says which, with the folder. Try again |

Restoring shows the page it would have shown, with a toast "4,440 pulls restored". Needs from the core: the list of copies and `restore_safety_copy` also while no history is open.

## 3. The first start

*What does this do, and how do I begin?* It is the Overview, already alive: the banners that run now need no account. Beside them, in the place of the dial, two steps and one large button.

- "Refresh from Genshin", with where to find the history in that game's own menu.
- "Use a history link" for a game that runs on another PC.
- "Already have your pulls somewhere? **Import a file** or **restore a cloud backup**." The second is new: somebody with a new PC has nothing else to do here.
- The app opens on a game that is installed. With none found: "Wishtory did not find Genshin on this PC", and "Choose its folder" first.
- While the first refresh runs, the steps give way to it, in the same place: "Reading your Wish history", the pool, "240 pulls so far", "This takes about a minute the first time", Cancel. When it is done the dial stands there and fills.
- After it no reveal: 17 5★ of the past year are not news. The toast says "1,204 pulls read, 17 of them 5★".

## 4. Overview

*How far am I, is the next one guaranteed, what is on and for how long, can I get it?* Built; it stays as it is:

```
 (61) Character      (33) Weapon       (45) Standard   (12) Chronicled
     Guaranteed 15 d     75/25 15 d        Always open     No banner now
 ─────────────────────────────────────────────────────────────────────
                                                    ' | | | '
      [ figure ]          [ figure ]               -   61    -
                                                    -  of 90 -
                                                    ' | | | '
                                              Next 5★ is guaranteed
                                                 Soft pity in 13
      Anastasya            Danica          With [ 62 ] pulls saved, 91%
      15 d 8 h left, until Sun, Jan 10        your last five, with pulls
```

- **Half**: figures above, dial and words side by side below. **Small**: scrolls; dial and answer first, then the figures. **Wide**: the next pools' stages stand beside the chosen one. **Upright**: figures, then dial.
- The marks under the last five need their key. The line below them reads "Pulls each one took: ✓ won, × lost, • guaranteed", in the words of the odds of this pool.
- When no picture can be loaded the emblems stand in the middle of the height that the figures would fill, not at their feet; with four of them the upper half is empty otherwise.

| State | What is there |
| :--- | :--- |
| Loading | The strip's outline and the stage's floor; the dial's ticks unlit. The number appears with them |
| Account without pulls | The first start's two steps, with the account's name |
| Not known | "Not known yet" in place of the guarantee, with the reason; "at least 12" on the dial |
| Pulls missing | One sentence: where the gap is and what closes it. When only the person can know: "Did you pull between Mar 3 and Sep 20?" with "I made no pulls in that time" |
| No banner runs | The dial takes the middle, with "No banner now" and who comes next, if that is known |
| Banners could not be loaded | Dial, guarantee and last five stay; the stage says it, with Try again |
| A banner ends while it is open | It goes, the next one comes; the tab says so. No reload |
| Offline | Emblems. Everything else is on this PC |

Left out on purpose: money, totals, averages, tips.

## 5. History

*What did I get, when, and did I win it?* Built up to its last checks. Pools on the left with their dials, the list on the right, 5★ rows as landmarks, 3★ counted in the day's heading and hidden.

- **Half**: the pools go into a select above the list. **Small**: the same, a row in two lines. **Wide**: the list keeps its width; beside it stands what the filter holds: "812 pulls, 12 5★, 63 on average, 5 of 9 won", from runs that are complete. **Upright**: the list, longer.
- A gap is a row of its own at its place: "Pulls between Mar 3 and Sep 20 may be missing", with "I made no pulls in that time". The answer can be taken back at the same row.
- `Ctrl+F` goes into the search from any page of a game.

| State | What is there |
| :--- | :--- |
| Loading | Ten outlines in the height of a row |
| Empty | "No pulls saved for Lumine", Refresh |
| Nothing matches | "No 5★ named "qi" in Weapon Event Wish", Clear filters |
| Error | "This account's pulls could not be loaded", Try again; the filters stay |
| 50,000 pulls | No missed frame at the monitor's rate, neither scrolling nor typing |

## 6. Collection

*What do I have, and what did it cost me?* It must feel like the shelf of a proud owner and not like a grid of cards. The games show it as a list of faces beside one large figure, and so do we: **the chosen one stands on a stage of its own**, and the backdrop takes its colours.

```
 All  Characters  Weapons      [ search ]      Sort by  Newest ▾
 ─────────────────────────────────────────────────────────────────────
  5★, 17 of them                          │
  [face] [face] [face] [face] [face]      │          [ large figure,
  Danica Qiqi   Keqing  …                 │            no box ]
   C2            C1                       │
                                          │    Danica
  4★, 64 of them                          │    Constellation 2   ◆ ◆ ◇ ◇ ◇ ◇
  [f][f][f][f][f][f][f][f][f]             │    Three pulls of it, 214 in all
  [f][f][f][f][f][f][f][f][f]             │    Dec 3, 2026     74   ✓ Won 50/50
                                          │    May 12, 2026    63   • Guaranteed
                                          │    Jan 20, 2026    77   ✓ Won 50/50
```

- It opens on the newest 5★. Nobody meets an empty panel, and choosing another one never moves the wall, because the stage has its place from the start.
- 5★ have large faces with name and copies; 4★ are smaller, with their copies only. A 4★'s name stands on the stage once it is chosen, and the search finds it.
- Copies are drawn as the game draws them: six marks for Constellation, Eidolon and Mindscape; five stars for Refinement, Superimposition and Overclock. More than the most: "and 2 more".
- One line at the end of the wall: "Only what you pulled. Copies from events or shops are not in the history."
- Not shown: what somebody does not own. It answers no question and only sells pulls.
- Arrow keys walk through the wall and the stage follows at once.
- **Half**: wall and stage side by side, the stage narrow, the dates below the name. **Small**: the wall alone; a face opens the stage over it, Escape goes back to the same face. **Wide**: the dates get a column of their own beside the figure. **Upright**: stage above, wall below.

| State | What is there |
| :--- | :--- |
| Loading | Outlines of the faces in their final grid, the stage's floor |
| Empty | "Your first 4★ or 5★ will stand here", Refresh. With pulls but none of these: the same |
| Nothing matches | "No weapon named "qi"", Clear filters. The stage keeps the last one |
| Error | "The collection could not be loaded", Try again |
| Unknown item | Its name and the emblem; "not in the catalog yet" with the dates |
| Its pulls are not all known | "At least 74"; no sum, but "what the first one cost is not known" |

## 7. Insights

*Am I lucky?* and *if I save this many, do I get it?* Two answers in words on the first screen, side by side. Below, for those who want to know why. It reads like a page about one player: no tiles, no equal cards.

```
 Character   Weapon   Standard   Chronicled
 ─────────────────────────────────────────────────────────────────────
  Luckier than 72 of 100                 │   I want [ 1 ] copy
  players with as many pulls             │   With [ 62 ] pulls saved
                                         │
  | | | | | | | | | ▌| | | |             │        91%
  a tick for every one of 100, yours lit │   ▁▁▂▃▅▇████  50%  90%  certain
                                         │   ──────●──────────────── 180
  Based on 640 pulls: 11 5★, where the   │   Certain with 119. Counts on no
  rates give 9.8.                        │   Fate Point yet.  Why?
 ─────────────────────────────────────────────────────────────────────
  Most of your 5★ came between 70 and 79        (where they landed, against the rates)
  You won 5 of 9, and lost the last two          (every decided one as a mark, oldest first)
  Your busiest month was August: 212 pulls       (months, with what they cost in primogems)
```

- Each heading below is the finding itself, and the drawing under it proves it. Drawn in each game's hand like the dial: needles, bars, blocks. Accent for the person, muted for the rates, gold and purple only for 5★ and 4★.
- The planner's number and curve follow the slider in the same frame; nothing is asked for while it moves. The saved pulls are the same number as on the Overview. The field also takes primogems, jades or polychromes.
- Values can be read with the pointer and with the arrow keys, and each drawing has its sentence and a table for a screen reader.
- **Half**: luck above, planner below, both on the first screen. **Small**: planner first, it is the one people come back for. **Wide**: the first drawing moves up as a third column. **Upright**: like Half, with the drawings on the first screen.

| State | What is there |
| :--- | :--- |
| Loading | Outlines of both answers; the planner's field works already |
| Fewer than 50 pulls | "Luck can be told from 50 pulls. You have 23." The planner works. Drawings only for what there is |
| No pulls, no account | The planner, counting from 0 and saying so, and Refresh |
| Gaps | "Based on the 210 pulls since Sep 20", with why |
| Guarantee not known | The plan counts on none and says so |
| Pool without a featured one | "Any 5★" in place of copies |
| Error | "The figures could not be loaded", Try again. The planner stays if its answer is there |

## 8. Import and export

*Bring my history in*, and *keep it safe*. Two panels, and cloud backup under the second: it is the third way to keep something safe, so it stands here and not in Settings.

- **Left, after an import**: the result takes the free room below the button and stays. "1,204 pulls added to Lumine and Aether. 88 were already there." and "Undo import" for as long as nothing else was saved since, also after a restart. What was left out has a number and a reason.
- **Right**: "Export all history" in one file that Wishtory reads again. Below it "For another app", with account and format, and how many pulls that format has to leave out before anybody presses.
- **Cloud backup**: not connected: one sentence on what is kept and that only the passphrase opens it, then the button. Connected: when the last one was made, the switch for automatic ones, Back up now, and the list with PC, pulls and date.
- **Half and Small**: one panel below the other. **Wide**: three columns.

| State | What is there |
| :--- | :--- |
| Importing | "Reading the file" on the button's place, with a number once there is one |
| Not a file we read | "This is not a UIGF, SRGF or Paimon.moe file", and which button in that app makes one |
| Nothing new in it | "All 1,204 pulls were already there." That is good news and looks like it |
| Nothing to export | The right panel says so and offers no button |
| Backing up, restoring, signing in | What is happening, and Cancel |
| Offline | "Google Drive could not be reached. Your history on this PC is safe." Try again |
| Sign-in ended | "Google ended the sign-in", Sign in again. Automatic backups wait |
| Passphrase does not open the newest backup | Two ways: enter the right one, or start a new set. What each does to the old backups |
| Not clear which passphrase is right | Keep the saved one, or take the new one, with what that means |
| Restoring | Before: what changes on this PC in numbers. After: Undo |

## 9. Accounts

*Which accounts are here, and can I name or remove one?* A list, one line for each: name, pulls, UID and server, Rename and Delete. Grouped by game with its mark.

- Rename happens in the line; Enter saves, Escape leaves it as it was.
- Delete asks once: "Delete Lumine's 1,200 pulls?" with the safe button in focus. After it: "Lumine's 1,200 pulls are deleted", with **Undo**.
- "Delete all saved history" stands apart at the end, names all pulls and accounts, and can be undone too.
- **Small**: the second line under the name. **Wide**: the column keeps its width.

Loading: outlines of three lines. Empty: "An account appears here with its first pull", Refresh, Import. Error: "The accounts could not be read", Try again; no button that deletes.

## 10. Settings

*Change one thing and go.* In this order, which never changes: Look, Game folders, Game catalog, Safety copies, Diagnostics. A message that leads here goes to its section and puts the focus on it.

- **Look.** The ten themes as swatches with their base and accent, "Follow the game" first: a colour is chosen by seeing it. Dark, light, system. Show animations. All of it at once, without saving.
- **Game folders.** What was found for each game; a folder can be added. "Not found" says where it looked.
- **Game catalog.** State, last check, automatic updates. A waiting update is one line, "An update is waiting. It reads 1 saved pull differently"; "Show what changes" opens the list of changes and of the person's own pulls that it touches, and only there stands "Apply this update". Earlier ones are folded.
- **Safety copies.** Date, why it was made, how many pulls, Restore. One that cannot be read says so and cannot be restored.
- **Diagnostics.** Off. What the log keeps and what it never keeps.

| State | What is there |
| :--- | :--- |
| Loading | Each section by itself; Look is there at once |
| A section could not be read | It says so, with Try again; the others work |
| Checking for an update | On the button; then "You have the newest" or what is new |
| No safety copy | "One is made before anything is removed or replaced" |

## 11. About

*Which version is this, and where do I get help?* Version, a new one with its date and "Open the download page", links, keys, data and licence. Loading: outlines. Offline: "The check needs a network", Try again.

## 12. A new 5★

The one big moment. After a refresh that found new ones, not after the first one of an account.

```
                               2 of 3

                        [ figure, very large ]

                              Danica
                        Won 50/50 after 74 pulls
                        (the dial, filled to 74)

                  Next  (click, Space)        Skip all  (Esc)
```

- Oldest first. The backdrop bursts in gold, the figure arrives, then name and result, then the dial runs to its number.
- **It stays until the person goes on.** The plan let it leave after 2.5 seconds; people take pictures of this, and nobody wants to miss it.
- Going on works from the first moment, also while it still arrives. No button is ever dead.
- "Lost 50/50" is told plainly, with what it means: "The next one is guaranteed."
- More than ten: one screen with all of them, face, pulls and result.
- Animations off: the same screens without movement. Nothing flashes, in any setting.
- **Half, Upright**: figure above, words below. **Small**: figure beside the words. **Wide**: the figure keeps the middle.

States: no picture: the emblem, large. Unknown pull count: "after at least 74 pulls". Unknown result: nothing is said about it.

## 13. The history link

A dialog with one field, "Address", for the link a person copies from the game or its log. Kept nowhere, offered by nothing. Says for which game it is, and where that game shows it. A wrong link says what is wrong with it: of another game, too old, cut off. "Download all pulls again" as a box. While it reads, the dialog closes and Refresh's place shows it.

## Motion

Two things may be large: the backdrop, which is always alive, and a new 5★. Everything a person operates is quick or still. Only `transform`, `opacity` and `clip-path` move.

| What | Why it moves | In | Out | Interrupted |
| :--- | :--- | :--- | :--- | :--- |
| Press on a control | It was heard | `scale(0.97)`, 150 ms | 150 ms | Turns round where it is |
| Tooltip | Does not pop up | 125 ms, from its control, `scale(0.97)`; the next one at once | 100 ms | Turns round |
| Menu, list, "Why?" | Shows where it comes from | 150 ms from its button: Genshin grows from 0.97, Star Rail opens along its edge, Zenless in three steps | 100 ms, faded | Turns round |
| Dialog | The page waits behind it | 200 ms, up by 0.5 rem; the shade fades | 150 ms; the page can be used at once | Turns round |
| Toast | Comes and goes at the same side | 200 ms, up by 0.5 rem; the others make room | 150 ms | Turns round |
| Page | Which way one went | 200 ms, 0.5 rem and a fade | 100 ms | The newest wins |
| Game | A world is entered | 300 ms, each in its own way; the backdrop takes 900 ms and nobody waits for it | 100 ms | The newest wins |
| Dial to a new value | Shows the pulls that were added | 700 ms after a refresh, 300 ms for another pool | | Goes on from where it is |
| Figure under the pointer | It is alive | A soft spring, 6 px at most | the same | Follows |
| Another one on the Collection's stage | Not a cut | 200 ms fade with `scale(0.98)` | 100 ms | The newest wins |
| Picture that has loaded | Does not pop in | 150 ms fade, the first time only | | |
| New 5★ | The moment | Burst, figure 500 ms, words 300 ms later, dial 700 ms | 200 ms | Goes on at once |
| Backdrop | The world behind it | Always; 1 s to other colours | | |

- **Nothing moves** when a key does it, in lists and while filtering, in charts, on the focus ring, and when an outline gives way to its content.
- **Curves:** `--ease-out` for what comes and what goes, `--ease-in-out` for what changes its place, linear for what turns. No `ease-in`.
- **Transitions, not keyframes,** for all that a person can open and close; the start with `@starting-style`.
- **The system's "reduce motion":** no movement, fades of at most 150 ms, a still backdrop. **"Show animations" off:** everything at once.
- **Hover** moves only with a real pointer.
- **Frames:** none is missed at the monitor's own rate (the owner's has up to 185 Hz, which leaves 5.4 ms) in switching pages and games, scrolling 50,000 pulls, dragging the slider and the reveal; measured as the slowest frame. What runs during a page change runs in CSS, not in script.
