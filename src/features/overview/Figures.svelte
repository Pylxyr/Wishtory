<script lang="ts">
  // Who stands on a stage, unboxed and large, with the name under each, then the banner and how long it still runs. Without a
  // banner it is the last 5★ that came out of this pool.
  import type { FiveStar } from '../../lib/backend/types.gen';
  import { artShape } from '../../lib/domain/art-shape';
  import { groupsOf, type Stage } from '../../lib/domain/stage';
  import { duration } from '../../lib/domain/time';
  import { catalog, clock, session } from '../../lib/state';
  import { Art } from '../../lib/ui';
  import { nextWords } from './words';

  interface Props { stage: Stage; /** The last 5★ of the pool, for when nothing is on. */ last: FiveStar | null }
  let { stage, last }: Props = $props();

  const nameOf = (id: string) => catalog.itemById(id)?.name;
  const faces = $derived(stage.featured.length ? stage.featured.map(({ id }) => ({ id, name: nameOf(id) ?? `New ${session.info.r5}` }))
    : last ? [{ id: last.item_id, name: last.name }] : []);
  const groups = $derived(groupsOf(stage.featured));
  const next = $derived(nextWords(stage.next, clock.now, nameOf));
</script>

<div class={['figures', { crowd: faces.length > 2, split: groups.length > 1 }]} style:--faces={faces.length}>
  {#each faces as face, i (i)}
    <div class="face">
      <div class="place"><Art id={face.id} name={face.name} /></div>
      <h2>{face.name}</h2>
    </div>
  {/each}
  {#each groups as { banner, from, count } (banner.id)}
    <p class="banner" style:grid-column="{from + 1} / span {count}">
      <span class="name">{banner.name}</span>
      {#if !stage.sameEnd}<b class="time">{duration(banner.end - clock.now)} left</b>{/if}
    </p>
  {/each}
  <p class="below">
    {#if stage.ends !== null && stage.sameEnd}<b class="time">{duration(stage.ends - clock.now)} left</b>{/if}
    {#if next}<span class="next">{next}</span>{/if}
  </p>
</div>

<style>
  .figures {
    display: grid; grid-template: minmax(0, 1fr) repeat(3, auto) / repeat(var(--faces), minmax(0, 1fr)); height: 100%; min-width: 0;
    text-align: center;
  }
  .face { display: grid; grid-row: 1 / span 2; grid-template-rows: subgrid; min-width: 0; }
  .place { min-width: 0; min-height: 0; }
  h2 { padding: 0 var(--space-1); }
  p { justify-self: center; display: grid; justify-items: center; padding: 0 var(--space-2); text-wrap: balance; }
  .banner { grid-row: 3; font-size: var(--size-small); color: var(--muted); }
  .below { grid-row: 4; grid-column: 1 / -1; }
  .time { color: var(--text); font-size: var(--size-h3); }
  .next { color: var(--muted); font-size: var(--size-small); }
  @container stage (width < 60rem) or (height < 40rem) { .crowd h2 { font-size: var(--size-h3); } }
  @container stage (height < 40rem) { .time { font-size: var(--size-body); } }
  /* Captions go first where it is low. */
  @container stage (height < 27rem) { .name, .next { display: none; } h2 { font-size: var(--size-h3); } .crowd h2 { font-size: var(--size-body); } }
</style>
