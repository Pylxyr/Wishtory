# Wishtory rework: design

Date: 2026-12-22. Based on `docs/review/2026-12-22-full-review.md` (finding numbers such as D1 or F3 refer to it).

## Intent

People open Wishtory to see where their pity stands on what is running now, how long is left, and what they got. The
owner asked for a thorough review and then free rein to rebuild: a better, faster, better-looking app, no stutter,
rich continuous animation welcome.

**Goals.** Numbers that are right for every account and language. An interface that is worth opening for its own sake. No
visible stutter with 50,000 pulls. New answers people ask a tracker for: luck, 50/50 record, planning. Code that is split by
responsibility and tested where mistakes hurt.

**Non-goals.** Ads, accounts, a server, telemetry, a mobile app, new games, a version bump or a release.

**Anti-goals.** Losing or silently changing anyone's saved history. Text that is hard to read over pretty backgrounds.
Motion that delays the answer.

## Approaches considered

| Approach | Trade-off | Verdict |
| :--- | :--- | :--- |
| Patch the findings in place | Least risk; keeps name-based identity, the god-object state and the global one-line stylesheet that caused most findings | No |
| Start from scratch in another stack | Throws away tested merge, signing, backup and discovery code for no user benefit | No |
| Keep Tauri, Svelte and the trusted core parts; rebuild pull identity and storage, the type boundary, the state layer and the whole look | More work than patching; every deep problem goes away and what works stays | **Chosen** |

## Architecture

```
crates/wishtory-core     domain, storage, network, analysis; serialisable types; no Tauri
src-tauri                window, commands, art cache; thin
src/lib/backend          typed client, generated types, the browser mock
src/lib/domain           pure functions, unit tested (time, live banners, search, csv, art addresses)
src/lib/state            small stores: session, library, catalog, refresh, prefs, toasts, clock
src/lib/scene            the live backdrop (WebGL2), its frame governor, its shaders
src/lib/ui               primitives: buttons, tabs, menu, dialog, dial, art, virtual list, charts
src/features/<page>      overview, history, insights, collection, transfer, accounts, settings, about
```

`wishtory-api` disappears: it was a hand-copied second set of types. The Rust types serialise directly and `ts-rs` writes
`src/lib/backend/types.gen.ts`; CI fails when the two disagree. That file is the contract; both sides are built against it.

### Pull identity and storage

- Every pull is resolved to a catalog item id when it is saved (id, then English name, then alias). The history request
  always asks for English, so a name can always be resolved. Outcome, icons, export and matching use the id.
- Each pull records its source: `official` (from the game's server) or `file`. Official data replaces file data for the same
  pull. Two official ids are never the same pull. Copies across sources match on item, pool, time and position within
  that second.
- Tables: accounts, items, pulls (integer keys), sync marks. A sync mark says "everything back to this id is saved" per
  account and wish type, is only written by a finished download, and is the only reason to stop a download early.
- Nothing derived is stored. One analysis pass per account builds pity, outcomes, banners and statistics; the result is
  cached in memory by the account's revision, which every write raises.
- The app copies the database before a schema upgrade, a clear, an account delete and a restore, keeps the newest five
  copies, and Settings can restore one. A database from a newer version is refused with a clear message.
- The upgrade fills missing item ids from the catalog. It drops a row in one case only: a pull saved twice, once from a Paimon.moe file and
  once from the game, with the same second, pool and item. The app says how many on screen, and the untouched original stays in a safety copy
  that the limit of five never removes. Anything less certain is kept.

### Odds

`rates` per pool is the published base rate plus the measured soft-pity ramp. A test checks that each curve reproduces the
published consolidated rate. Luck is the exact distribution of the number of 5★ in the same number of pulls. The planner is
an exact calculation, not a simulation. The interface calls these "by the published rates", and says the soft-pity ramp is
measured by players.

## What a player wants to see

The owner asked for this (2026-12-23), and it goes before looks. Checked against what the best known trackers show and what people write about them.
Reddit could not be read, and few reviews say anything useful, so points 4 and 5 are partly judgement.

| What they ask when they open it | Evidence | Where it is answered |
| :--- | :--- | :--- |
| 1. How far am I, in every pool? | paimon.moe and StarDB both open with every pool at once, each as pity of 90 or 80 | The pool strip, always in view |
| 2. Is my next 5★ guaranteed? | The most missed thing in app reviews: "they need to add a 50/50 counter so we can remember if we're guaranteed or not" | In the strip for every pool, and in the largest text beside the dial |
| 3. What is on now, and for how long? | Trackers place pity and banners side by side; the games' own pull screens do the same | The stage and the strip |
| 4. Can I get this one with what I saved? | There are many separate wish calculators and spreadsheets for just this | "With [62] pulls saved, 91% chance", on the stage; the number is remembered per account |
| 5. What did my last ones cost me, and did I win? | "Average pity, 50/50 luck, for the weapon banner separate"; reviewers ask when the last 50/50 was won or lost | The last five 5★ on the stage, with pity, gold when won |
| 6. Am I lucky? | paimon.moe ranks people by luck; StarDB shows the average | Insights, first screen |

**So: the Overview does not scroll.** A visit takes a minute, and comparing pools is the point, so nothing about the present may be below the edge of the
window. It works like the games' own pull screens, which players know: the banners along the edge, the chosen one filling the rest. Nothing is hidden by
choosing, because the strip shows every pool's pity, guarantee and what is running. Detail is one step away, never in the way.

**Where scrolling is right:** lists that are long by nature. History opens with 5★ and 4★ only, because 3★ are noise to nearly everyone; the day heading says how many
pulls there were, and one switch shows them all. Collection scrolls as a wall of faces. Insights answers luck and planning on its first screen, and the rest is
below for those who want it. What was spent is counted in pulls and currency, never in money, and never on the Overview.

**Never more than we know.** People spend money on these numbers. Where pulls are missing or the history starts in the middle, the app says that it does not know, and never shows a certainty.

**Their words:** pity, 50/50, guaranteed, soft pity, and each game's own names (Wish, Warp, Signal Search; Constellation, Eidolon, Mindscape).
**Screenshots:** people share this page. The UID is not on it; the account's nickname is.

## Sizes

From 720p to 4K, fullscreen, windowed, snapped to a half or a quarter, any size by dragging, 21:9, 32:9 and portrait. In CSS pixels, so a 4K screen at 150% is 2560x1440.

- **Smallest window 640x480**, so that it can be snapped to half of a 1080p or a 720p screen. (It was 980x640, which made that impossible.)
- **Everything grows with the window.** The root size is `clamp(16px, 6.4px + min(0.5vw, 0.8889vh), 25.6px)`: 16 px up to 1080p, 19.2 at 1440p, 25.6 at 4K, and on ultrawide
  it follows the height. All sizes are in `rem`; art, dial and big numbers take their size from the space of the stage (container units).
- Layout asks the container how much room there is, in both directions, not the screen.
- **The Overview fits without scrolling from 960x504 up.** Low windows get a lower bar and strip and lose captions first. Below that the page scrolls.
- **Extra width is used, not left empty.** On 32:9, and for pools with one character on 21:9, the next pools' stages stand beside the chosen one. Lists keep a readable
  width and put their summary beside them.
- Checked at 640x480, 960x504, 960x1008, 1280x640, 1280x720, 1366x768, 1536x864, 1920x1080, 2560x1080, 2560x1440, 3440x1440, 3840x1600, 3840x2160, 5120x1440 and 1080x1920.

## Look

**One bold thing: the stage.** The chosen pool fills it. Its featured characters stand on it unboxed, large and
centred on their own figure, melting into a live backdrop lit in *their* colours. Beside them is the dial. Everything else is quiet.

**The dial.** One tick per pull of the pool. A tick's length is the real chance of a 5★ on that pull, so soft pity is not a
label but something you can see growing. Lit ticks are pulls spent; purple ticks are the 4★ you got on the way; the number
sits in the middle. It encodes only true data and it is the app's signature.

**The pool strip** stands above the stage and never leaves: a small dial with the pity, the pool's name, "Guaranteed" in gold or "50/50", small faces of what is
running, and the time left. It is a row of tabs with a fixed order, permanent pools included. The app opens on the pool looked at last, at first on the characters.

```
┌────┬──────────────────────────────────────────────────────────────┐
│ GI │ Genshin Impact  Overview History Insights Collection   Lumine ▾  Refresh │
│ SR │ (61) Character   (33) Weapon   (12) Chronicled   (45) Standard  │
│ ZZ │      Guaranteed       75/25         No banner now     Always open  │
│    │ ━━━━━━━━━━━━━━───────────────────────────────────────── │
│    │   [ art 1 ]      [ art 2 ]                    ' | | | '        │
│    │                                              -    61   -       │
│    │                                              -  of 90  -       │
│    │                                                ' | | '         │
│    │                                        Next 5★ is guaranteed   │
│    │                                            Soft pity in 13       │
│    │  Anastasya      Danica              With [62] saved, 91% chance  │
│ ⚙  │  13 d 11 h left  13 d 11 h left      last five: face 74, face 81 … │
└────┴──────────────────────────────────────────────────────────────┘
```

| | Genshin | Star Rail | Zenless |
| :--- | :--- | :--- | :--- |
| Display face | Philosopher | Josefin Sans | Dela Gothic One |
| Dark base / accent | `#0C1020` / `#E3CF9C` | `#0A0918` / `#8AD7FF` | `#121310` / `#D6F633` |
| Light base / accent | `#DFE8F4` / `#38568C` | `#E4E5F3` / `#4048C4` | `#E9EBE0` / `#4D6A00` |
| Corners | 18 px, soft | 4 px, one cut corner | 0 |
| Backdrop | night sky, aurora in the art's hues, twinkling stars, a rare meteor | slow galaxy, orbits, warp streaks, a planet's edge | halftone dots over drifting colour, scanlines |
| Dial ticks | round needles | bevelled bars | thick blocks |
| Entering the game | light blooms from the horizon | a short warp jump | a channel switch |

**Three worlds, not three colour themes.** Also on the pages without a stage each game has its own hand: its tile in the rail always in its own face, corner and colour; its own mark under the
chosen tab (Genshin a small four-point star, Star Rail a thin line with an end tick, Zenless a thick slab); Star Rail's cut corner on panels and buttons; stronger lines in Zenless; a size correction per
display face, so that they look equally large; and the game's own words: Wish, Warp, Signal Search; Constellation, Eidolon, Mindscape; Refinement, Superimposition, Overclock; 5★ and 4★, in Zenless S-Rank and A-Rank.

Body text is Onest everywhere, with tabular figures; no second monospace face. All fonts are bundled (SIL OFL).
Gold means 5★, purple 4★, in every game and theme. Sentence case everywhere: no all-caps labels, no eyebrow labels,
no middle dots between facts, no arrows on buttons. Pages other than Overview use calm, nearly opaque panels over the
same backdrop, dimmed.

The ten colour themes stay: a theme changes base and accent; "Follow the game" is the default for new installs.

## Motion

- The backdrop runs all the time on the GPU: in a worker where the browser allows it (Windows), on the main thread otherwise
  (Linux). A governor watches frame times and lowers resolution, then rate, then holds a still frame. It stops when the
  window is hidden. With pity it warms: the closer to soft pity, the more gold in the light.
- Everything else moves only `transform`, `opacity` or `clip-path`. No blur filters or `backdrop-filter` on moving things.
- Motion that answers a person: changing game or page (view transition, at most 300 ms), the dial filling to a new value, art
  leaning toward the pointer, a new 5★ revealed after a refresh.
- The reveal is the one big moment: after a refresh that added a 5★, its art arrives in a gold burst, with pity and result.
  One key, a click or Escape skips it.
- "Animations off" in Settings and the system's reduced-motion setting give a still backdrop and instant changes.
- Budget: no main-thread task over 50 ms while idle or switching pages; History scrolls 50,000 pulls at display rate.

## Pages

- **Overview**: pool strip, one stage, what comes next in one line. No scrolling.
- **History**: one virtual list, opening with 5★ and 4★. Filter by rank, pool and text (accents and case ignored), group by day, copy as CSV. Filters and
  scroll position survive leaving the page.
- **Insights**: luck per pool, where your 5★ landed against the expected curve, the 50/50 record, pulls and currency by month,
  and the planner: "I want 1 copy, I have N pulls: 64%", with the count for 50%, 90% and certain.
- **Collection**: every 5★ and 4★ you own, with copies.
- **Import and export**, **Accounts**, **Settings** (with safety copies, what each catalog update changed and which of your pulls it
  touches), **About** (with links that open and a way to get a new version).
- A refresh can be cancelled and shows which pool it is on.

## Accessibility

Text at least 4.5:1 against what is really behind it, measured in both modes with the backdrop at its brightest. Everything reachable
by keyboard with a visible focus ring; tabs use arrow keys; menus and dialogs return focus. The dial and charts have text
equivalents. Targets are 44 px for main controls, 36 px for secondary ones and at least 32 px in dense rows. Nothing is said by colour or motion alone.

## Constraints

- Windows (WebView2, evergreen) and Linux (WebKitGTK 2.52 or newer). On WebKitGTK 2.52 there is no `object-view-box`,
  no WebGL2 in workers, no scoped view transitions, no `closedby`, no `interpolate-size`.
- Window 640×480 at the smallest; the sizes in the section Sizes are all checked.
- The game is never written to. The history link never reaches a log, an error or the interface.
- The catalog feed format and the signing key stay compatible with released apps.
- The art hosts stay the two in use today.
