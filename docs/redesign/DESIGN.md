# Wishtory interface: design

How the window is built and why. The code is `src/app.css` (tokens and every shared style), `src/components/` and
`src/pages/`. The old Flutter-era notes that used to be here no longer described the app and were removed; the git history
has them.

## Job of the window

People open it to answer three questions about a game, in this order: *where is my pity on what is running now*, *how
long is left*, and *what did I get*. Everything else (accounts, import, settings) is a tool the first three depend on.

## Hierarchy

Every screen has three levels and no more.

1. **The art and the pity figure.** The framed 5★ panel and the gauge.
2. **Names, time left, the guarantee line.** Title, `N d H h left`, "Guaranteed featured" or the odds.
3. **Dates, currency to hard pity, 4★ rate-ups.** Small, muted, at the foot.

Each number appears once per region. The stat strip is the one place that repeats totals on purpose.

## Overview, top to bottom

| Region | Contents |
| :--- | :--- |
| Live | One **pool card** per running pool, in a grid of at least 400 px per card |
| Stat strip | Pulls, 5★, average pity, the selected pool's pity. Unchanged |
| Always open | The permanent pools as compact pool cards |
| Up next | Announced banners, at most three text rows: date, label, names |
| Detail | Statistics and the 5★ list of the selected pool, with "Show all" |

There is one card per pool (not one per featured character), and all three games use the same component.

## Component: pool card (`PoolCard.svelte`)

A button (`aria-pressed` marks the pool shown in the detail panel).

| Part | Notes |
| :--- | :--- |
| Frame | Up to three slices of the featured art. Only on live cards |
| Info | Kind (hidden when it would repeat the title), title, caption |
| Read | `Gauge`, then the guarantee or odds line and the distance to soft pity |
| Foot (live) | Time left, a bar that scales with `transform`, 4★ portrait chips (at most five), currency to hard pity |
| Foot (always open) | Pulls and 5★ count, currency to hard pity |

States: rest, hover (lift by 3 px), selected (2 px inset outline in the accent), focus (the global ring),
empty ("No pulls yet"). A Zenless pool with no listed 4★ says "A-rank: your pick".

## Component: gauge (`Gauge.svelte`)

A radial SVG of 270° of arc. The track is neutral, the soft-pity zone is marked in the gold at 40 % opacity, and the value
arc turns gold once soft pity is reached. The figure is mono, tabular, 28–34 px on live cards. It counts up from its
previous value, and not while a refresh is streaming in.

## Per-game materials

One texture and at most one moving decoration per card, always at the edges.

| Game | Display face | Material |
| :--- | :--- | :--- |
| Genshin Impact | Serif (Palatino, Book Antiqua, Georgia) | Gold filigree corners on live cards, a warm glow, sparkles on the canvas |
| Honkai: Star Rail | Bahnschrift, tracked | A star chart on live cards, a light sweep on hover, bevelled frame, a star field |
| Zenless Zone Zero | Bahnschrift condensed italic | Halftone in the corner, offset sticker shadow on the wrapper, a rolling scan band |

Fonts are system fonts, because the content security policy blocks CDNs.

## Tokens

Colour roles are CSS variables set per theme and per game: `--bg`, `--panel`, `--panel2`, `--panel3`, `--line`, `--line2`,
`--text`, `--muted`, `--faint`, `--accent`, `--accent-ink`, `--gold`, `--purple`, `--ok`, `--err`. A card uses one accent.
Spacing is an 8 px grid with a 4 px step for micro gaps: 20 px inside a card, 24 px between cards and sections.
Weights are 400, 500, 600 and 700 only. Body text is 13 px or more, labels 11 px or more.

## Motion

- Only `transform` and `opacity` animate. The e2e suite reads every `@keyframes` and fail on `filter`,
  `box-shadow`, `width`, `height`, `top`, `left`, margins, padding or `background-position`.
- Durations are 200 or 300 ms. A game switch enters in at most 300 ms and never shows the old game's words: the page is
  re-keyed on the switch and the cached pity of the new game is shown at once.
- The particles are drawn on one `<canvas>` with one animation loop, at a device pixel ratio of at most 2. The loop stops
  when the window is hidden, when animations are off in Settings and under `prefers-reduced-motion`; the canvas then holds
  a single still frame.
- Meaning is never carried by motion alone: live pools say "left", the gauge has a number, soft pity is stated in words.

## Accessibility

- Text is at least 4.5:1 against its surface in the dark and light themes; muted text is checked in both.
- Keyboard: the rail, tabs, cards, History controls and dialogs are reachable and show a focus ring. On a surface that is
  filled with the accent (primary button, selected tab, active rail item) the ring takes the ink colour.
- Below 1100 px the rail shrinks to icons; the cards reflow to one column.
- Pool cards expose their state (`aria-pressed`), the gauge exposes its value as text, decorative SVG is `aria-hidden`.

## History

One toolbar row: rank tabs, a banner selector, search, group by day, Copy CSV. The table has fixed column widths so the time
is never clipped at 1024 px. Copied CSV neutralises cells that begin with `=`, `+`, `-` or `@`.

## Removed on purpose

The Star Rail train route and stations, the Zenless channel rows, the per-game live heroes and the ring component. They showed
the same data three times in three different shapes.

## Checking a change

`npm run check`, `npm run web:test`, `npm run build`, then `node e2e/smoke.mjs` (needs a Chromium; set `PW_CHROMIUM` to an
installed one) and `node e2e/shots.mjs` for screenshots in `e2e/out/`. Look at each game in both themes at 1024×700,
1360×900 and 1920×1080, with animations on and off, and blur the screenshot: the card art and the gauge must still be the first
things you see.
