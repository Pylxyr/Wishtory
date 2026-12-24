# Live backdrop (`src/lib/scene/`)

Branch `wt/scene`, last commit `d25ffce`, not pushed. All changes are inside `src/lib/scene/`.

**Status: all 26 review findings are handled in code.** None was turned down. The table is in the next section. What you should know first:

- **Still only a software renderer.** No real graphics chip and no WebView2 were available. Use the times to compare, not as absolute values.
- **Dark Genshin still costs more than the prototype when everything is redrawn** (16.5 ms against 13.4). Finding 8 took full redraws out of normal use; there it is level (13.6).
- **One plain picture remains in one rare case.** On the page path (WebKitGTK), the browser empties the canvas one picture before it reports a lost context. That picture shows the theme's base colour. The worker path has none.
- **On a computer without WebGL, opening a game blocks the page for 0.1 to 0.35 s** on this machine while the still picture is painted.
- **Text colours not in the `ink` list are not protected.** The app passes quiet text and gold. Its theme file already says that accent and purple may not stand on the bare scene.

## The 26 findings

Measured on `d25ffce` unless a row says otherwise. "Test" is a unit test in `src/lib/scene/`. Pictures are in `reports/scene/`.

| # | What I did | Check | Result |
| ---: | :--- | :--- | :--- |
| 1 | `ink` takes a list and is required. The strictest colour sets the limit. The demo's light gold is the app's new `#6f4900` | Quiet text and gold against every pixel of 2,430 pictures | Lowest 4.55:1 (was 3.49 for gold). See "Contrast" |
| 2 | The still picture stays under the canvas until the canvas has faded in. "Drawn" is reported two pictures after the first draw. The first live picture is the same moment as the still one | Every picture of the start compared with the one before, 12 cases (both paths, three games, two modes), 98 to 259 pictures each. Same after a lost context | Never plain, never dips. Biggest step between two pictures 0.4 to 3.5 of 255. Lost context: worker 5.9, page one base-coloured picture (14.2). `start-*.png` |
| 3 | Everything small is sized in units of 1/16 of the root font size. The soft layer is limited by area. The grid has more columns on wide windows. The arms reach further on wide windows | 18 pictures at 1280x720, 3840x2160 and 5120x1440, and 24 at 640x480, 960x1008, 1080x1920 and 3440x1440 | Dots 6 px at 1080p and 10 px at 4K. Arms unbroken at 5120x1440, and the left side is filled in light mode. Lowest contrast 4.58 |
| 4 | The heart keeps a clean tint of the art's own colour until 0.55, then goes through rose to amber | By eye at pity 0, 0.25, 0.5, 0.75 and 1 | Blue at 0.5, no grey. `pity.png`, row 3 |
| 5 | Errors in a frame are caught. The scene stops and reports `failed`, and the still picture of the right game takes over. The next game is tried anew | Shader refused by force on the page path. Test | Right game shown, 0 errors thrown (was 287), next game live |
| 6 | Step and cap are multiplied. Above 4 million pixels it starts one step lower. Step and waiting time are both remembered across starts | Pixel count of each step. Tests | See "Quality steps". 4K now goes 4.06, 2.99, 1.33, 0.75 (was 4.10, 4.10, 3.19, 2.07) |
| 7 | A resolution listener measures again when only the density changes | Real WebKitGTK 2.52.6, scale 1 to 2 and back without resizing | Canvas 500x320 to 1000x640, no resize event. Chromium cannot simulate this |
| 8 | The lean towards the pointer no longer counts as movement | Share of full redraws at rest and with the mouse moving, both paths. Test | 0.50 and 0.50 (was 0.90 to 1.00 with the mouse) |
| 9 | The count of failures starts over once a scene has run for a minute, and when a game is opened | Four losses in a row by force. Tests, with days simulated | Gives up after the fourth, live again on the next game |
| 10 | Genshin: gold rises at the horizon as a dawn. Zenless: gold has its own rings and pushes the other inks aside. Star Rail: the arms turn gold from the heart outwards. Night gold is amber, since a gold this dark reads as olive | By eye with 0 and 1 side by side. Tests: "turns to gold as pity nears" and "gold at night is amber, never olive" | Seen at a glance in all three games. The olive test failed on the old Star Rail heart (0.59) and passes now (limit 0.55). `pity-0-and-1-*.png` |
| 11 | No ring. At night the glow is a short ember that goes out with the sparks | By eye at 0.08, 0.25, 0.5 and 0.9 s | No brown band. `burst.png` |
| 12 | Turning motion off ends the change, pulse, burst, meteors and star pictures at once | Turned off in the middle of a change, both paths. Tests | New game shown, 0 pixels change afterwards, 0 draws |
| 13 | `prefers-reduced-motion` is read inside too | System asks for it, app passes nothing | Still, 0 difference. Moves again when the wish is withdrawn |
| 14 | The size is stored and drawn once in the next picture | Drag through 59 sizes, both paths. Test | At most one draw per size (was 117 for 59) |
| 15 | The picture that stays is drawn at full size once | Test "keeps a sharp picture". Pixel count | Same size as step 0, for example 2.07 million at 1080p |
| 16 | Canvas sizes are chosen so that a dot is a whole number of canvas pixels at every step | Dot size on screen at every step, five window sizes. Test | Constant: 6, 6, 7, 10 and 7 px |
| 17 | Still pictures use the live scene's own formulas, stars and ridges, painted without WebGL | Beside the first live picture. Contrast of 486 still pictures | Hard to tell apart, `still-beside-live.png`. Lowest 4.55 |
| 18 | No blur filter. The soft layer is a small bitmap of at most 30,000 points | Longest block of the page without WebGL at 3840x2160, two openings | Star Rail 0.15 and 0.27 s (was 1.0), Genshin 0.20 and 0.28, Zenless 0.14 and 0.17 |
| 19 | The clock starts over with a change of game after an hour, or by itself under a slow fade after half a day | Tests: nothing under way is lost | Pass. Not watched for days |
| 20 | Only `#rrggbb` is read, and the property says so. Anything else falls back to the mode's own colours | Types and code | `css-color.ts` is gone |
| 21 | The still picture is only painted while it is on show | Code | Not painted while the scene is live |
| 22 | Tests for engine, director and keeper with a fake renderer, for the quality steps at 4K, and for the still pictures | `npx vitest run src/lib/scene` | 89 pass (was 50). Findings 2, 5, 6, 8, 9, 10, 12, 14, 15, 16, 19, 24 and 26 are covered |
| 23 | The warp jump has three times as many streaks as quiet flight, longer, thicker and in both colours, and more on wide windows | By eye | `pulse.png`, rows 3 and 4 |
| 24 | 30 pictures a second without focus, none when hidden | Counted on both paths. Test | 60, 30, 60. WebView2 not tested |
| 25 | The rings are uneven in distance, width and strength, fade inwards, and the printed strips cut them off | By eye | One or two show at low pity, three at pity 1. I read a printed sun there, not a sign, but this is taste: please look at `pity-0-and-1-zenless.png` |
| 26 | The pulse waits for the new game's programs | Test "starts the pulse with the new game, not on the old one" | Pass |

Two faults that the review did not list turned up on the way and are fixed: stars showed through the planet and the mountains, and clouds had upright edges.

## How to use it

```svelte
import { Backdrop, scene, measureArt } from '$lib/scene';

<Backdrop {game} bg={theme.bg} accent={theme.accent} ink={[theme.muted, theme.gold]} day={light} {hues} {heat} {dim} motion={animations} />
```

| Export | What to know |
| :--- | :--- |
| `Backdrop` | Fixed, fills the window, `z-index: -1`, ignores the pointer. Nothing between it and `body` may have an opaque background. `heat` and `dim` are 0 to 1 |
| `ink` | Required. Every text colour that may stand on the scene without a panel. A fainter colour in the list makes the scene quieter |
| `bg`, `accent`, `ink` | `#rrggbb` only |
| `motion` | False gives a still picture. So does the system's wish for reduced motion, whatever you pass |
| `scene.pulse()` | Call when a game is opened. 0.9 s |
| `scene.burst(x, y)` | Window coordinates as in a pointer event. 1.6 s. Does nothing with motion off, like `pulse` |
| `measureArt(url)` | `{ hues, box, kind }` or null. `box` in shares of the picture, `kind` is `painting` or `cutout`. Safe to call often |

Storage keys: `wishtory.scene.level` (quality step and waiting time) and `wishtory.art.v1` (up to 400 measured pictures).

**When you change a shader, change `still-fields.ts` too.** It holds the same formulas for the still pictures.

## Frame cost

1360x900, software renderer, prototype and scene in turns in one browser. Median over 5 rounds of the mean of 40 pictures, in ms.

| | Prototype | Scene, running | Scene, everything redrawn |
| :--- | ---: | ---: | ---: |
| Genshin dark | 13.4 | 13.6 | **16.5** |
| Genshin light | 15.3 | 13.4 | 15.5 |
| Star Rail dark | 34.3 | 16.5 | 20.2 |
| Star Rail light | 33.5 | 16.3 | 19.2 |
| Zenless dark | 19.5 | 13.1 | 14.8 |
| Zenless light | 19.9 | 14.2 | 15.3 |

Everything is redrawn only during a change of game, `pulse`, `burst` and at 30 pictures a second.

## Quality steps

Millions of pixels drawn. Steps 4 and 5 keep the size of step 3 and halve the sprites, then the frame rate. After step 5 comes a sharp still picture.

| Window | 0 | 1 | 2 | 3 to 5 | Still | Dot on screen |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1280x720 | 0.92 | 0.64 | 0.41 | 0.23 | 0.92 | 6 px |
| 1920x1080 | 2.07 | 1.44 | 0.92 | 0.52 | 2.07 | 6 px |
| 2560x1440 | 3.69 | 2.71 | 1.20 | 0.68 | 3.69 | 7 px |
| 3840x2160 | 4.06 | 2.99 | 1.33 | 0.75 | 4.06 | 10 px |
| 5120x1440 | 3.76 | 2.41 | 1.35 | 0.60 | 3.76 | 7 px |

3840x2160 and 5120x1440 start at step 1 on a new computer. In WebKitGTK here, where the processor does all the drawing, the scene ends on the still picture with retries at growing intervals. I kept that: a still picture is better than stutter.

## Contrast

Quiet text and gold against every pixel, with nine sets of colours (real art, none, red, yellow, white, blue, green, black, magenta with cyan), pity 0, 0.5 and 1, at rest and during `pulse`. The target is 4.5.

| | Live scene, 2,430 pictures | Still picture, 486 pictures |
| :--- | ---: | ---: |
| Genshin dark | 4.75 | 4.83 |
| Genshin light | 5.52 | 5.40 |
| Star Rail dark | 4.71 | 4.71 |
| Star Rail light | 4.76 | 5.06 |
| Zenless dark | 4.70 | 4.69 |
| Zenless light | **4.55** | **4.55** |

**Exception, on purpose:** the sparks of `burst` are bright gold. At most 1.33% of the window is under 4.5 at any moment, for up to 1.6 s.

## Flashes

Share of the worst 341x256 px field in the busiest second. WCAG 2.3.1 fails when more than three flashes a second cover over 25% of it. A control that alternates day and night scores 100%, so the meter works.

| Share with at least | 2 flashes | 3 | 4 |
| :--- | ---: | ---: | ---: |
| `pulse` | 4% | 0% | 0% |
| `burst` | 6% | 0% | 0% |
| Both at once | 6% | 0% | 0% |
| Both at once, saturated red, pure red colours | 51% | 18% | 3% |

## Other checks

| Check | Result |
| :--- | :--- |
| `svelte-check` | 0 errors, 0 warnings |
| 31 game changes in 1.5 s, both paths | One canvas, right game |
| No WebGL | Still picture in all six cases, `still-without-webgl.png` |
| Production build with the app's exact content policy | Runs in Chromium and WebKitGTK. Both workers load, art is measured over the real network, broken or foreign addresses give null in under 0.25 s |
| Halftone at scales 1, 1.25, 1.5 and 2 | Even dots, by eye |

**Not tested:** a real graphics chip, WebView2, real displays faster than 60 Hz, hours or days of real running, a real move between two screens.

## Anti-slop review of my own pictures

| Changed | Kept on purpose |
| :--- | :--- |
| Flat gold became light with a middle, embers and dark between | The endless motion: the profile allows exactly this one living layer |
| Red patch and ember ball in Genshin, grey and olive hearts in Star Rail are gone | Art colours over large areas: on the Overview the art's light is the content. Use `dim` on pages of text |
| Zenless is never an empty page at any moment of its loop | Durations over 300 ms (about 1 s for colours, 0.7 s for the canvas), all within this one layer |

A search finds no `backdrop-filter`, blur, `conic-gradient`, glow, `@keyframes` or rounded boxes.

## What you need to do

- **`vitest` must be in `package.json`**, or `svelte-check` does not find what the tests import. I installed 5.1.2 without saving it.
- **`art://` pictures** need `Access-Control-Allow-Origin` and an entry in `img-src`.
- `demo/` holds a development page and a measuring page. Nothing in the app imports them.

## Pictures

In `docs/handoff/reports/scene/`, all taken on `d25ffce`:

- `<game>-<dark|light>-<1280x720|3840x2160|5120x1440>.png`: pity 0.35
- `all-<640x480|960x1008|1080x1920|3440x1440>.png`: the three games in both modes at small, snapped, tall and wide sizes
- `pity.png` and `pity-0-and-1-<game>.png`
- `start-star_rail-dark.png` and `start-genshin-light.png`: the start in order, with times
- `pulse.png`, `burst.png`, `still-beside-live.png`, `still-without-webgl.png`
- `page-<game>-<mode>.png`: with art and text, and `webkitgtk-<game>.png`
