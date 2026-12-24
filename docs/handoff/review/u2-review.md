# U2 Live backdrop: review

Reviewed: `wt/scene` at `841fef5`, against the profile and the design **as they stand now**. Both changed during the review (new section Sizes, root size up to 25.6 px at 4K).

**Verdicts**

- **Does it meet the task? Not yet.** Everything asked for is there, and quick game changes and lost contexts work. Before it ships, fix findings 1 to 10. The builder's missed cost point needs no work of its own.
- **Is it free of slop? Nearly.** The scenes look made for these games up to about 1440p. At 4K and 32:9 the detail gets so small that Zenless turns into plain gradients (finding 3). The Genshin still picture is a stock landscape (17).

26 findings: 0 critical, 10 important, 16 minor.

## How it was checked

- Everything ran on a **software renderer**. No real graphics chip, no WebView2 and no second screen were available, so times are for comparing only.
- Pictures are in `u2-check/shots/`. Names starting `L-`/`LS-` are sizes at full quality, `S-` are sheets, `C-` are enlarged crops.
- Timing marks were added to a copy in `u2-check/app/src/lib/sceneI`. The worktree's source is unchanged. My unit test run did write 23 cache files and one results file into its git-ignored `node_modules`, through a link.
- Skills used: anti-slop, ux-audit, `ui-ux-behaves:review`, motion, reduced-motion, colour-palette, accessibility-review, design-critique. **Skipped**, because the scene has no text, controls or layout: copy-check, and the skills for forms, tables, tabs, dialogs, dates, labels, verbs, errors, empty states, keyboard, icon buttons, surfaces, viewports, spacing and typography. States such as 0 or 50,000 pulls do not reach this component.

## Important

**1. Gold, purple and accent text is not protected by the brightness limit.** Sure (measured).
- *Where:* `Backdrop.svelte:27` takes one `ink`; `App.svelte:38` on `wt/ui` passes `muted`. The new design puts "Guaranteed" in gold on the strip.
- *Noticed:* in light mode gold is fainter than muted, so it is hard to read where the scene is strong. Lowest contrast, and share of the picture under 4.5:1:

| | Gold | Purple | Accent |
| :--- | :--- | :--- | :--- |
| Zenless light | **3.49 (34%)** | 3.97 (23%) | 3.66 (30%) |
| Star Rail light | 3.64 (12%) | 4.14 (under 1%) | 4.39 (under 1%) |
| Genshin light | 4.24 (15%) | 4.81 | 5.22 |
| Zenless dark | 6.01 | 3.94 (27%) | 8.45 |
| Genshin dark | 5.81 | 3.81 (7%) | 6.54 |

- By calculation, gold falls to 3.5 to 3.8 at the limit in the light mode of all ten themes.
- *Fix:* let `ink` take a list and use the strictest one, and make it required. Or darken the light gold. Limiting the scene to the present light gold would make it much paler, so a darker gold is probably better.

**2. The start blinks.** Sure about the gap; its length on a real chip is unknown.
- *Where:* `Backdrop.svelte:155-157`. `transition:fade` is local, so it does not run when the outer `{#if}` removes the picture.
- *Noticed:* the still picture vanishes at once, the window is plain base colour, then the scene fades in. Filmed here, the plain part lasted about 1 s (`S-start-star_rail.png`). The same happens each time a lost context comes back.
- *Fix:* keep the still picture under the canvas until the canvas has finished fading in, then remove it. Send `drawn` one or two frames after the first draw. I tried `|global` alone: it is **not** enough, because the picture then also fades in at the start and the cover still dips.

**3. At 4K and ultrawide the detail does not grow with the window.** Sure.
- *Where:* sizes are fixed CSS pixels (`renderer.ts:372`, `sprites.ts`), the soft layer is at most 480 wide whatever the height (`renderer.ts:49`), and the grid is always 32x20 (`common.ts:41`).
- *Noticed:* the interface grows 1.6 times at 4K, but dots stay near 6 px, scan lines disappear, and stars, orbits and constellations are hairlines. From normal distance Zenless is a gradient with a beam across it (`LS-3840x2160.png`). At 5120x1440 the outer Star Rail arms break into separate dashes (`C-sr-5120.png`), and in light mode the left 40% is empty.
- *Fix:* multiply the pixel ratio used for small things by root size / 16. Limit the soft layer by area, not width. Give the grid more columns on wide windows. Let the arms reach further on 32:9.

**4. The heart of dark Star Rail is grey in its usual state.** Sure; taste, but plain to see.
- *Where:* `star_rail.ts:82-83`. The app maps all pity before soft pity to 0 to 0.5 (`scenery.svelte.ts:23`).
- *Noticed:* the brightest place of the picture is a grey smudge at 0.4 to 0.5 (`C-heart.png`; pixel 56, 59, 70 at 0.5).
- *Fix:* keep the blue heart up to about 0.6, then go to amber through rose instead of white.

**5. On the page path (WebKitGTK) a refused shader freezes the scene on the wrong game.** Sure (forced).
- *Where:* `engine.ts:152` and `165`. The next frame is booked before `prepare` can throw, and only calls are guarded in `host.ts`, not frames.
- *Noticed:* Zenless is open, a frozen Genshin stays behind it, and an error is thrown every frame (287 in four seconds). The worker path has an error handler that reports `failed`.
- *Fix:* catch errors in `onFrame`, stop, and tell `failed`.

**6. The quality ladder does not fit 4K.** Sure about the numbers; the chips are a simple model.
- *Where:* `renderer.ts:257` takes the smaller of step and cap, so steps 0 and 1 are the same picture.

| Millions of pixels at step | 0 | 1 | 2 | 3 and below |
| :--- | ---: | ---: | ---: | ---: |
| 1920x1080 | 2.07 | 1.33 | 0.80 | 0.52 |
| 3840x2160 | 4.10 | **4.10** | 3.19 | 2.07 |
| 5120x1440 | 4.10 | **4.10** | 2.83 | 1.84 |

- *Noticed:* the load is bounded (2698x1518 at 4K), but it always starts at the top. A weak chip stutters for about 2.5 s on its first run at 4K; a very weak one ends at 30 fps where fewer pixels could hold 60.
- Tries to climb come at 8 s and about 30 s **after every start**, because only the step is remembered, not the waiting time. Each failed one costs about 0.7 s of late pictures, which matters when visits last a minute.
- *Fix:* multiply step and cap, add a lower step or count steps in pixels, start one step down above about 4 million pixels, and remember the waiting time.

**7. In WebKitGTK a change of pixel density goes unnoticed.** Fairly sure (simulated).
- *Where:* `Backdrop.svelte:122-124`. WebKitGTK has no device-pixel box, and the plain box does not change when only the density does.
- *Noticed:* after moving to a denser screen the scene stays blurred until the window is resized.
- *Fix:* also listen to `matchMedia('(resolution: …dppx)')` and measure again.

**8. One mouse move causes four seconds of full redraws.** Sure (measured).
- *Where:* `director.ts:279` counts the lean towards the pointer as "lively".
- *Noticed:* the half-rate saving is gone whenever someone uses the app: 50% full redraws at rest, 90 to 100% for four seconds after one move. The report's list of when everything is redrawn leaves this out.
- *Fix:* do not count the lean, or only count it above a much larger distance.

**9. After the fourth lost context that is not given back, the scene is gone until a restart.** Sure (forced); how often it happens is unknown.
- *Where:* `Backdrop.svelte:88`. `rounds` is never set back.
- *Noticed:* an app left open for days, through sleep and driver updates, can end on the still picture.
- *Fix:* reset `rounds` once a scene has run for a minute.

**10. Pity hardly shows on dark Zenless, and looks like mud on dark Genshin.** Sure that it is weak; the wording is taste.
- *Where:* `zenless.ts:47`, `genshin.ts:104`; `S-heat.png`, rows 1 and 5.
- *Noticed:* "the closer to soft pity, the more gold" is a promise of the design. On Zenless 0 and 1 look almost the same, because dimmed yellow-green and dimmed gold are both olive. On Genshin the gold lies as a brown pool at the bottom edge.
- *Fix:* on Genshin let it rise at the horizon, as `pulse` does so well. On Zenless give gold its own shape, such as the rings, and leave more plain black around the ink.

## Minor

| # | Where | What a person would notice | Fix | Sure? |
| :--- | :--- | :--- | :--- | :--- |
| 11 | `common.ts:112`, `E-burst-genshin-d-0.4.png` | At night the burst's ring and glow are a brown band, like a coffee stain. The sparks are lovely | Drop the ring at night, or make it a thin bright line | Taste |
| 12 | `engine.ts:111-123` | Motion turned off in the middle of a game change keeps the old game's picture for good. Meteors and half-drawn constellations should freeze the same way (read, not run) | Clear fade, pulse, burst and rare events when motion goes off | Sure, rare |
| 13 | `Backdrop.svelte:29` | `motion` is on by default and reduced motion is not read. Forgetting it breaks the profile. The app does pass `motionOn()` | Also read `prefers-reduced-motion` inside; it can only make it safer | Sure |
| 14 | `engine.ts:60` | While dragging, each new size is drawn twice (117 draws for 59 sizes on the page path; WebKitGTK 27 for 14) | Store the size and draw once in the next frame | Sure |
| 15 | `engine.ts:103` | On a slow computer the held still picture stays at half resolution, so it is blurred | Draw it once at full size before resting | Sure |
| 16 | `renderer.ts:372` | The Zenless dots change size with each quality step (6.00, 6.25, 6.45, 6.00 px), so the pattern jumps | Choose steps that keep the dot size | Fairly |
| 17 | `still.ts`, `S-none-all.png` | Genshin's still picture is two blurred lights over smooth hills, a stock wallpaper. Dark Zenless is almost empty | Reuse the live ridge line and a few stars; stronger ink | Taste |
| 18 | `still.ts:52` | Without a graphics chip at 4K, a new still picture of Star Rail blocked frames for 1.0 s (Genshin and Zenless about 0.25 s) | No blur filter above 1440p, or a small bitmap | Sure here |
| 19 | `director.ts:295` | After about three days on screen movement gets uneven, after seven it moves about 15 times a second. 24 hours is fine | Wrap the clock now and then, during a game change | Sure, rare |
| 20 | `css-color.ts` | `bg="var(--bg)"` is accepted but goes stale when the theme changes. The app passes hex, so it is safe today | Accept hex only, or say so | From the code |
| 21 | `Backdrop.svelte:155` | Nothing visible. The still picture is worked out on every change even while the scene is live | Test `!live` first | From the code |
| 22 | tests | The 50 tests are good, but none covers `Engine`, `Director`, `host` or the component, where findings 2, 5, 8, 9 and 12 are | Test the engine with a fake renderer; add the 4K cap to the governor test | Sure |
| 23 | `sprites.ts:43-49` | The Star Rail "warp jump" is a few thin, dim lines, the weakest of the three entries | More and thicker streaks, scaled with the window | Taste |
| 24 | `Backdrop.svelte` | If the game covers the app, the scene may keep drawing on the same graphics chip the game needs | Check in WebView2; drop to 30 fps or stop when the window loses focus | Unsure |
| 25 | `zenless.ts` | The large rings in the lower right can read as a Wi-Fi sign | Fewer rings, or cut by the ramps | Taste |
| 26 | `renderer.ts:237`, `engine.ts:75` | `pulse` starts at once, but the new game waits for its programs. Up to 99 ms late here; a slow first build could play the pulse on the old game | Start the pulse when the change happens | Unsure |

## Your questions

- **Dark Genshin, 21.0 ms against 18.4: it does not matter by itself.** That is a software renderer; on a real chip it should be a fraction of a millisecond (not measured). An 8-bit soft layer saved about 2 ms here (17.3 against 19.3), but it also stores the distance that cuts the ridge line and would make that edge stepped. An early way out for the sky gave no clear gain. Fix finding 8 instead: it removes the full redraw from normal use.
- **Sizes.** 640x480, 1280x720 and 3440x1440: composition works. 1080x1920: works, with the planet filling the lower third. 3840x2160 and 5120x1440: horizon, galaxy centre and planet sit well, but see finding 3.
- **Dragging the window.** No empty frame was seen. The canvas gets new memory for every size. The worker lagged 34 ms behind at 720p and 137 ms at 1440p, during which the old picture is stretched.
- **Quick game changes.** 31 changes fired in about a second and a half ended on the right game and mode, with one canvas, on both paths.
- **Lost context in the worker.** Now tested: the still picture shows, the scene comes back, and a new worker starts if it does not.
- **Leaks.** None found. 1 to 2 KB of garbage per picture, no growing textures or workers in the code. "Hours" was tested by starting the clock late, not by waiting.
- **Muted text** kept its limit in everything I rendered.

## Good, and not to be lost

- The live scenes themselves: aurora with rays over sharp ridges, a real spiral with orbits and a planet's edge, and halftone with hard slants. Each game is known at once up to 1440p.
- The Zenless channel switch and the gold Genshin horizon on entry. These are the best moments here.
- The brightness limit as an idea: one rule, in linear light, that no later layer can break.
- The governor's probe, which does not blame the scene for a slow screen.
- Invented constellations that draw themselves, and dots locked to whole pixels.
- A clean search: no blur filters on the page, glow borders, conic gradients or keyframes.
