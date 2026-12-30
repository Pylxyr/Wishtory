<script lang="ts">
  // One face on a shelf: the picture stands on the ledge, and what it is stands under it. A 4★ has no name here: the stage says it.
  import type { OwnedItem } from '../../lib/backend/types.gen';
  import { copyLabel, rankLabel } from '../../lib/domain/games';
  import { session } from '../../lib/state';
  import { ItemIcon } from '../../lib/ui';
  import Ledge from './Ledge.svelte';
  import Marks from './Marks.svelte';
  import { copyWords } from './words';

  interface Props {
    item: OwnedItem;
    /** Its number, counted through the whole wall. */
    at: number;
    chosen: boolean;
  }
  let { item, at, chosen }: Props = $props();
  const label = $derived(copyLabel(session.game, item.kind, item.count));
  const letter = $derived(item.kind === 'bangboo' ? null : session.info.copies[item.kind].letter);
</script>

<button type="button" role="option" class={['face', { chosen, five: item.rank === 5 }]} data-at={at} aria-selected={chosen} tabindex={chosen ? 0 : -1} data-takes-focus={chosen || undefined}
  aria-label="{item.name}, {rankLabel(session.game, item.rank)}, {copyWords(session.game, item.kind, item.count)}">
  <span class="picture">
    <span class="plate"></span>
    <span class="frame cut"></span>
    <ItemIcon id={item.item_id} name={item.name} kind={item.kind} rank={item.rank} size="place" />
  </span>
  <Ledge rank={item.rank} {label} />
  {#if item.rank === 5}<span class="name">{item.name}</span>{/if}
  <!-- The first copy goes without saying. -->
  {#if item.count > 1}<span class="copies">{#if label && !letter}<Marks kind={item.kind} {label} />{:else}{label?.short ?? `×${item.count}`}{/if}</span>{/if}
</button>

<style>
  /* Blocks and no grids: with a grid in a grid in the shelf's own, 300 faces took three times as long to lay out. */
  .face { --wash: var(--purple); display: block; width: 100%; text-align: left; scroll-margin: var(--space-7) 0 var(--space-4); }
  .five { --wash: var(--gold-bright); }
  .face:last-child { --on: 200vw; } /* the ledge ends where the wall does, not after the last face */
  /* It stands on the ledge, so it comes closer from there. */
  .picture { position: relative; display: block; isolation: isolate; transform-origin: 50% 100%; transition: transform var(--quick) var(--ease-out); }
  @media (hover: hover) and (pointer: fine) { :global(:root[data-motion='on']) .face:hover .picture { transform: scale(1.04); } }
  .face:active .picture, :global(:root[data-motion='on']) .face:active .picture { transform: scale(0.97); }
  /* The light comes from the ledge. `--rises`: how far a head stands out above its plate. */
  .plate, .frame { position: absolute; z-index: -1; inset: var(--rises, 0%) 0 0; border-radius: var(--corner) var(--corner) 0 0; }
  .plate { background: linear-gradient(to top, color-mix(in srgb, var(--wash) 50%, transparent), color-mix(in srgb, var(--wash) 14%, transparent)); }
  .picture > :global(.icon) { border: 0; border-radius: var(--corner) var(--corner) 0 0; background: none; }
  /* Around the picture and behind it: it stands out from the backdrop, whatever colours the picture has, and a head rises over it. */
  /* Light Cones have no cut, and a shape around them that cuts nothing stopped the first way along them for 200 ms. */
  :global([data-game='star_rail'] .character) :is(.picture > :global(.icon), .plate) { clip-path: polygon(0 0, calc(100% - var(--cut-tile)) 0, 100% var(--cut-tile), 100% 100%, 0 100%); }
  .frame { inset: calc(var(--rises, 0%) - 3px) -3px 0; border-radius: calc(var(--corner) + 3px) calc(var(--corner) + 3px) 0 0; --surface: transparent; --edge: var(--accent); --cut: var(--cut-tile, 0px); --stroke: 3px; display: none; }
  .chosen .frame { display: block; }
  .chosen .plate { background: color-mix(in srgb, var(--accent) 34%, transparent); }
  .name { display: block; margin-top: var(--space-2); font: var(--display-weight) var(--size-small) / 1.2 var(--font-display); overflow-wrap: anywhere; }
  :global([data-game='zenless']) .name { margin-right: -0.375rem; font: 600 0.8125rem / 1.3 var(--font-body); } /* its display letters are too wide for a face */
  :global([data-game='star_rail']) .name { margin-right: -0.5rem; font-size: 0.8125rem; } /* "Remembrance" is wider than a Light Cone's */
  .copies { display: block; margin-top: var(--space-1); color: var(--gold); font-size: var(--size-small); font-weight: 600; line-height: 1.3; --marks: 0.75rem; }
  .face:focus-visible { outline: none; }
  .face:focus-visible .picture { outline: 2px solid var(--accent); outline-offset: 3px; border-radius: var(--corner) var(--corner) 0 0; }
</style>
