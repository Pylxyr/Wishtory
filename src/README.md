# The interface

Svelte 5 with runes, TypeScript and plain CSS. No router, no component library, no global style names to learn beyond the tokens.

## Where things live

| Folder | What is in it |
| :--- | :--- |
| `App.svelte`, `shell/` | The frame around every page: game rail, page bar, account menu, shortcuts |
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
npm run e2e:shell                               # a real browser: switching, keyboard, focus, refresh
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

A test can replace one answer and see what was called:

```ts
window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history could not be read.' }; } };
window.__wishtoryCalls; // [{ cmd: 'list_accounts', args: undefined }, …]
```

A test of a store is named `*.svelte.test.ts`, so that runes work in it.

## Stores

All come from `lib/state`. Read them directly in a template or `$derived`; there is nothing to subscribe to.

| Store | For example |
| :--- | :--- |
| `session`: the open game, page and account | `session.info.name`, `session.account?.uid`, `session.openPage('history')`, `session.pickAccount(uid)` |
| `library`: what is saved about the open account | `library.pity`, `library.history`, `library.insights`, `library.poolStars('character', 5)`, `library.plan('character', 1)` |
| `catalog`: items and banners | `catalog.itemById(id)?.name`, `catalog.running`, `catalog.upcoming`, `catalog.pools`, `catalog.status` |
| `clock`: the time to count from | `duration(banner.end - clock.now)` moves by itself; never use `Date.now()` in a template |
| `refresh`: reading new pulls from the game | `refresh.start()`, `refresh.cancel()`, `refresh.state.phase`, `refresh.highlights` |
| `prefs`: choices that last | `prefs.mode = 'dark'`, `bind:checked={prefs.motion}` |
| `toasts`: short messages | `toasts.ok('Nickname saved.')`, `catch (e) { toasts.error(e); }` |
| `theme`: the colours in use, where CSS cannot reach | `theme.colours.accent`, `theme.dark` |
| `scenery`: what the backdrop takes from the page | `scenery.light(session.game, hues)` |
| `pictures`: which picture addresses work | `pictures.best(artUrls(item))`, then tell it `loaded(url)` or `failed(url)` |

`library` asks for a field when it is first read and answers `null` until it is there. It keeps answers under the account they belong to, so a page never has to check whether an answer is still wanted:

```svelte
{#if library.pity}
  {#each library.pity as pool (pool.pool)}…{/each}
{:else}
  <Skeleton height={120} />
{/if}
```

When an answer cannot be had, the shell says so above the page and offers to try again; a page does not handle that.

After a command that changes what is saved, call `await library.reload()`; after a catalog update, `await catalog.reload()`. Nothing else has to be told. After deleting an account also call `forgetAccounts([accountKey(account)])`.

What the backend sends is held raw: replace it, never change it in place.

## Primitives

All come from `lib/ui`; the gallery shows them and its source, `dev/Gallery.svelte`, uses each one.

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
<Panel title="Backups">…</Panel>
<Notice kind="ok" onclose={hide}>120 pulls added.</Notice>
<EmptyState title="No pulls yet">Refresh to read them from the game.</EmptyState>
<Skeleton height={48} />

<Menu label="Export" items={[{ label: 'UIGF', onselect: save }]}>
  {#snippet trigger(props)}<Button {...props} icon="down">Export</Button>{/snippet}
</Menu>

<Dialog bind:open confirm title="Delete Lumine’s 1,200 pulls?">
  <p>A safety copy is kept.</p>
  {#snippet actions()}<Button onclick={() => { open = false; }}>Keep them</Button><Button kind="danger" onclick={remove}>Delete account</Button>{/snippet}
</Dialog>

<VirtualList label="Pulls" count={rows.length} height={44} remember="history|{session.view}">
  {#snippet row(i)}{rows[i].name}{/snippet}
</VirtualList>
```

Menu, tabs, tooltip and dialog bring their keyboard handling and give focus back. `Toasts` and `Tooltip` are already on the page: use the store and `tip`.

- **Fields.** `check` is asked when the person leaves the field and answers what is wrong and how to put it right, or `null`. The message goes away as soon as they type. Keep the send button enabled: when it is pressed, set `error` and call `field.focus()` (`bind:this={field}`) on the first field that is wrong. `hideLabel` is only for a field that takes the place of the text it changes, as when renaming in a list.
- **Dialogs.** `confirm` is for a question before something is lost or overwritten: focus starts on the first button, which must be the safe one. A dialog in which something was typed does not close on a click beside it. `locked` keeps it open while something is being done.
- **Errors.** `toasts.error(e)` stays until it is closed, and offers "Copy error details" when the cause is not one the person can put right. For a button of your own there is `copyErrorDetails(problem)` in `lib/state`; it leaves out links and account numbers. Other toasts go after ten seconds, so nothing that must be read belongs in one.
- **Waiting.** `Skeleton` and the `busy` button show themselves only after 100 ms. Use a `Skeleton` as large as what will stand there, never a spinner for a page.

## How a page is laid out

The shell gives a page the space under the bar, with the gutter around it, and scrolls it. The page draws its own content and nothing of the frame. A page is built anew for every game and account, so its own variables start fresh; what should survive belongs in `prefs` (lasting) or in `session.historyFilter` (until the window closes). Scroll places are remembered by themselves.

- A page of panels starts with a grid of `Panel`s and a gap of `--space-4`.
- A page that is one long list sets `height: 100%` on its root and lets a `VirtualList` fill what is left, so only the list scrolls. A header row belongs in the list's `header`.
- `session.account` is `null` when a game has no account yet: say so with an `EmptyState` and offer the first refresh.
- History's search is a `TextField` with `type="search"`; Ctrl+F finds it by that.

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

- **Colour and font.** Use the tokens in `styles/tokens.css`, never a colour or a font by name. The accent is for what can be pressed or is chosen. Text that stands on the backdrop without a panel uses `--text` or `--muted`, whose contrast the scene keeps.
- **Type.** What a page says is 16 (the default) or 14 (class `small`). 12 (class `note`) is only for times, notes and keys. Weights are 400, 500 and 600. `--font-display` is for names and big numbers, always with `--display-weight`. Numbers that line up in a column get the class `digits`. Paragraphs end at `--measure`.
- **Space and depth.** Gaps come from `--space-*`. A panel is a surface with a line around it. Only what floats above the page has `--float`. No blur, no glow, no gradient on a button or a border, no pill around a fact.
- **Movement.** `--instant`, `--quick`, `--calm` and `--slow` are 100, 150, 200 and 300 ms; in with `--ease-out`, out with `--ease-in`. Animate only `transform` and `opacity`. With animations off every CSS animation ends at once by itself, and code asks `motionOn()`.
- **Widths.** Wide is 1280 and up, medium goes down to 980, the smallest window. Narrow, down to 490, is that window at 200% zoom: everything must still be reachable and nothing may scroll sideways. A page that is mostly text or fields should not grow past about 1280.
- **Pressing.** What can be pressed is 44 high, 36 when it is secondary, 32 only inside dense rows. Nothing may depend on hovering.
- **Names** of items, accounts and banners wrap; they are never cut off.
- **Words.** Sentence case and plain words. Buttons start with a verb and say what happens: "Export history", not "OK". An error says what happened and what to do next. A question names the account and what is lost. No dots or dashes as decoration between facts, no arrows on buttons.
