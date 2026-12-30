<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import { lastUpTo } from '../domain/rising';
  import { rem } from '../state/rem';
  import { rememberScroll } from '../state/scroll';

  interface Props {
    /** What is listed, for a screen reader. */
    label: string;
    count: number;
    /** A row's height in rem, so that it grows with its text; a function of its index when rows differ, such as headings between days. */
    height: number | ((index: number) => number);
    /** Draws row number `index`. Look its data up by the index, which changes: a row that leaves the view comes back as another one. */
    row: Snippet<[index: number]>;
    /** Stays at the top while the rows scroll. */
    header?: Snippet;
    /** A `table` needs `role="cell"` in its rows and a header of `role="columnheader"`s. */
    kind?: 'list' | 'table';
    /** Comes back to the same place after leaving the page, under this name. */
    remember?: string;
    /** Rows drawn beyond each edge, so fast scrolling does not outrun them. */
    spare?: number;
    /** The rows that begin a group, such as a day, in rising order. */
    groups?: ArrayLike<number>;
    /** Stands over the left end of a group's rows and stays in view as long as one of them does. Only the eye gets it: name the group in its first row too. */
    group?: Snippet<[group: number]>;
    /** Read it with `bind:top`: the first row in view. */
    top?: number;
    /** Set on the list that a page is about: it takes the focus when a key opens the page from another one (`carryFocus`). */
    takesFocus?: boolean;
  }
  let { label, count, height, row, header, kind = 'list', remember, spare = 8, groups, group, top: firstInView = $bindable(0), takesFocus = false }: Props = $props();
  const id = $props.id();

  let box: HTMLElement, sheet: HTMLElement;
  // Everything here is counted in rem. A window dragged to a larger screen then only moves the scroll position.
  let top = $state(0);
  let boxHeight = $state(0), headHeight = $state(0); // what the browser gives in pixels
  const viewport = $derived(boxHeight / rem.px);

  /** Where every row begins, and where the last one ends; not needed when all are the same height. */
  const starts = $derived.by(() => {
    if (typeof height === 'number') return null;
    const list = new Float64Array(count + 1);
    for (let i = 0; i < count; i++) list[i + 1] = list[i] + height(i);
    return list;
  });
  const startOf = (index: number) => (starts ? starts[index] : index * (height as number));
  /** The starts of the rows as they are drawn: still the old ones while other rows are on their way. */
  let drawnStarts: Float64Array | null = null;
  $effect(() => { drawnStarts = starts; });
  /** The row at a distance from the top. */
  function rowAt(y: number): number {
    if (!starts) return Math.floor(y / (height as number));
    let low = 0, high = count;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (starts[mid + 1] <= y) low = mid + 1; else high = mid;
    }
    return low;
  }

  const over = $derived(Math.max(0, Math.min(rowAt(top), count - 1)));
  $effect.pre(() => { firstInView = over; });
  /** Whether the last step went further than the view, as when the scroll bar is dragged: until it rests, only what is in view is drawn. */
  let leaps = $state(false);
  const beyond = $derived(leaps ? 0 : spare);
  const first = $derived(Math.max(0, Math.min(rowAt(top), count) - beyond));
  const last = $derived(Math.min(count, rowAt(top + viewport) + 1 + beyond));

  /**
   * What is drawn. Building a row takes many times as long as putting another pull into one that is there. So a row that left the
   * view is given the next one that enters it, and one that nothing needs now is parked: hidden, and left as it is.
   */
  let drawn: { key: number; index: number; parked: boolean }[] = [], keys = 0;
  const rows = $derived.by(() => {
    const stays = drawn.filter((r) => !r.parked && r.index >= first && r.index < last), free = drawn.filter((r) => r.parked || r.index < first || r.index >= last);
    const from = stays[0]?.index ?? last, to = from + stays.length;
    const taken = (index: number) => ({ key: free.shift()?.key ?? keys++, index, parked: false });
    const inUse = Array.from({ length: Math.max(0, last - first) }, (_, i) => (first + i >= from && first + i < to ? stays[first + i - from] : taken(first + i)));
    return drawn = [...inUse, ...(count ? free.map((r) => ({ ...r, index: Math.min(r.index, count - 1), parked: true })) : [])];
  });

  // A row that is taken for another one, or parked, takes the focus with it, and the keys then do nothing. So the box has it
  // before that, and is not scrolled: Page Down and Tab go on from where they were.
  let laid: typeof drawn = [];
  $effect.pre(() => {
    const now = rows;
    untrack(() => {
      const before = laid;
      laid = now;
      const focused = document.activeElement;
      if (!sheet?.contains(focused)) return;
      const was = before[Array.from(sheet.children).findIndex((row) => row.contains(focused))];
      const is = now.find((row) => row.key === was?.key);
      if (was && (!is || is.parked || is.index !== was.index)) box.focus({ preventScroll: true });
    });
  });

  const TABBED = 'button:not(:disabled), a[href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';
  /** From the box itself, Tab goes on with the first thing in view, and not with one in the rows that are kept above it. */
  function tab(e: KeyboardEvent) {
    if (e.key !== 'Tab' || e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.target !== box) return;
    const used = sheet.querySelectorAll<HTMLElement>(':scope > :not([hidden])'); // in the order of their numbers
    for (let i = over - first; i < used.length; i++) {
      const next = used[i].querySelector<HTMLElement>(TABBED);
      if (next) { e.preventDefault(); next.focus(); return; }
    }
    // Nothing to stop at from here on: Tab leaves the list, from behind the last thing above the view.
    for (let i = over - first - 1; i >= 0; i--) {
      const last = [...used[i].querySelectorAll<HTMLElement>(TABBED)].at(-1);
      if (last) { last.focus({ preventScroll: true }); return; }
    }
  }

  /** The groups that the drawn rows are part of. */
  const inView = $derived.by(() => {
    if (!groups?.length || last <= first) return [];
    const from = Math.max(0, lastUpTo(groups, first)), to = lastUpTo(groups, last - 1);
    return Array.from({ length: Math.max(0, to - from + 1) }, (_, i) => from + i);
  });

  /** Without `remember` the place is still kept while the list is there, under a name nobody else has. */
  const key = $derived(remember ?? id);
  function follow(node: HTMLElement) {
    const forget = rememberScroll(key)(node), px = rem.px;
    // After the one that remembers: it asks where the box is, and with the rows changed the browser would have to lay them out to say so.
    let rest: number | undefined;
    const read = () => {
      const now = node.scrollTop / px;
      leaps = Math.abs(now - top) > viewport;
      top = now;
      clearTimeout(rest);
      if (leaps) rest = window.setTimeout(() => { leaps = false; }, 100);
    };
    top = node.scrollTop / px;
    node.addEventListener('scroll', read, { passive: true });
    return () => {
      forget?.();
      clearTimeout(rest);
      node.removeEventListener('scroll', read);
    };
  }

  /** Brings a row to the top of the list, for example the first one after a filter changed. */
  export function scrollToRow(index: number): void { box.scrollTop = startOf(Math.max(0, Math.min(index, count))) * rem.px; }
  /** Scrolls as little as it takes for a row to be in view, at once. */
  export function revealRow(index: number): void {
    const px = rem.px, from = box.scrollTop / px, room = (boxHeight - headHeight) / px;
    const start = startOf(index), end = startOf(index + 1);
    if (start < from) box.scrollTop = start * px;
    else if (end > from + room) box.scrollTop = (end - room) * px;
  }
  /** For what stood in a row and is gone: the box has the focus, and is not scrolled. */
  export function focus(): void { box.focus({ preventScroll: true }); }
  /** How far below the top of the view a row begins, in rem, as the rows are on the screen now; negative where it reaches out above. */
  export function offsetOf(index: number): number { return (drawnStarts ? drawnStarts[index] : startOf(index)) - box.scrollTop / rem.px; }
  /** Brings a row to such a distance from the top, and draws the rows that belong there before the next frame. */
  export function bringRow(index: number, offset: number): void {
    const px = rem.px;
    box.scrollTop = (startOf(index) - offset) * px;
    top = box.scrollTop / px;
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a scrolling box has to be reachable to
  scroll it with the keyboard, and Tab goes on from it) -->
<div class="box" role={kind} aria-label={label} aria-rowcount={kind === 'table' ? count + (header ? 1 : 0) : undefined} tabindex="0" style:--head="{headHeight}px"
  data-takes-focus={takesFocus || undefined}
  bind:this={box} bind:clientHeight={boxHeight} {@attach follow} onkeydown={tab}>
  {#if header}<div class="header" bind:offsetHeight={headHeight} role={kind === 'table' ? 'row' : 'presentation'} aria-rowindex={kind === 'table' ? 1 : undefined}>{@render header()}</div>{/if}
  <div class="all" role={kind === 'table' ? 'rowgroup' : 'presentation'} style:height="{startOf(count)}rem">
    <div class="window" role="presentation" style:transform="translateY({startOf(first)}rem)" bind:this={sheet}>
      {#each rows as { key, index, parked } (key)}
        <div class="row" hidden={parked} role={kind === 'table' ? 'row' : 'listitem'} style:height="{startOf(index + 1) - startOf(index)}rem"
          aria-rowindex={kind === 'table' ? index + 1 + (header ? 1 : 0) : undefined}
          aria-posinset={kind === 'list' ? index + 1 : undefined} aria-setsize={kind === 'list' ? count : undefined}>
          {@render row(index)}
        </div>
      {/each}
    </div>
    {#each inView as g (g)}
      <div class="group" aria-hidden="true" style:top="{startOf(groups![g])}rem" style:height="{startOf(g + 1 < groups!.length ? groups![g + 1] : count) - startOf(groups![g])}rem"><div>{@render group?.(g)}</div></div>
    {/each}
  </div>
</div>

<style>
  .box { height: 100%; min-height: 0; overflow: auto; scroll-padding-top: var(--head); overscroll-behavior: contain; overflow-anchor: none; position: relative; font-variant-numeric: tabular-nums; }
  .box:focus-visible { outline-offset: -2px; }
  .header { position: sticky; top: 0; z-index: 1; background: var(--panel-2); }
  .all { position: relative; contain: strict; }
  .window { will-change: transform; }
  .row { contain: strict; }
  .group { position: absolute; left: 0; pointer-events: none; }
  .group > div { position: sticky; top: var(--head); }
</style>
