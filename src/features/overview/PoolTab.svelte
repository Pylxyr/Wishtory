<script lang="ts">
  // One pool in the strip: how far, whether the next 5★ is guaranteed, who is on and for how long.
  import type { Attachment } from 'svelte/attachments';
  import { counterOf } from '../../lib/domain/dial';
  import { guaranteeWords } from '../../lib/domain/outcome';
  import { alwaysOpen, type Stage } from '../../lib/domain/stage';
  import { catalog, clock, session } from '../../lib/state';
  import { ItemIcon, MiniDial, Skeleton } from '../../lib/ui';
  import type { Counted } from './counted';
  import { nameOf } from './names';
  import { shortPool, timeLeft } from './words';

  interface Props {
    label: string; stage: Stage; counted: Counted;
    /** Told before it is painted, and whenever it changes: whether there is room for who is on beside the rest. */
    onroom: (enough: boolean) => void;
  }
  let { label, stage, counted, onroom }: Props = $props();
  const pity = $derived(counted.kind === 'known' ? counted.pity : null);
  const words = $derived(pity && guaranteeWords(session.game, pity));
  const when = $derived(stage.ends !== null ? timeLeft(stage.ends - clock.now) : alwaysOpen(stage.pool) ? 'Always open' : catalog.running && !stage.runs ? 'No banner now' : null);

  let known = $state.raw<HTMLElement>();
  /** The browser has put the faces on the second line when they found no room on the first one, so only that is asked. */
  const tellsRoom: Attachment<HTMLElement> = (faces) => {
    const beside = known, pool = faces.parentElement;
    if (!beside || !pool) return;
    const observer = new ResizeObserver(() => onroom(faces.offsetTop < beside.offsetTop + beside.offsetHeight / 2)); // whole pixels: at its end the two lines can seem to touch
    for (const part of [pool, beside, faces]) observer.observe(part);
    return () => { observer.disconnect(); onroom(true); };
  };
</script>

<span class={['pool', { fixed: alwaysOpen(stage.pool) }]}>
  <span class="known" bind:this={known}>
    {#if pity}<MiniDial {...counterOf(pity)} hard={pity.hard_pity} soft={pity.soft_pity} />
    {:else if counted.kind === 'coming'}<span class="dial"><Skeleton height="100%" /></span>{/if}
    <span class="words">
      <b>{shortPool(label)}</b>
      <span class="facts">
        {#if words}<span class={words.tone || 'plain'}>{words.short}</span>{/if}
        {#if when}<span class="when">{when}</span>{/if}
      </span>
    </span>
  </span>
  {#if stage.featured.length}
    <span class="faces" {@attach tellsRoom}>
      {#each stage.featured as { id } (id)}<ItemIcon {id} name={nameOf(id)} rank={5} size={2} alone />{/each}
    </span>
  {/if}
</span>

<style>
  /* A tab is as wide as its place in the strip, whatever comes to stand in it (see `.strip` in `Overview`): nobody clicks on a tab
     that moves away. What finds no room goes to a second line, and that one is not shown: the faces first, which stand on the stage
     as well, then the time where something else tells how it is with the pool. Nothing is ever shown in part. */
  .pool {
    display: flex; flex: 1; flex-wrap: wrap; align-items: center; column-gap: var(--tab-inner, var(--space-3)); min-width: 0;
    height: max(var(--size, 3rem), 2.5rem); overflow: clip; transition: transform var(--quick) var(--ease-out);
  }
  :global([role=tab]:active) .pool { transform: scale(0.97); }
  .known { display: flex; align-items: center; column-gap: inherit; height: 100%; }
  .dial { flex: none; width: var(--size, 3rem); height: var(--size, 3rem); border-radius: 50%; overflow: hidden; }
  .words { display: grid; gap: 0.125rem; color: var(--text); line-height: 1.25; white-space: nowrap; }
  .facts { display: flex; flex-wrap: wrap; column-gap: var(--space-3); height: 1.25em; overflow: clip; font-size: var(--size-small); }
  .gold { font-weight: 600; }
  .when { color: var(--muted); }
  .faces { display: flex; gap: var(--space-1); }
  /* All pools show their faces or none does: where one has no room for them (`Overview`), the others put them on that line too. */
  :global(.faceless) .faces { translate: 0 4rem; }
  @container page (width < 67rem) { :global(.many) { .fixed .when { display: none; } b { font-size: var(--size-small); } } }
  /* In less than that a second row says all of it, where the window is high enough for one. Where it is not, the names alone decide how
     wide a tab has to be, and what finds no room under them goes to the line that is not shown, as a whole. Under 44rem the page
     scrolls whatever the strip takes. */
  @container page (44rem <= width < 58rem) and (height < 36rem) {
    :global(.many) {
      .faces { display: none; }
      .known, .words { flex: 1; }
      .facts { width: 0; min-width: 100%; }
      /* A line is never left empty, so without this the first word would stay on it, cut off. */
      .facts::before { content: ''; height: 100%; margin-right: calc(-1 * var(--space-3)); }
    }
  }
  @container page (width < 44rem) { b { font-size: var(--size-small); } }
</style>
