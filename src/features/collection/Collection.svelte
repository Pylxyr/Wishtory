<script lang="ts" module>
  /** The room of the page as it was last, in rem. The page is built anew for every game, and its window is the same one. */
  let roomBefore = { width: 80, height: 49 };
</script>

<script lang="ts">
  // What do I have, and what did it cost me. A wall of shelves with everything that was pulled, and the chosen one on a stage of its own.
  import { tick, untrack } from 'svelte';
  import { arrivalsIn, itemKey, reached, shelves, standing, type CollectionChoice } from '../../lib/domain/collection';
  import { rankLabel } from '../../lib/domain/games';
  import { followPointer } from '../../lib/motion';
  import { catalog, library, prefs, rem, rememberScroll, scenery, session } from '../../lib/state';
  import { Button, Choice, EmptyState, fetchAhead, IconButton, NoPulls, SelectField, Skeleton, TextField } from '../../lib/ui';
  import { opens } from '../../lib/ui/opens';
  import Face from './Face.svelte';
  import Ledge from './Ledge.svelte';
  import { arrange } from './room';
  import Stage from './Stage.svelte';
  import { countedWords, nothingWords, shelfWords } from './words';

  /** So many faces are drawn in one frame. A whole wall at once would hold up everything else. */
  const SLICE = 80;
  /** Whoever is still there after this long is who somebody wanted to see, and no longer one on the way. */
  const RESTS = 120;

  const filter = session.collectionFilter, { info, game } = session, uid = session.account?.uid ?? '';

  const owned = $derived(library.insights?.collection ?? null);
  const choice = $derived<CollectionChoice>({ kind: filter.kind, rank: filter.rank, query: filter.query, sort: prefs.collectionSort });
  const wall = $derived(shelves(owned ?? [], choice));
  /** The shelves by rank, each with the number of its first face. */
  const ranks = $derived.by(() => {
    let from = 0;
    const all = wall.map((shelf) => ({ ...shelf, from: (from += shelf.items.length) - shelf.items.length }));
    return [5, 4].map((rank) => ({ rank, shelves: all.filter((shelf) => shelf.rank === rank) })).filter((r) => r.shelves.length);
  });
  const faces = $derived(wall.flatMap(({ items }) => items));

  /** Who stood on the stage last; before anybody did, whoever was brought there when this account was open before. */
  let last: string | null = null;
  const chosen = $derived.by(() => {
    const known = (key: string | null | undefined) => owned?.find((item) => itemKey(item) === key);
    last = known(filter.onStage[uid]) ? filter.onStage[uid] : known(last) ? last : null;
    last = standing(wall, last);
    return known(last) ?? null;
  });
  let drawn = $state(untrack(() => SLICE + (chosen ? faces.indexOf(chosen) : 0)));
  $effect(() => {
    if (drawn >= faces.length) { drawn = Math.max(SLICE, faces.length); return; }
    const next = requestAnimationFrame(() => { drawn += SLICE; });
    return () => cancelAnimationFrame(next);
  });
  const arrivals = $derived(library.history && arrivalsIn(library.history));

  let room = $state.raw(roomBefore), rect = $state.raw<DOMRectReadOnly>();
  $effect.pre(() => { if (rect) room = roomBefore = { width: rect.width / rem.px, height: rect.height / rem.px }; });
  const how = $derived(arrange(room.width, room.height));
  const small = $derived(how === 'over' || room.height < 30);

  let box = $state<HTMLElement>(), stage = $state<HTMLElement>(), goal: number | null = null, passing = $state(false), opened = $state(false);
  const covered = $derived(how === 'over' && opened);
  const faceAt = (at: number) => box?.querySelector<HTMLElement>(`[data-at="${at}"]`);
  const columnsOf = (list: Element) => getComputedStyle(list).gridTemplateColumns.split(' ').length;

  function bring(at: number, key?: KeyboardEvent) {
    if (!faces[at]) return;
    key?.preventDefault();
    passing = key?.repeat ?? false;
    filter.onStage[uid] = itemKey(faces[at]);
    faceAt(at)?.scrollIntoView({ block: 'nearest' });
  }
  function onkeydown(e: KeyboardEvent) {
    const at = Number((e.target as HTMLElement).dataset.at);
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || Number.isNaN(at)) return;
    const lists = [...box?.querySelectorAll('.shelf') ?? []];
    const to = reached(wall.map(({ items }, i) => ({ count: items.length, columns: columnsOf(lists[i]) })), { at, goal }, e.key);
    if (!to) return;
    ({ goal } = to);
    faceAt(to.at)?.focus({ preventScroll: true });
    bring(to.at, e);
  }
  function onclick({ target }: MouseEvent) {
    const at = (target as Element).closest<HTMLElement>('[data-at]')?.dataset.at;
    if (at === undefined) return;
    goal = null;
    bring(Number(at));
    if (how === 'over') void open();
  }

  // In a small window the stage opens over the wall.
  async function open() {
    opened = true;
    await tick();
    stage?.querySelector('button')?.focus({ preventScroll: true });
  }
  async function shut() {
    opened = false;
    await tick();
    faceAt(chosen ? faces.indexOf(chosen) : -1)?.focus({ preventScroll: true });
  }
  function onopened(e: KeyboardEvent) {
    if (!covered || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || document.querySelector('dialog[open], :is([popover=auto], [role=menu]):popover-open')) return;
    if (e.key === 'Escape') { e.preventDefault(); void shut(); }
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (step && chosen) bring(faces.indexOf(chosen) + step, e);
  }

  followPointer();
  const lent = scenery.lend();
  $effect(() => {
    if (!chosen) return;
    const at = faces.indexOf(chosen), { item_id } = chosen;
    const rests = setTimeout(() => {
      passing = false;
      const next = [1, -1, 2, -2, 3].flatMap((step) => faces[at + step] ?? []);
      quiet = [lent([item_id]), fetchAhead(untrack(() => next.map((item) => ({ item: catalog.itemById(item.item_id), large: true, whole: true }))))];
    }, passing ? RESTS : 0);
    let quiet: (() => void)[] = [];
    return () => { clearTimeout(rests); quiet.forEach((stop) => stop()); };
  });

  const title = (text: string) => text[0].toUpperCase() + text.slice(1);
  const KINDS: { id: CollectionChoice['kind']; label: string }[] = [{ id: 'all', label: 'All' }, { id: 'character', label: title(info.kinds.character) }, { id: 'weapon', label: title(info.kinds.weapon) },
    ...(game === 'zenless' ? [{ id: 'bangboo' as const, label: info.kinds.bangboo }] : [])];
  const SORTS: { value: CollectionChoice['sort']; label: string }[] = [{ value: 'newest', label: 'Newest' }, { value: 'copies', label: 'Most copies' }, { value: 'name', label: 'Name' }];
  function clear() { Object.assign(filter, { kind: 'all', rank: 'all', query: '' }); }
</script>

<svelte:window onkeyup={() => { passing = false; }} onkeydown={onopened} />

<h2 class="visually-hidden">Collection</h2>
{#if !session.account || (owned && !owned.length)}
  <NoPulls title="Your first {info.r4} or {info.r5} from a pull will stand here">
    {#if library.history?.id.length}None of your saved pulls is one of them yet.{:else if session.account}{session.accountName} has no saved pulls yet.{:else}There are no saved pulls yet.{/if}
  </NoPulls>
{:else}
  <div class={['collection', how]} bind:contentRect={rect}>
    <div class={['left', { covered }]} inert={covered}>
      <div class={['tools', game]}>
        <div class="show-wide"><Choice label="Show" options={KINDS} bind:value={filter.kind} /></div>
        <div class="show-narrow"><SelectField label="Show" options={KINDS.map(({ id, label }) => ({ value: id, label }))} bind:value={filter.kind} /></div>
        <SelectField label="Rank" options={[{ value: 'all', label: 'All' }, { value: '5', label: info.r5 }, { value: '4', label: info.r4 }]}
          bind:value={() => String(filter.rank), (rank) => { filter.rank = rank === '5' ? 5 : rank === '4' ? 4 : 'all'; }} />
        <SelectField label="Sort by" options={SORTS} bind:value={prefs.collectionSort} />
        <TextField class="search" label="Name" type="search" bind:value={filter.query} />
      </div>
      <p class="counted muted small">{countedWords(game)[small ? 'short' : 'long']}</p>
      <!-- svelte-ignore a11y_interactive_supports_focus -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="wall" role="listbox" aria-label="Collection" aria-busy={!owned} {onkeydown} {onclick} bind:this={box} {@attach rememberScroll(`wall|${session.view}`)}>
        {#each ranks as { rank, shelves } (rank)}
          {const label = $derived(rankLabel(game, rank))}
          {const words = $derived(shelfWords(label, shelves.reduce((sum, { items }) => sum + items.length, 0), owned?.filter((i) => i.rank === rank).length ?? 0))}
          <div class={['rank', { five: rank === 5 }]} role="group" aria-labelledby="wall-{rank}">
            <h3 id="wall-{rank}"><span aria-hidden="true">{label} <span class="count">{words.count}</span></span><span class="visually-hidden">{words.whole}</span></h3>
            {#each shelves as { kind, items, from } (kind)}
              <div class={['shelf', kind]} role="presentation">
                {#each items.slice(0, Math.max(0, drawn - from)) as item, i (itemKey(item))}<Face {item} at={from + i} chosen={item === chosen} />{/each}
              </div>
            {/each}
          </div>
        {:else}
          {#if owned}
            <EmptyState title={nothingWords(info, choice)}>{#snippet actions()}<Button kind="primary" onclick={clear}>Clear filters</Button>{/snippet}</EmptyState>
          {:else if !library.error}
            {#each [5, 4] as rank (rank)}
              <div class={['rank', { five: rank === 5 }]} aria-hidden="true">
                <h3><Skeleton height="1.2em" width={9} /></h3>
                <div class="shelf">{#each { length: rank === 5 ? 12 : 40 }, i (i)}<div class="outline"><Skeleton height="100%" /><Ledge {rank} label={null} /></div>{/each}</div>
              </div>
            {/each}
          {/if}
        {/each}
      </div>
    </div>
    {#if how !== 'over' || opened}
      <section class={{ opens: how === 'over', rises: how === 'over' }} aria-label="On the stage" bind:this={stage} transition:opens>
        {#if how === 'over'}<IconButton icon="close" label="Back to the wall" keys="Esc" class="back" onclick={shut} />{/if}
        {#if chosen || !library.error}<Stage item={chosen} came={chosen && (arrivals?.(itemKey(chosen)) ?? null)} {passing} />{/if}
      </section>
    {/if}
  </div>
{/if}

<style>
  .collection { position: relative; display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr) clamp(18.5rem, var(--stage, 38cqw), 40rem); gap: var(--space-6); height: 100%; max-width: 184rem; margin-inline: auto; }
  /* Zenless has no paintings: its people are narrow, and as high as there is room. */
  :global([data-game='zenless']) .collection { --stage: 35cqw; }
  .above { grid-template: 43cqh minmax(0, 1fr) / minmax(0, 1fr); }
  .above > section { grid-row: 1; }
  .over { grid-template-columns: minmax(0, 1fr); }
  .over > section { position: absolute; inset: 0; }
  .over :global(.back) { position: absolute; z-index: 1; top: 0; right: 0; width: var(--control-height); height: var(--control-height); }
  .covered { visibility: hidden; }

  .left { container: left / inline-size; display: grid; grid-template-rows: auto auto minmax(0, 1fr); min-width: 0; min-height: 0; }
  .tools { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--space-2) var(--space-3); }
  .show-wide { display: none; }
  .counted { max-width: none; margin: var(--space-3) 0; }
  @container left (width >= 30rem) { .tools { grid-template-columns: 1.4fr 0.95fr 1.4fr 1.1fr; column-gap: var(--space-2); } }
  @container left (width >= 44rem) { .tools:not(.zenless) { grid-template-columns: auto 5.25rem 9.5rem minmax(0, 1fr); } .tools:not(.zenless) > .show-wide { display: block; } .tools:not(.zenless) > .show-narrow { display: none; } }
  @container left (width >= 49rem) { .zenless { grid-template-columns: auto 6.75rem 9.5rem minmax(0, 1fr); } .zenless > .show-wide { display: block; } .zenless > .show-narrow { display: none; } }

  /* The frame of the first face in a row and its ring reach a little further than the row. */
  .wall { overflow: hidden auto; min-height: 0; scrollbar-gutter: stable; margin: 0 -0.375rem; padding: 0 0.375rem var(--space-4); }
  .rank + .rank { margin-top: var(--space-6); }
  h3 { position: relative; /* else its hidden sentence is outside the wall, and the whole page scrolls */ margin-bottom: var(--space-3); color: var(--text); font: var(--display-weight) var(--size-h3) / 1.2 var(--font-display); }
  .count { margin-left: var(--space-1); color: var(--muted); font: 500 var(--size-body) / 1 var(--font-body); }
  .shelf {
    --size: 4.25rem; --gap: var(--space-3); --on: var(--gap); --corner: var(--radius-control);
    display: grid; align-items: start; /* a button that is stretched puts what is in it in its middle */
    grid-template-columns: repeat(auto-fill, minmax(var(--size), 1fr)); gap: var(--space-4) var(--gap);
    clip-path: inset(-1rem -0.375rem -1rem -1rem); /* where every ledge ends */
  }
  .shelf + .shelf { margin-top: var(--space-5); }
  .five .shelf { --size: 6.5rem; --gap: var(--space-4); row-gap: var(--space-5); }
  .outline { aspect-ratio: 1; }
  :global([data-game='genshin']) .shelf { --rises: 13%; }
  :global([data-game='zenless']) .five .shelf { --size: 7.25rem; }
  /* A name under a face reaches 0.5rem past it here (`Face`), also past the last one of a row. */
  :global([data-game='star_rail']) .wall { margin-right: -0.5rem; padding-right: 0.5rem; }
  :global([data-game='star_rail']) .shelf { --cut-tile: 0.625rem; clip-path: inset(-1rem -0.5rem -1rem -1rem); }
  /* A Light Cone is a card with a frame of its own, and stands there as one. */
  :global([data-game='star_rail']) .weapon { --shape: 226 / 315; --size: 3.5rem; --cut-tile: 0px; }
  :global([data-game='star_rail']) .five .weapon { --size: 5.25rem; }

  @container page (width >= 104rem) {
    .beside { grid-template-columns: minmax(0, 1fr) clamp(50rem, 47cqw, 84rem); column-gap: var(--space-7); }
    .five .shelf { --size: 7.5rem; }
    .shelf { --size: 4.75rem; }
    :global([data-game='star_rail']) .five .character { --size: 6.5rem; } /* its portraits are the smallest files, and get soft */
  }
</style>
