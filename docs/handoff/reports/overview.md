# Overview

The page people open Wishtory for: how far am I in every pool, is my next 5★ guaranteed, who is on and for how long, can I get them with what I saved. Branch `wt/overview`, worktree `D:/wishtory-wt/overview`, nothing pushed. This report is for the whole page and replaces the drafts.

## Where it stands

Last commit `a490a00` on `wt/overview`, tree clean, nothing pushed, my server and browsers stopped. Every run below was made on that commit unless it says otherwise.

| Check | Result |
| :--- | :--- |
| Unit tests | 304 of 304, 35 files |
| `npm run check` | 0 errors, 0 warnings, 327 files |
| `vite build` | built |
| `npm run e2e:overview` | 92 of 92 |
| `npm run e2e:shell` | 82 of 82 |
| `npm run catalog:test` | 81 of 81 |
| Sweep of windows, on `619a0bb` | 238 pictures, no finding |
| Contrast, on `619a0bb` | 1,962 texts in two windows, 0 under their limit |

**Open**

- (open) The real pointer was not run again after `ba17f17`. The checks for a change that is interrupted are part of `e2e:overview` and pass.
- (open) The contrast themes were looked at on `58f0487`, not on the last commit. Since then sizes, places and the strip changed, and no colour.

## The findings of the review

| Finding | What I changed | Commit |
| :--- | :--- | :--- |
| 1. Text on the art | The gap between art and words is as wide as the art reaches with its lean (`PoolStage.svelte`). It holds for every stage, not only for how to begin and an unknown guarantee: the check also found words of a plain dial 2 px on it at 1536 by 864, and one gap keeps the art in its place when the pool changes. Checked in every window, with a new state for an unknown guarantee | `2f5d255` |
| 3. A crowd before the dial | In a narrow window that scrolls, the dial, its answer and the pulls saved come first with more than two on the stage, as how to begin did already. Checked at 640 by 480 with four | `2f5d255`, `a490a00` |
| 2. A rank over two lines | `lib/ui/Ranked.svelte` keeps every rank of a sentence whole. `Guarantee`, the answer, the 4★ line, the reasons, the last 5★ and how to begin use it. Checked in the three windows of the review | `ed252de` |
| 5. Width of the number field | `.number .control` outweighs the general rule. In a mock build: 245 px before, 68 after, and the sentence is on one line | `6c5641c` |
| 4. The 400 ms began anew | A place counts from the first change it still waits for; one that is new or moves takes over that time (`Art.svelte`, `leave.ts`). Four changes in 540 ms with pictures that do not come: the last faces stood for 1108 ms before. Now they begin to go at 406 | `2553809` |
| 6. Length and curve twice | The scripts read `--calm` and `--ease-out` from the tokens, also the curve that Svelte wants as a function. How long a leaving picture stays is that length and 50 ms. Checked with other tokens | `9362361` |
| 7. A sentence on three lines (came with 2) | `Ranked` gives one element and no loose pieces, so a grid cannot take the sentence apart. Checked in the three games: 4.9 times as high as its letters before, one line now | `74c03e3` |
| 8. The dial jumped at 800 by 1000 (came with 3) | The page measures whether its stages are higher than the window, and only then does the dial stand before a crowd (`Overview.svelte`, `scrolls`). A limit in the styles would have been a guess: light cones scroll up to about 1400 high where characters fit from 1160 on. Checked in the list of windows in which the dial keeps its place | `a490a00` |

Each check was seen to fail before its correction; 5 was measured instead, and has none in the suite.

Looked at: Genshin at 1280 by 720, 1440 by 900 and 1536 by 864 without pulls and with an unknown guarantee, Zenless at 960 by 1008 and 1280 by 720, Star Rail at 640 by 480 with four (`e2e/out/six-*.png` in the worktree, from `9362361`); and the places of 7 and 8 (`e2e/out/last-*.png`, from the last commit).

## What the page is made of

| File | What it holds |
| :--- | :--- |
| `features/overview/Overview.svelte` | The strip of pools, which stages stand beside each other, who comes next (fetched ahead), who leaves |
| `features/overview/PoolStage.svelte`, `Figures.svelte`, `Numbers.svelte` | One stage: who is on, and the dial with what it means |
| `features/overview/PoolTab.svelte`, `Begin.svelte` | A pool in the strip; how to begin, for somebody without a saved pull |
| `features/overview/words.ts`, `fit.ts`, `counted.ts`, `sized.ts`, `names.ts` | The sentences, the size of the names, what is known of a counter, sizes in rem |
| `lib/domain/stage.ts` | The rules of the composition: `castOf`, `roomOf`, `heightOf`, `beside`, `below`, `inLines` |
| `lib/ui/Art.svelte`, `ArtPrint`, `ArtEmblem`, `ahead.ts`, `leave.ts`, `halftone.ts`, `melt/` | Large pictures: how they stand, melt into the scene, come, and leave |
| `lib/ui/Dial.svelte`, `MiniDial`, `dial-shapes.ts`, `lib/domain/dial.ts` | The dial of each game |
| `lib/motion/lean.svelte.ts` | The art leans toward the pointer |
| `scripts/draw-melts.mjs`, `scripts/update-icons.mjs` | Draw the curves of the melt; bring the table of picture names up to date |
| `e2e/overview.mjs`, `e2e/checks.mjs`, `e2e/harness.mjs` | The checks in the browser (`npm run e2e:overview`) |

## Seen as a player, and changed

1. Four characters were small under an empty upper third. They stand close and high now, like on a poster.
2. **Star Rail's light cones stood on the ground under an empty half** (0.48 of the stage at 1920 by 1080). They are framed, so they hang in the middle, on one axis with the dial, names and time right below. What has no frame stands on the ground. (`58f0487`)
3. **The W-Engines beside another stage stood under an empty half** (0.47 to 0.50 at 2560 by 1080 and wider). Their print is square, and got the width of a slender blade. (`58f0487`)
4. **Nothing answered while a pool or the stage beside was being pressed**, though every other button gives way. Both do now. (`58f0487`)
5. A pool that changed carried its old pictures off to where the new ones came, up to 224 px. Whoever leaves melts away where they stood, and stays until the next ones are there. (`d327c0b`)
6. The first visit to a pool showed the last people over the new names for up to 800 ms. The pictures of the other pools are fetched ahead: 4 to 37 ms from the click to the right picture in 10 of 11 pools, on the real hosts. (`5be5086`)
7. At the start an emblem stood large in the middle, then small elsewhere. Now nobody stands there until it is known who is on.
8. The line "Pulls each took" explained no mark. It says now what the marks under these five mean, and only those that are there. (`8357153`)
9. The dial took 700 ms for every change. Now 700 for news, 300 for another pool, none for a key. (`c11168d`)
10. Who begins on a new PC did not learn that a cloud backup exists. The begin page names it. (`1108dcb`)
11. The dial lights faintly how far the saved pulls reach, and the page says how many more make it certain.
12. How long a banner still runs is said together with the day and the time on this PC's clock.
13. Names over two lines and sentences were centred. Names get smaller first, to stay on one line, and lines begin at one edge.
14. The time that is left had 3.9:1 on the chosen tab where the backdrop is brightest. The chosen tab has a surface of its own.
15. A narrow window squeezed the art flat. The stage is as high as what stands on it: 640 by 480 shows two characters, the dial and the counter without scrolling.
16. The newest Genshin characters were stretched from 800 by 507. Their large picture exists under a name Wishtory did not know. W-Engines exist only as 156 by 156 and stand sharp in front of a halftone print of themselves.
17. Without an account a stage beside had grey placeholders for ever; words in a small dial touched its ticks; a figure stepped on its name when the art leaned down; a stage beside had its name far above small weapons.
18. **One pool in the strip showed who is on, and the one beside it did not** (Genshin at 1280 by 720, with "Not known yet"). The limit was a guessed width. It also hid the faces in many windows that had room for them. Now the browser tells whether they fit, before anything is painted, and all pools follow. (`86d82d9`)
19. **Six pools took two rows** from 1024 to 1048 wide, and in Star Rail with both collaborations up to 1160. At 960 by 504 that pushed "No banner now" half out of the window. In a low window the names and counters stay in one row now, and words without room go as a whole; a higher window has a second row, where nothing is left out. (`86d82d9`)

## Decisions, and the other way each time

| What | Taken | Not taken, and why |
| :--- | :--- | :--- |
| Four light cones under an empty half | They hang in the middle | Larger cones: four in a row are limited by their width. Overlapping ones would cover art |
| Which sorts of things stand on a stage | One table, a row for each sort with its width, height and whether it is a thing | Two tables and an `if`: a new sort could be forgotten in one of them |
| Who leaves a stage | Copies of what was seen, left where it stood, under everything else | A second generation of the whole stage: twice the dials and numbers in the one frame there is. Putting the copies in before anything is measured was built and gained nothing measurable, so it went |
| Curves of the melt | Pictures, as files; a painting waits for its curve | Gradients: the graphics card builds a program first and everything waits 67 to 150 ms. The same pictures as text in the styles: read again for every picture that comes, 0.3 ms more style work for each change |
| Pictures of the other pools | Fetched one at a time after those on the stage | Holding the names back until the picture is there: nobody would know that the click was heard |
| The lean | A spring that writes `translate` on each figure | One CSS variable for all: 191.7, 139.5 and 211.2 elements restyled for each move of the pointer in the three games. Now 5.7, 6.0 and 8.8 |
| How fast the dial runs | The dial knows by itself what is news | A prop: every page would have to work it out |
| The strip | Pools share it evenly; faces and time go as a whole where there is no room | Tabs as wide as their content: they moved when the answers came, and somebody clicked beside them |
| Who is on, in the strip | The browser says whether the faces fit (`ResizeObserver`, `PoolTab.svelte`) | A larger limit: another guess, which takes the faces from windows with room |
| Many pools in a low window | One row, decided by the names; words go as a whole | Shorter names: they would no longer be the game's own. Always two rows: the stage leaves the window |
| How many stages stand side by side | As many as have the room to look right; the window decides about lines and the place of the dial | Fixed breakpoints: they fit one number of characters only |
| The last picture of a pool, the emblem, the names, the room of the stages | Sizes known before (`roomBefore`, `roomsBefore`, `--last`, `--headline`) | Measure first and set then: laid out twice, in the one frame there is |
| How sure the chance is | "How sure?" beside it, "29 pulls make it certain" below | A number alone, which says more than the saved pulls prove |
| Press on the stage beside | Only its name gives way | The button itself: its click area shrinks with it, and the click is lost. The check was seen to fail that way |

## Motion

### review-animations: findings

All were found on this page and are settled, except the last row.

| Before | After | Why |
| :--- | :--- | :--- |
| `Figures.svelte` `.waiting`: `appear var(--calm) 800ms` (default `ease`) | `var(--ease-out)` | What enters comes quickly; the built-in curve is weak |
| `ItemIcon.svelte`: `opacity var(--quick)` both ways | Only for a picture that comes, with `var(--ease-out)` | An icon that was no longer wanted faded for 150 ms with nothing in it |
| `Art.svelte`: a picture that began anew with the built-in `ease-out` | `cubic-bezier(0.16, 1, 0.3, 1)`, the token | Two curves for the same movement |
| `leave.ts`: the emblem came evenly | Comes along the token, leaves linear | Together they cover the place all the time |
| `Dial.svelte`: 700 ms for every change, also for a key | 700 for news, 300 for another pool, 0 for a key | Pools are changed many times a day; a key answers at once |
| `Overview.svelte`: the lean as a CSS variable on the stage | `translate` on each figure | Every move of the pointer restyled the whole stage |
| `Numbers.svelte` and the pictures changed after a key with a fade | At once (`answersKey`) | A key moves nothing |
| `PoolTab.svelte`, `PoolStage.svelte`: no answer to a press | `scale(0.97)`, 150 ms, `var(--ease-out)` | Whatever can be pressed gives way |
| `Button.svelte:42`: `opacity var(--quick)` | `var(--ease-out)` | Foundation, not mine. Default curve on the lift under the pointer |

**Feel-breaking:** none left. **Missed simplifications:** none; what does not help was taken out (the fade after a key, the fade of an empty icon). **Performance:** `opacity`, `transform` and `translate` only, except the dial (below). **Interruptibility:** transitions, a reversible Svelte transition and WAAPI from the strength something has now; keyframes only for the place that waits and the skeleton, which come once.
**Origin and cohesion:** two things break a rule of the skill, on purpose. *Pictures come as a pure fade, without a small scale:* a person changes in the place of another one, and a figure that grows does not stand on the ground. *The dial takes 700 ms for news:* it counts the new pulls; the number itself is there at once and nobody waits for it. No stagger either: pools are changed tens of times a day.
**Accessibility:** hover only with a real pointer. With "Show animations" off everything is there at once.

**Approve** for the page.

### interrupt-ui, with a real pointer

Every frame was recorded: the strength of each picture where it stands, how much of each place is covered, the ticks of the dial. Taken at 1440 by 900 (Genshin, Zenless), 2560 by 1080 (Star Rail) and 1080 by 1920 (Genshin), on `ba17f17`: the largest step down of a picture in one frame is 0.08 (0.15 where a frame took twice as long), the largest up 0.43, which is the first frame of the curve; the dial changes by at most 6 ticks. (open: not run again on the last commit)

| Where | Interrupted by | What happened | Fix |
| :--- | :--- | :--- | :--- |
| Pictures of a stage | Another pool before they had come | They flew to the new places with it, up to 224 px | They are left behind as copies (`leave.ts`) |
| A picture that leaves | Wanted again at 30 % and 70 % | It was gone at once and faded in from nothing | It stays in the page while it leaves and turns round (`Art.svelte`, `leaving`) |
| The emblem | The same | Began from nothing | A transition that can be reversed (`leave.ts`, `melt`) |
| The dial | Another pool while it runs | Goes on from where it is | None needed |
| A press on the stage beside | Let go in a corner of it | With the button scaled the click was lost | Only the name gives way (`PoolStage.svelte`) |

Tried, and nothing broke: one change; back at 30 % and at 70 %; a third pool before the second had settled; five changes in a second, and five faster; the stage beside and back; another game and back; three games in half a second. It always ends on the last click, nothing is left behind, no click is lost, and nothing has to be waited for. Needs a real device: a touch screen, and WebKitGTK.

### animation-performance

| Element | Driver | Properties | Plays during |
| :--- | :--- | :--- | :--- |
| Pictures that come | CSS transition with `@starting-style` | `opacity`, 200 ms | Change of pool |
| Pictures left behind | WAAPI | `opacity`, 200 ms | Change of pool |
| Emblem | Svelte transition (WAAPI) | `opacity`, 200 ms | Change of pool |
| Dial | `requestAnimationFrame` (`Tween`) | `d` of seven SVG paths, 300 or 700 ms | Change of pool, after a refresh |
| Lean | `requestAnimationFrame` (`Spring`) | `translate` of each figure | Move of the mouse |
| Press | CSS transition | `transform`, 150 ms | Press |
| The place that waits, the skeleton | CSS keyframes, once | `opacity` | Loading |
| Mark of the chosen tab | CSS transition (foundation) | `transform` | Change of pool |

Findings, by cost:

- **Lean**, `lib/motion/lean.svelte.ts`. Cause: an inherited CSS variable. Before: 3.20, 2.31 and 2.28 ms of styles for each move of the pointer in the three games. After: 0.10, 0.11 and 0.24 ms. Verified: measured, and a check counts the elements.
- **Dial**, `Dial.svelte`. It repaints in every frame and runs in script: no property of the compositor can make one tick after the other light up. 90 ticks were elements of their own; they are seven paths now, and their shapes are kept. Verified: each frame after a change takes 0.7 to 0.8 ms in the middle and 2.0 at worst, of the 6.9 that 144 Hz leaves. No frame of 440 was over that.
- **`will-change: opacity` on the pictures stays.** The skill adds it only after a measurement: without it the first frame of a change of game was late in 39 of 54 changes and of a change of pool in 9 of 24; with it 13 and 2.
- **Curves of the melt**, `Art.svelte`. Cause: thousands of letters of text in a style, read for each picture. Files now. Style work for a change 2.0 to 2.4 ms before, 1.8 to 2.05 after.

**Cost of a change of pool**, production build, 1920 by 1080, real graphics card, ms on the main thread (middle, slowest twentieth), in a quiet moment of the PC:

| Build | The change itself | Each frame after it |
| :--- | :--- | :--- |
| `0c0d204`, before the copies | 7.2 to 7.5, about 10 to 12 | 0.7, 1.1 |
| `d327c0b`, with the copies | 8.4 to 9.1, 12 to 13 | 0.7, 1.2 |
| `022f624`, with the copies, curves as files | 7.8 to 7.9, about 10 to 12 | 0.8, 1.2, at worst 2.0 |

Recorded with the browser's own tracer on `022f624`: no dropped frame in 32 changes each at 1920 by 1080 and 2560 by 1080, before and after.

Measured once on `619a0bb` with a Rust build beside it: 13.1 in the middle. Settled since: at 185 Hz nothing stutters (the review, and the director).

**The late first frame of a change of game after a cold start.** It was always the first change to Star Rail, in 12 of 12 starts. Not fonts (20 ms with, 19 without), not a shader, not decoding. When the old page is taken away while the focus is still on one of its tabs, the browser lays out the old and the new page together in the middle of it: 366 boxes, 10 ms, and styles for 312 elements. That happens with `Ctrl+1` to `3` only; a click takes the focus to the rail first. Proof: with the key 45 ms (27 to 47), with the focus let go before 26, with a real mouse 24 (23 to 26). The cure belongs to the foundation (see below); a trial build with it had 25 ms with the key, 29 at worst in 8 starts.

## Layout shift

Slow 4G, no cache, sum of the shifts nobody asked for. Before, then after:

| | 1440 by 900 | 960 by 1008 |
| :--- | :--- | :--- |
| Genshin | 0.0077, 0.0003 | 0.0033, 0.0002 |
| Star Rail | 0.0125, 0.0006 | 0.0038, 0.0010 |
| Zenless | 0.0067, 0.0008 | 0.0024, 0.0004 |
| Without an account | 0.0028, 0.0001 | 0.0003, 0.0002 |
| Account without a pull | 0.0058, 0.0005 | 0.0010, 0.0009 |
| Change of pool | now 0.0003 | now 0.0002 |
| Change of game | 0.0198, 0.0005 | 0.0067, 0.0008 |
| A banner ends | 0.0221, 0.0042 | now 0.0069 |
| After a refresh (foundation) | 0.0416, 0.0342 | now 0.0512 |

The second number is from `619a0bb`.

| # | Severity | Where | What moved | Cause | Fix |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | Mis-tap | The strip | Pools beside the first one, when the answers came | Tabs as wide as their content | They share the strip evenly from the start (`Overview.svelte`, `.strip`) |
| 2 | Jump | Dial and field, on every change of pool | Up to a line | Sentences that are not there in every pool | Their height is kept (`Numbers.svelte`, `--headline`, `--last`) |
| 3 | Jump | Names under the art | One line | Measured first, broken into lines after that | The widths of the last time are remembered (`Figures.svelte`, `roomsBefore`) |
| 4 | Jump | The page tabs | A few px, once | The font arrives | Foundation, in `polish-ui.md` |
| 5 | Jump | The whole page after a refresh | 56 px | A message pushes it | Foundation, in `polish-ui.md` |

There are no videos: they need ffmpeg, which the owner questioned, so it was taken out. The numbers come from the same script before and after.

## Contrast, contrast themes, windows

Measured in the running page on the real graphics card, against the backdrop itself at its brightest, with the real pictures, every pool:

| Window | Texts | Under their limit | Lowest small, large, frame of a field |
| :--- | :--- | :--- | :--- |
| 1920 by 1080, 4 moments, `619a0bb` | 1,072 | 0 | 4.7, 5.8, 5.0 |
| 960 by 504, 4 moments, `619a0bb` | 890 | 0 | 4.7, 7.4, 5.0 |
| 2560 by 1080, 4 moments, `58f0487` | 1,308 | 0 | 4.7, 5.7, 5.0 |
| 640 by 480, 4 moments, `58f0487` | 776 | 0 | 4.7, 7.1, 5.0 |

Contrast themes of Windows on `58f0487`, emulated in Edge, all three games, dark and light, at 1920 by 1080 and 960 by 504: the dial can be read, its ticks keep their colours and its number has a surface. "Guaranteed" loses its gold and keeps its word. Star Rail's mark of the chosen tab is missing (foundation, in `polish-ui.md`).

Sweep of all windows on `619a0bb`: 238 pictures, 17 windows from 640 by 480 to 5120 by 1440 with 1080 by 1920, 1440 by 2560 and 2160 by 3840 among them, three games, dark and light, characters and weapons, and Zenless with six pools. The check for overflow and cut names found nothing. I looked at the sheets: `e2e/out/w1.png`, `w2.png`, `w3.png` in the worktree.

## Failing first, then right

| Check | What it said without the thing | With it |
| :--- | :--- | :--- |
| A pool and the stage beside give way under the mouse | `the stage is at 1.000`; with the button itself scaled: `Exclusive` instead of `W-Engine`, the click is lost | ok |
| Every pool of Star Rail fits every window | `1366x768 ... hangs 162 px under the top and 0 px over the bottom` | ok |
| Every pool of Zenless fits every window | `3840x1600 ... 0.50 of the stage is empty` | ok |
| All pools show who is on or none does, at 49 widths, five set-ups | `room for 2 of 2, shown by 0` from 736 to 1096 wide in Zenless, and `1280x720: 1 of 2 pools show who is on` | ok |
| No painted frame shows it in some pools only | With the answer 30 ms late: 3 of 8 | 0 |
| Many pools never push the stage out of the window | `1024x504: 2 rows, 9 px over`; then `in part: Not known yet` | ok |
| What stands on a stage, unit | 3 of 21 failed (`framed`, `print`, their width) | 21 of 21 |
| A painting waits for the curve it melts along | Failed with the curves as text, and as files without the waiting | ok |
| What moves fades, comes quickly and leaves evenly | Seven changes of a curve or a time, each noticed | ok |

## Mutations

Each rule is taken out of the source by itself, and the check that belongs to it has to fail. In the rules (unit tests): all caught. In the browser: 122 of 130 on `58f0487`. The other eight are closed; each check passes on the page and fails without its rule:

| Taken out | Why nobody noticed | Now |
| :--- | :--- | :--- |
| The middle for what is framed (`--high`, `align-content`) | The check measured boxes and not the frames in them | Caught: `2560x1440, pool 2: the names stand 175 px under "Upon the First Echo of "Aha""` |
| Its least height (`--art`) | The same | Caught: `640x480, pool 2: ... hangs 54 px under the top and 0 px over the bottom` |
| 400 ms of patience with the wrong picture | Whoever leaves stands beside the stage, and the check looked only inside it | Caught: `the weapons stood there for 957 ms` |
| Waiting until the next one has come | Nothing said that whoever leaves stays until then | Caught: `the weapons stood there for 156 ms` |
| The same count a second time is no news for the dial | The second answer has to come while the dial runs | Caught: 767 ms and not 567. The check counts frames instead of milliseconds, so a busy PC does not change it |
| `@starting-style` of a picture | `leaveBehind` measures, and that has the same effect on this page. Only the gallery uses `Art` without it today | Caught there: 5 pictures that did not fade |
| Six pools show who is on, all or none | No check | Caught. The check then failed on the page itself, see point 18, and the rule is another one now |
| Pictures of the last game are held on to | The page that was left stays alive for one change more, with its pictures | Caught: only what is held for itself counts |

The rules that came after that run (the faces, many pools) were taken out one by one as well: 13 of 13 caught, on `86d82d9`.

One entry of the full run was caught by a click that found no way: without `max-height` a card lies over the strip and takes the click. That is what the rule is for.

## Skills

Opened whole from `C:/Users/Pylxyr/.claude/skills/`, on 25 December unless it says otherwise.

| Skill | Last opened | What it changed |
| :--- | :--- | :--- |
| `tdd` | 26 December, 13:02 | Every change of behaviour of this run has its failing run above |
| `principle-prove-it-works` | 26 December, 13:02 | "Suspect the observation first": the light cones passed a check that measured boxes and not pictures. It measures pictures now |
| `principle-foundational-thinking` | 26 December, 13:06 | The number of faces was kept twice (`faces`, `banners`), who stands on a stage was worked out in three places, three tables had to agree. Each is there once now |
| `principle-experience-first` | 26 December, 13:06 | The empty halves over light cones and W-Engines; and what stays out: no stagger, no blur, no second number |
| `typescript-best-practices` (`references/patterns.md` at 22:52) | 26 December, 13:06 | No `as` and no `!` is left in the page's files. `Counted` and the props of `PoolStage` are unions: a stage that is chosen and aside at once does not compile (tried). `roomOf(cast, 50, true)` says `aside: true`. Names and rooms are one list. No brand for `pity` or ids: nothing mixes them up here |
| `emil-design-eng` | 22:51 | The press on a pool and on the stage beside |
| `animate` | 23:35 | The press: feedback, a CSS transition, the tokens there are |
| `review-animations`, with `STANDARDS.md` | 23:26 | The table above |
| `interrupt-ui` | 23:26 | The table above |
| `animation-performance` | 23:26 | The table above |
| `fix-layout-shift` | 23:26 | The table above |
| `ui-ux-pro-max` | not opened | Nothing: no question was open that the design does not settle |
| `hallmark` | not opened | Its audit is the reviewer's |

`typescript-best-practices` asks for `type-system-discipline` and `boundary-discipline`; neither is installed or on the list.

## What stays below the best, and why

| What | Reason |
| :--- | :--- |
| W-Engines and Bangboo have no large picture | The system does not allow it: neither host of the content policy has one. Larger ones lie in a private repository of one person without a licence, so I did not use them |
| Above about 125 Hz the change of a pool itself takes two frames (7.8 ms in the middle, 10 to 12 for the slowest twentieth) | It is the work of building the other pool once, in the moment of the click, when nothing else moves yet. Every frame after it has room at 144 Hz. The reviewer saw nothing stutter at 185 |
| The first visit downloads 9 to 33 MB for each game | It buys that no pool makes anybody wait. The hosts let the browser keep a picture for 180 days |
| Fades with the system's "reduce motion" | The design wants at most 150 ms there. The foundation knows only on or off; see "Needed from others" |

## Needed from others

**Foundation (`wt/ui`)**

1. `src/lib/motion/navigate.ts`, before `change()` in the callback of the view transition: `const at = document.activeElement; if (at instanceof HTMLElement && at.closest('#page')) at.blur();`, or hand the focus on there. It takes the late first frame away.
2. `library` and `catalog` could ask for `get_pity` and `get_banners` of the other games while the page rests. Today both are asked once the game is open, come one after the other and are drawn one after the other. From the second visit on nothing is late.
3. When "reduce motion" keeps fades: `melts()` in `lib/ui/leave.ts` is the one place that says how long mine take. It should give 150 there and 0 for "Show animations" off. It reads `--calm` once, so a token that changes while the app is open has to be read again there.
4. The mark of the chosen tab moves for a key as well. Star Rail's is a gradient, and so is `.cut::before`: both together cost about 230 ms on the first visit, for the program the graphics card builds. `Outline.svelte` cuts its ring that way too; `<Skeleton ring />` is there for it.
5. `rem.px` reads a computed style and makes the browser lay out the half-built page; `rememberScroll` does so on every change of game, 2 to 6 ms.
6. `Button.svelte:42`, the curve.

**States of the design that need other parts:** "Did you pull between …?" with "I made no pulls in that time" (core), the progress of a first refresh (foundation), "Wishtory did not find Genshin on this PC" (core), the cloud backup on Import and export (Settings).

## For the merge

- Changed beside the page: `Tabs.svelte` (`.rich`), `Skeleton.svelte` (`ring`), `Dial.svelte` (`saved`), `MiniDial.svelte`, `Guarantee.svelte`, `ItemIcon.svelte`, `hand-on.ts` (`answersKey`), `art.ts` and `data/icons.json`, `lib/ui/index.ts`, `lib/motion/index.ts`, `e2e/checks.mjs`, `e2e/harness.mjs`, `e2e/shell.mjs`, `package.json`, `src/README.md`.
- New signatures: `dialTicks(rates, pity, { fours, saved })`, `roomOf(cast, { height, aside })`, `heightOf(cast, { width, aside })`, `setNames(game, places, largest)`. `Cast` has no `faces` any more, and knows `framed` and `print`.
- `npm run icons:update` brings the names of new pictures; it wants to run with every release at least.

## Not tested

- The real app and WebView2; WebKitGTK; a screen reader (names and roles are checked); real contrast themes of Windows; a touch screen. All was measured in Edge on the mock, port 1483.
- "Target crashed" in older logs was my own time limit ending the browser. Edge stops drawing after a view transition with `--disable-frame-rate-limit`, on an empty page too, so no number comes from that switch.
- While I measured, the core builder compiled Rust on this PC. Frame times were taken only when `cargo` and `rustc` were idle.

## Am I satisfied

With what I see, yes: in every window and in all three games it looks like a page made for that game, and the two empty halves that bothered me most are gone. I looked at the pictures of `619a0bb` for that, also with six pools and between two banners, and at the places of the findings on the last commit. The review found six things I had not corrected, one of them on the first page a new user sees; they are corrected now.

## To decide

A picture of each W-Engine and Bangboo in full size would lift Zenless the most. The only source I know is that repository without a licence. Ask its owner, or leave it as it is.
