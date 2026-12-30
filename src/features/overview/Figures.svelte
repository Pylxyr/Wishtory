<script lang="ts" module>
  /** The room that the names of each stage had last, in rem. The page is built anew for every game: to measure first and set the
   * names after that would lay it out twice, in the one frame there is for it. */
  const roomsBefore = new Map<string, { height: number; rooms: number[] }>();
</script>

<script lang="ts">
  // Who stands on a stage, unboxed and large, with the name under each, then the banner and how long it still runs. Without a
  // banner it is the last 5★ that came out of this pool, and where the banners take long to come the emblem of the game.
  import { untrack } from 'svelte';
  import type { FiveStar } from '../../lib/backend/types.gen';
  import { pullsTaken } from '../../lib/domain/pity';
  import { alwaysOpen, castOf, groupsOf, inLines, isThing, type Stage } from '../../lib/domain/stage';
  import { leans } from '../../lib/motion';
  import { catalog, clock, session } from '../../lib/state';
  import { Art, Ranked } from '../../lib/ui';
  import { setNames } from './fit';
  import { nameOf } from './names';
  import { sized } from './sized';
  import { nextWords, stageTime, untilWords } from './words';

  interface Props {
    stage: Stage;
    /** It is known who is on. */
    told: boolean;
    /** The last 5★ of the pool, for when nothing is on. */
    last: FiveStar | null;
    /** Of the names, as headings: 3 under the name of a pool. */
    level: 2 | 3;
  }
  let { stage, told, last, level }: Props = $props();

  const lean = leans(6);
  const poolName = $derived(catalog.pools.find((pool) => pool.key === stage.pool)?.label);
  const faces = $derived(stage.featured.length ? stage.featured.map(({ id }) => ({ id, name: nameOf(id) }))
    : [{ id: (told && last?.item_id) || '', name: (told && last?.name) || '' }]);
  const groups = $derived(groupsOf(stage.featured)), cast = $derived(castOf(session.game, stage));
  /** Where a face stands in a tall window, which gives each banner a line of its own. 60 can be shared by 1 to 5. */
  const spots = $derived(groups.flatMap(({ count }, line) =>
    Array.from({ length: count }, (_, i) => ({ line: line * 3 + 1, col: (i * 60) / count + 1, span: 60 / count }))));
  const where = $derived(`${session.game}|${stage.pool}|${level}`);
  /** The names are as large as the narrowest place allows, or as the height does; all in rem. */
  let { height, rooms } = $state(untrack(() => roomsBefore.get(where)) ?? { height: Infinity, rooms: [] });
  $effect(() => { roomsBefore.set(where, { height, rooms: [...rooms] }); });
  const places = $derived(faces.map(({ name }, i) => ({ name, room: rooms[i] || Infinity })));
  const names = $derived(setNames(session.game, places, height < 24 ? 'h3' : 'h2'));
  const next = $derived(nextWords(stage.next, clock.now, (id) => catalog.itemById(id)?.name));
</script>

{#snippet time(end: number)}<b class="time">{stageTime(end - clock.now)}</b> <span class="until">{untilWords(end, clock.now)}</span>{/snippet}

<div class={['figures', { crowd: faces.length > 2, split: inLines(cast), things: isThing(cast), hung: cast.kind === 'framed' || cast.kind === 'print', square: cast.kind === 'print' }]}
  {@attach sized((_, high) => { height = high; })}
  style:--faces={faces.length} style:--groups={groups.length} style:--name-size="var(--size-{names.size})">
  <!-- By place, not by person: the picture in a place changes into the next one. -->
  {#each faces as face, i (told ? i : -1)}
    <div class={['face', { waiting: !told }]} {@attach sized((width) => { rooms[i] = width; })}
      style:--line={spots[i]?.line} style:--col={spots[i]?.col} style:--span={spots[i]?.span}>
      <div class="place" {@attach lean}><Art id={face.id} name={face.name} /></div>
      {#if face.name}
        <svelte:element this={`h${level}`} class="who">{#each names.lines[i] as line, l (l)}{l ? ' ' : ''}<span>{line}</span>{/each}</svelte:element>
      {/if}
    </div>
  {/each}
  {#each groups as { banner, from, count }, line (banner.id)}
    <p class="banner" style:--from={from + 1} style:--count={count} style:--line={line * 3 + 3}>
      {#if banner.name !== poolName}<span class="name">{banner.name}</span>{/if}
      {#if !stage.sameEnd && banner.end !== null}{@render time(banner.end)}{/if}
    </p>
  {/each}
  {#if told && !groups.length && last}
    <p class="banner"><span class="name"><Ranked text={`Your last ${session.info.r5} here, after ${pullsTaken(last.pity, last.at_least)}`} /></span></p>
  {/if}
  <p class="below">
    {#if stage.ends !== null}{#if stage.sameEnd}<span class="end">{@render time(stage.ends)}</span>{/if}
    {:else if catalog.running && !stage.runs}<b class="time">{alwaysOpen(stage.pool) ? 'Always open' : 'No banner now'}</b>{/if}
    {#if next}<span class="next">{next}</span>{/if}
  </p>
</div>

<style>
  .figures {
    --reach: min(12cqw, var(--gutter) - 6px); /* into the edge of the page, as far as the lean leaves it */
    /* `--art` is the least height of the art, on a stage that is as high as what stands on it */
    display: grid; grid-template: minmax(var(--art, 0px), var(--high, 1fr)) repeat(3, auto) / repeat(var(--faces), minmax(0, 1fr)); height: 100%; min-width: 0;
  }
  .face { display: grid; grid-row: 1 / span 2; grid-template-rows: subgrid; min-width: 0; }
  .waiting { animation: appear var(--calm) var(--ease-out) 800ms backwards; }
  @keyframes appear { from { opacity: 0; } }
  /* The art leans toward the pointer, at most six pixels, and does not step on its name then. */
  .place { min-width: 0; min-height: 0; padding-bottom: var(--space-2); }
  .crowd { --stretch: 2.3; } /* many stand close, like on a poster, and as high as there is room */
  .things .place { padding: var(--space-2); } /* light cones have a frame of their own, and must not touch */
  /* What stands has the ground under it. A light cone, which is framed, and a W-Engine, which is round, hang in the middle, with their
     names and their time, like the dial beside them. On the ground a W-Engine would lie under half a stage of nothing where it is narrow. */
  .hung { --art: 0px; --high: max-content; align-content: center; }
  .hung .place { justify-self: stretch; align-self: end; aspect-ratio: 5 / 7; max-height: var(--framed-most, 100%); }
  .square .place { aspect-ratio: 1; }
  /* What takes one line stands under the middle of the figure; the lines of what takes more begin at one edge. */
  .who {
    position: relative; top: var(--display-shift); place-self: end center; padding: 0 var(--space-1);
    font: var(--display-weight) var(--name-size) / 1.2 var(--font-display);
  }
  .who span { display: block; }
  p { justify-self: center; display: grid; justify-items: center; padding: 0 var(--space-2); }
  .banner { grid-area: 3 / var(--from, 1) / auto / span var(--count, 1); font-size: var(--size-small); color: var(--muted); }
  .below { grid-row: 4; grid-column: 1 / -1; }
  .time { color: var(--text); font-size: var(--size-h3); }
  .next, .until { color: var(--muted); font-size: var(--size-small); }
  .end { display: flex; flex-wrap: wrap; justify-content: center; align-items: baseline; column-gap: var(--space-2); }
  @container stage (height < 40rem) { .time { font-size: var(--size-body); } }
  /* A window much taller than wide has room above them: they get larger, and every banner a line of its own. */
  @container style(--lines: 1) {
    .figures { --stretch: 2; }
    .split { --stretch: 1.8; grid-template: repeat(var(--groups), minmax(var(--art, 0px), var(--high, 1fr)) auto auto) auto / repeat(60, minmax(0, 1fr)); }
    .split .face { grid-area: var(--line) / var(--col) / span 2 / span var(--span); }
    .split .banner { grid-area: var(--line) / 1 / auto / -1; margin-bottom: var(--space-3); }
    .split .below { grid-row: auto; }
  }
  /* Captions go first where it is low, or where many share a narrow line. */
  @container stage (width < 40rem) { .crowd .name { display: none; } }
  @container stage (height < 27rem) { .name, .next { display: none; } }
  @container stage (height < 27rem) and (width < 40rem) { .until { display: none; } } /* it would need a line of its own */
</style>
