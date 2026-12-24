# Overview, part 1: dial, small dial, art, stage rules

Branch `wt/overview`, 2661e56 (five commits on 93a86a6). The page itself is part 2.

## Props

All three come from `lib/ui`. `game` is only for something of another game than the open one.

**`Dial`** is as wide as its place, and square.

| Prop | Type | Meaning |
| :--- | :--- | :--- |
| `label` | string | Whose counter it is, for a screen reader |
| `rates` | number[] | `pool.rates`: one tick per pull, its length above a fixed foot is that chance |
| `pity` | number or null | From `counterOf(pool)`; null shows "?" |
| `atLeast` | boolean = false | From `counterOf(pool)`; "at least" above the number |
| `fours` | number[] = [] | `pool.current_fours` |
| `game` | GameId | |

**`MiniDial`**

| Prop | Type | Meaning |
| :--- | :--- | :--- |
| `pity`, `atLeast` | as above | "12+" for a minimum |
| `hard` | number | `pool.hard_pity` |
| `soft` | number or null = null | `pool.soft_pity` |
| `size` | number = 3 | Width and height in rem |
| `game` | GameId | |

**`Art`** fills its place, which needs a width and a height.

| Prop | Type | Meaning |
| :--- | :--- | :--- |
| `id`, `name` | string | As for `ItemIcon` |
| `reach` | number = 0 | How far the picture may spill over each side, as a share of the width. The stage uses 0.14 |
| `alone` | boolean = false | Where no name stands next to it |
| `game` | GameId | |

```svelte
<Dial label={pool.label} rates={pool.rates} {...counterOf(pool)} fours={pool.current_fours} />
<MiniDial {...counterOf(pool)} hard={pool.hard_pity} soft={pool.soft_pity} />
<Art id={item.id} name={item.name} reach={0.14} />
```

## Rules without a screen

- `lib/domain/dial.ts`: `counterOf(pool)` takes `pity`, `total` and `at_least` of the new contract.

  | Pool | Shows |
  | :--- | :--- |
  | `total` 0 | Plain empty dial, 0 |
  | `at_least`, `pity` above 0 | "at least 12" |
  | `at_least`, `pity` 0, with saved pulls | "?" (pulls are missing right after the last saved one; "at least 0" says nothing) |
  | otherwise | the number |

  Also `dialTicks`, `chanceOf`, `dialWords`.
- `lib/domain/stage.ts`:
  - `stagesOf(pools, running, upcoming)`: one stage per pool with `featured`, `fours`, `ends`, `sameEnd` and `next` (all banners that open together at the nearest moment). It works on `TimedBanner` moments and converts no time.
  - `roomOf({ faces, kind }, height)` and `beside(stages, chosen, room)`: which stages stand side by side, in rem. One on every common 16:9 screen, more on an ultrawide one. The widths are estimates until the page exists.
- `lib/domain/art-shape.ts`: `artShape(url)` is `painting`, `figure`, `thing` or `small`.

## Pictures

In `docs/handoff/reports/overview/`. The stage pictures use a throwaway layout, so names that overlap at 640 by 480 are that layout's.

- `stage1080.png`: art and dial, three games, dark and light, 1920 by 1080
- `stage480.png`: the same at 640 by 480, small dials at 48 px
- `stage-4k.png`: Genshin at 3840 by 2160
- `dials.png`: large, small and all counter states on the backdrop
- `gallery.png`: every state in the app, with and without pictures
- `art-kinds.png`: paintings, cut-outs, light cones, weapons, small icons, missing pictures. Taken before the last change to the mask

## Decided

- **A 4★ tick also reaches inward**, so it can be told apart without its colour.
- **No guarantee on the dial.** The foundation's `Guarantee` says it in words beside it.
- **Where the counter is a minimum**, the spoken text says "4★ on saved pull 3", because its real place in the run is not known.
- **No oval mask over the paintings.** That mask was the grey smudge in light mode. The painter's own brush edge stays, and the picture melts only where its room ends. Genshin's files are cut flat at the bottom and get a short curved fade there.
- **Missing picture:** an emblem in the game's own shapes with the item's initial. Small icons (W-Engines, some new weapons) stand inside the same emblem instead of being stretched.
- **Changing the picture:** the old one stays until the new one is decoded, but at most 0.8 s. After that the emblem shows, so that a wrong face does not stand over a new name.

## Checked

- `npm run check` 0 and 0, 122 unit tests, build, and `e2e:shell` (30 checks), all passing. `e2e:shell` ran on the last commit.
- Gallery at 15 window sizes in each game: nothing wrong in the new parts. In Zenless it reports the older "Type and numbers" panel ("61" touches its headings). That panel is not mine and I left it.
- Art: slow, failing and returning pictures, quick changes. This found one fault, now fixed: going back to a picture that was still fading out left the emblem standing. These were scratch scripts, so no test in the repository covers it yet.
- Dial at rest: no change to the document and no animation running in 3 s.

Not checked: WebKitGTK, and contrast by measurement (judged by eye only).

## For the merge

1. `src/lib/ui/index.ts`, `src/dev/Gallery.svelte` and `src/README.md` were also changed in wt/ui. Expect small conflicts; both sides stay.
2. In `Gallery.svelte`, `counterOf({ ...pool, at_least: false })` stands twice, because my branch has the old types. With the new ones make it `counterOf(pool)`.
3. My components use the class `count`, not `number`: `e2e/shell.mjs` finds the gallery's number by `.number`.

## For part 2

- `measureArt` of the scene is not used yet. Genshin's weapon files have wide empty edges, so weapons stand smaller than they could; its box fixes that. If it could also return the figure's centre of mass, figures with a long weapon would stand centred.
- The newest Genshin characters (Anastasya, Danica) only have pictures of 800 by 507, which are soft on a large screen.
