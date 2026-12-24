# The interface

Svelte 5 with runes, TypeScript and plain CSS. No router, no component library, no global style names to learn beyond the tokens.

## Where things live

| Folder | What is in it |
| :--- | :--- |
| `App.svelte`, `shell/` | The frame around every page: game rail, page bar, account menu, messages above the page, shortcuts |
| `features/<page>/` | One folder per page, and `refresh/` for the refresh strip and the link dialog. Parts only one page needs stay in its folder |
| `lib/ui/` | Primitives every page shares |
| `lib/state/` | Stores: what the app knows and which page is open |
| `lib/domain/` | Rules without a screen: pity, banner times, search, CSV, themes, picture addresses. Pure functions with tests |
| `lib/backend/` | One typed function per Rust command. `types.gen.ts` is generated from Rust: never edit it. `mock/` answers in its place in a browser |
| `lib/motion/` | `navigate`, `countUp`, `motionOn` |
| `lib/scene/` | The live backdrop |
| `styles/` | Tokens, what each game changes, page transitions |
| `dev/` | The gallery, only on the mock |

Imports go one way: `features` and `shell` use `ui` and `state`, `state` uses `domain` and `backend`, and `domain` uses nothing but types.

## Run and test

```bash
VITE_MOCK=1 npx vite --port 1481 --strictPort   # the whole interface in a browser, on the mock
npm run check                                   # types and Svelte warnings; both must be zero
npm run web:test                                # Vitest: domain, stores and the mock
npm run e2e:shell                               # a real browser: switching, keyboard, focus, refresh, every window size
```

The mock answers every command from the real catalog and a made-up history. Choose what it plays in the address:

| Address | Effect |
| :--- | :--- |
| `?gallery` | Every primitive in every state, instead of the pages |
| `?pulls=0`, `1`, `220`, `50000` | Pulls on each game's first account |
| `?accounts=0` | The first start, without any account |
| `?seed=3` | Other pulls; the same number always gives the same ones |
| `?slow=1` | Late answers in the wrong order. Try every page with it |
| `?cloud=ready`, `expired`, `passphrase_mismatch` | The state cloud backup starts in |
| `?day=2026-09-01` | The day of the banner schedule that is today. On this one a collaboration and a rerun period are open, so Star Rail and Zenless have two pools more |
| `?upgraded=120` | The notice about pulls that had been saved twice |

Among its accounts are a guaranteed 5★, a pool in soft pity, one with a gap, one where nobody can say whether the next 5★ is guaranteed (`guaranteed` is `null` although `featured_odds` is not), an account without a nickname and one without a pull.

A test can replace one answer and see what was called:

```ts
window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history could not be read.' }; } };
window.__wishtoryCalls; // [{ cmd: 'list_accounts', args: undefined }, …]
```

A test of a store is named `*.svelte.test.ts`, so that runes work in it.

`e2e/harness.mjs` opens a page in all fifteen windows of `SIZES` at once, from 640 by 480 to 5120 by 1440, and says what does not fit: text cut off or lying over other text, anything out of the window or scrolling sideways. Every page has such a check:

```js
import assert from 'node:assert/strict';
import { atEverySize, startApp } from './harness.mjs';

const app = await startApp();
assert.deepEqual(await atEverySize(app.url, {
  store: { 'wishtory.game': 'zenless', 'wishtory.page': 'overview' },
  oneScreen: true,             // the page must fit without scrolling
  shots: 'e2e/out/overview'    // a picture of each: overview-640x480.png, …
}), []);
app.stop();
```

`query` is the mock's address, `prefs` are saved choices, and `act: async (page) => {…}` opens something first, such as a dialog. In a test with a window of its own, `misfits(page)` says the same about what is on screen.

## Stores

All come from `lib/state`. Read them directly in a template or `$derived`; there is nothing to subscribe to.

| Store | For example |
| :--- | :--- |
| `session`: the open game, page and account | `session.info.name`, `session.accountName`, `session.openPage('history')`, `session.pickAccount(uid)` |
| `library`: what is saved about the open account | `library.pity`, `library.history`, `library.insights`, `library.poolStars('character', 5)`, `library.plan('character', 1)` |
| `catalog`: items and banners | `catalog.itemById(id)?.name`, `catalog.running`, `catalog.upcoming`, `catalog.pools`, `catalog.status` |
| `clock`: the time to count from | `duration(banner.end - clock.now)` moves by itself; never use `Date.now()` in a template |
| `refresh`: reading new pulls from the game | `refresh.start()`, `refresh.cancel()`, `refresh.state.phase`, `refresh.highlights` |
| `prefs`: choices that last | `prefs.mode = 'dark'`, `bind:checked={prefs.motion}`, `prefs.poolOf[session.game] = pool`, `prefs.pullsToSpend[accountKey(account)] = 140` |
| `toasts`: short messages | `toasts.ok('Nickname saved.')`, `catch (e) { toasts.error(e); }` |
| `theme`: the colours in use, where CSS cannot reach | `theme.colours.accent`, `theme.dark` |
| `scenery`: what the backdrop takes from the page | `scenery.light(session.game, hues)` |
| `pictures`: which picture addresses work | `pictures.best(artUrls(item))`, then tell it `loaded(url)` or `failed(url)` |

`library` asks for a field when it is first read and answers `null` until it is there. It keeps answers under the account they belong to, so a page never has to check whether an answer is still wanted:

```svelte
{#if library.pity}
  {#each library.pity as pool (pool.pool)}…{/each}
{:else}
  <Skeleton height={7.5} />
{/if}
```

When an answer cannot be had, the shell says so above the page and offers to try again; a page does not handle that.

After a command that changes what is saved, call `await library.reload()`; after a catalog update, `await catalog.reload()`. Nothing else has to be told. After deleting an account also call `forgetAccounts([accountKey(account)])`.

What the backend sends is held raw: replace it, never change it in place.

`prefs.poolOf` is the pool last looked at, which the game may not have any more: use it only if `library.pity` lists it. `prefs.pullsToSpend` is how many pulls a person says they could make now, and is missing until they typed it in.

## Primitives

All come from `lib/ui`; the gallery shows them and its source, `dev/Gallery.svelte`, uses each one. Every size they take is in `rem`, so `height={2.75}` is the 44 pixels of a control and grows with the window.

```svelte
<Button kind="primary" onclick={save}>Save nickname</Button>       <!-- also plain, quiet, danger; small, icon, busy -->
<IconButton icon="copy" label="Copy the link" keys="Ctrl+C" onclick={copy} />   <!-- the label is also its tooltip -->
<button {@attach tip('Honkai: Star Rail', { keys: 'Ctrl+2' })}>SR</button>      <!-- a tooltip for anything else; never `title` -->
<TextField label="Nickname" hint="Shown in place of the UID." check={wrong} bind:error bind:value={name} />
<TextField label="Search pulls" type="search" bind:value={query} />             <!-- brings its magnifier and clear button -->
<SelectField label="Theme" options={[{ value: 'ocean', label: 'Ocean' }]} bind:value={prefs.themeId} />
<Switch label="Show animations" bind:checked={prefs.motion} />
<Choice label="Brightness" options={[{ id: 'dark', label: 'Dark' }]} bind:value={prefs.mode} />   <!-- one of a few, all in view -->
<Tabs label="Pools" tabs={[{ id: 'character', label: 'Character' }]} selected={pool} onselect={(id) => { pool = id; }} controls="pool" />
<ItemIcon id={star.item_id} name={star.name} rank={5} />             <!-- finds its own picture; `alone` where no name is next to it -->
<Dial label={pool.label} rates={pool.rates} {...counterOf(pool)} fours={pool.current_fours} />   <!-- one tick per pull, as wide as its place -->
<MiniDial {...counterOf(pool)} hard={pool.hard_pity} soft={pool.soft_pity} size={3} />           <!-- the same in 3 rem, for a strip or a row -->
<Art id={item.id} name={item.name} reach={0.14} />                 <!-- the large picture; fills its place, which needs a width and a height -->
<Panel title="Backups">…</Panel>
<Notice kind="ok" onclose={hide}>120 pulls added.</Notice>
<EmptyState title="No pulls yet">Refresh to read them from the game.</EmptyState>
<Skeleton height={3} />

<Menu label="Export" items={[{ label: 'UIGF', onselect: save }]}>
  {#snippet trigger(props)}<Button {...props} icon="down">Export</Button>{/snippet}
</Menu>

<Dialog bind:open confirm title="Delete Lumine’s 1,200 pulls?">
  <p>A safety copy is kept.</p>
  {#snippet actions()}<Button onclick={() => { open = false; }}>Keep them</Button><Button kind="danger" onclick={remove}>Delete account</Button>{/snippet}
</Dialog>

<VirtualList label="Pulls" count={rows.length} height={2.75} remember="history|{session.view}">
  {#snippet row(i)}{rows[i].name}{/snippet}
</VirtualList>
```

Menu, tabs, tooltip and dialog bring their keyboard handling and give focus back. `Toasts` and `Tooltip` are already on the page: use the store and `tip`.

- **Dials.** `counterOf(pool)` in `lib/domain/dial` gives `pity` and `atLeast`, and says no more than the saved pulls prove: "at least 12" where the run began before them, "?" where pulls are missing after the last one, and a plain empty dial for a pool without a pull. Never hand on `pool.pity` by itself. `fours` are the pulls of the run that gave a 4★. The dial does not say whether the next 5★ is guaranteed; that stands next to it, in words.
- **Art.** `reach` lets painted scenery spill over each side, as a share of the width of its place; leave it out where nothing may lie under it. A small picture or none at all stands in the game's emblem, so there is never a hole to fill. A change keeps the old picture until the new one can be drawn. `alone` where no name stands next to it. `game` on all three is only for something of another game than the open one.
- **Fields.** `check` is asked when the person leaves the field and answers what is wrong and how to put it right, or `null`. The message goes away as soon as they type. Keep the send button enabled: when it is pressed, set `error` and call `field.focus()` (`bind:this={field}`) on the first field that is wrong. `hideLabel` is only for a field that takes the place of the text it changes, as when renaming in a list.
- **Dialogs.** `confirm` is for a question before something is lost or overwritten: focus starts on the first button, which must be the safe one. A dialog in which something was typed does not close on a click beside it. `locked` keeps it open while something is being done.
- **Errors.** `toasts.error(e)` stays until it is closed, and offers "Copy error details" when the cause is not one the person can put right. For a button of your own there is `copyErrorDetails(problem)` in `lib/state`; it leaves out links and account numbers. Other toasts go after ten seconds, so nothing that must be read belongs in one.
- **Waiting.** `Skeleton` and the `busy` button show themselves only after 100 ms. Use a `Skeleton` as large as what will stand there, never a spinner for a page.

## How a page is laid out

The shell gives a page the space under the bar, with the gutter around it, and scrolls it when it is longer. The page draws its own content and nothing of the frame. A page is built anew for every game and account, so its own variables start fresh; what should survive belongs in `prefs` (lasting) or in `session.historyFilter` (until the window closes). Scroll places are remembered by themselves.

- `height: 100%` on the root of a page is exactly what is left below the bar and the messages, so a page can be one screen that never scrolls. Where that is too low for it, it scrolls. A page gets 34 by 22 `rem` in the smallest window, 52 by 26 in a quarter of a 1080p screen, 70 by 35 at 1280 by 640, 110 by 60 at 1080p and 140 by 77 in 4K.
- A page that is one long list does the same and lets a `VirtualList` fill the rest, so only the list scrolls. A header row belongs in the list's `header`.
- `session.account` is `null` when a game has no account yet: say so with an `EmptyState` and offer the first refresh.
- People share pictures of the pages of a game, so those say `session.accountName` ("Lumine", or "Account 2" without a nickname) and never a UID. The UID stands in the account menu and on Accounts.
- History's search is a `TextField` with `type="search"`; Ctrl+F finds it by that.

### Every window from 640 by 480 to 5120 by 1440

- **Sizes.** `rem` everywhere, or a token. One `rem` is 16 pixels up to a 1080p window, 19.2 in a 1440p one and 25.6 in a 4K one, so a page that is right at 1080p has the same proportions there. Only hairlines and focus rings are in `px`. Where code needs pixels, `rem.px` in `lib/state` says how many a `rem` is now.
- **Width.** An ultrawide window is as high as a common one but twice as wide, and a thin column at its left looks broken. Do one of two things with it, by a class on the root of the page:

  | Class | For | What happens |
  | :--- | :--- | :--- |
  | none | A stage or a table that fills any width with something worth seeing | The page is as wide as the window |
  | `wide` | Lists and panels | Fills every common screen; ends at `--wide`, centred, on an ultrawide one |
  | `column` | Text, forms and settings | Ends at `--column`, centred |

  `panels` lays `Panel`s side by side, as many as fit, with the right gap: `<div class="wide panels">`. Running text ends at `--measure` by itself.
- **Another layout** in less room asks the page's own box, not the window: `@container page (width < 50rem) { … }`, and `(height < 30rem)` for a low one. `cqw` and `cqh` are hundredths of it. Do not use a media query for this: a `rem` in one is always 16 pixels.
- **Measured sizes** change. The window is hidden while the app starts and is 0 by 0 until it is shown, so never measure once: use CSS, `bind:clientWidth`, or something else that hears about every resize.
- **Low windows** matter as much as narrow ones. Half of a 1080p screen is 960 wide and 1008 high, a quarter only 504 high.

### The shape of each page

Each page has one shape, and keeps it while it is empty, loading or broken:

| Page | Shape |
| :--- | :--- |
| Overview | Dashboard, with stages in place of number cards |
| History | List |
| Collection | List, shown as a wall of faces; an item opens a side panel |
| Insights | Charts and what they mean |
| Import and export | Form |
| Accounts | List, renamed in place |
| Settings | Settings |
| About | Detail |

## How it looks and reads

The stage on the Overview is the one bold thing, and the backdrop the one thing that keeps moving. Everything else is quiet.

- **Colour and font.** Use the tokens in `styles/tokens.css`, never a colour or a font by name. The accent is for what can be pressed or is chosen. Text that stands on the backdrop without a panel is `--text`, `--muted` or `--gold` and nothing else: the scene keeps the contrast of these three. Text in the accent, purple, green or red stands on a panel, and so do links, the danger button and fields, which use them. A line or a shape in these colours may stand anywhere. Behind a 5★ or a 4★ lies `--gold-wash` or `--purple-wash`.
- **Type.** What a page says is 16 (the default) or 14 (class `small`). 12 (class `note`) is only for times, notes and keys. Weights are 400, 500 and 600. `--font-display` is for names and big numbers, always with `--display-weight`. Numbers that line up in a column get the class `digits`. Paragraphs end at `--measure`.
- **Space and depth.** Gaps come from `--space-*`. A panel is a surface with a line around it. Only what floats above the page has `--float`. No blur, no glow, no gradient on a button or a border, no pill around a fact.
- **Movement.** `--instant`, `--quick`, `--calm` and `--slow` are 100, 150, 200 and 300 ms; in with `--ease-out`, out with `--ease-in`. Animate only `transform` and `opacity`. With animations off every CSS animation ends at once by itself, and code asks `motionOn()`.
- **Zoom.** The smallest window can be zoomed to 200%, which leaves 320 by 240: everything must still be reachable and nothing may scroll sideways.
- **Pressing.** What can be pressed is `--control-height` high (44), `--control-height-small` when it is secondary (36), 2rem only inside dense rows. Nothing may depend on hovering.
- **Names** of items, accounts and banners wrap; they are never cut off.
- **Words.** Sentence case and plain words. Buttons start with a verb and say what happens: "Export history", not "OK". An error says what happened and what to do next. A question names the account and what is lost. No dots or dashes as decoration between facts, no arrows on buttons.
