<script lang="ts" module>
  /** The room of the stages as it was last, in rem. The page is built anew for every game, and its window is the same one. */
  let roomBefore = { width: 0, height: 0 };
</script>

<script lang="ts">
  // The page the app opens for: every pool in a strip, and the chosen one on its stage, in one window without scrolling.
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { below, beside, castOf, heightOf, isUpright, openPools, roomOf, stagesOf } from '../../lib/domain/stage';
  import type { PoolKey } from '../../lib/backend/types.gen';
  import { followPointer } from '../../lib/motion';
  import { catalog, library, prefs, scenery, session } from '../../lib/state';
  import { fetchAhead, leaveBehind, Tabs } from '../../lib/ui';
  import Begin from './Begin.svelte';
  import type { Counted } from './counted';
  import PoolStage from './PoolStage.svelte';
  import PoolTab from './PoolTab.svelte';
  import { sized } from './sized';

  const running = $derived(catalog.running ?? []);
  /** Until it is known who is on nobody stands on the stage, so that nobody has to leave it again. */
  const told = $derived(Boolean(catalog.running || catalog.error));
  /** Somebody without a saved pull sees who is on, and how to begin. */
  const fresh = $derived(!session.account?.pull_count);
  const known = $derived(fresh ? null : library.pity);
  const loading = $derived(!fresh && !library.pity && !library.error);
  const pools = $derived(known ?? openPools(catalog.pools, catalog.running).map(({ key, label }) => ({ pool: key, label })));
  const stages = $derived(stagesOf(pools, running, catalog.upcoming ?? []));
  const countedOf = (i: number): Counted => (known ? { kind: 'known', pity: known[i] } : { kind: loading ? 'coming' : 'none' });
  const tabs = $derived(pools.map(({ pool, label }, i) => ({ id: pool, label, stage: stages[i], counted: countedOf(i) })));
  /** The last 5★ that came out of a pool, by their ids, the newest first. */
  const cameFrom = (i: number): string[] => known?.[i]?.recent_fives.map((five) => five.item_id) ?? [];
  /** Who stands on a stage: everybody who is on, and otherwise the last one that came. */
  const standOn = (i: number): string[] => (stages[i]?.featured.length ? stages[i].featured.map(({ id }) => id) : cameFrom(i).slice(0, 1));

  const chosen = $derived.by(() => {
    const at = (pool: PoolKey | undefined) => pools.findIndex((p) => p.pool === pool);
    return Math.max(0, at(prefs.poolOf[session.game]) < 0 ? at('character') : at(prefs.poolOf[session.game]));
  });
  /** The pools that have no room in the strip for who is on. One of them is enough, and none shows it. */
  const crowded = new SvelteSet<PoolKey>();
  const roomIn = (pool: PoolKey) => (enough: boolean) => { if (enough) crowded.delete(pool); else crowded.add(pool); };
  const choose = (pool: PoolKey) => { prefs.poolOf[session.game] = pool; };
  /** Chooses a stage beside the chosen one. It leaves its place then, and focus with it goes to its tab. */
  async function bring(pool: PoolKey) {
    choose(pool);
    await tick();
    document.getElementById(`pool-stage-tab-${pool}`)?.focus();
  }

  const casts = $derived(stages.map((stage, i) => castOf(session.game, stage, !known || cameFrom(i).length > 0)));
  /** The room of the stages, in rem. Where it is much higher than wide they stand under each other. */
  let room = $state.raw(roomBefore);
  const upright = $derived(isUpright(room));
  /** How high the stages are, in rem. In a narrow window that can be more than their room and the edge of the page under it, `--space-5`.
   * Then the page scrolls. */
  let high = $state.raw(0);
  const scrolls = $derived(high > room.height + 1.5);
  const row = $derived(told && stages.length ? (upright ? below : beside)(casts, chosen, room) : []);
  /** What a stage takes of that room, next to the others. */
  const share = (i: number, aside = false) => (upright ? heightOf : roomOf)(casts[i], { ...room, aside });

  followPointer(); // the art leans that way

  /** Who stands where. When that changes, those who leave melt away in the place they had. */
  let floor = $state.raw<HTMLElement>(), melt: (() => void) | undefined;
  const cast = $derived([fresh, tabs[chosen]?.id, ...tabs.map((_, i) => standOn(i).join())].join('|'));
  $effect.pre(() => { void cast; melt = untrack(() => floor && leaveBehind(floor)); });
  $effect(() => { void cast; melt?.(); melt = undefined; });

  /** The light has the colours of who stands on the stage. Until that is known it stays as it is. */
  const onStage = $derived(tabs.length && catalog.running ? standOn(chosen).join(' ') : null);
  $effect(() => (onStage === null ? undefined : scenery.stage(onStage.split(' ').filter(Boolean))));

  /** Everybody the pools of this game show, those on the stage first: nobody then waits for a picture when the pool changes. */
  const everybody = $derived(told && !loading && tabs.length
    ? [chosen, ...tabs.keys()].map((i) => ({ large: standOn(i), small: [...cameFrom(i).slice(0, 6), ...stages[i].fours] })) : []);
  $effect(() => {
    const coming = (large: boolean) => (id: string) => ({ item: catalog.itemById(id), large });
    return fetchAhead([...everybody.flatMap((pool) => pool.large.map(coming(true))), ...everybody.flatMap((pool) => pool.small.map(coming(false)))]);
  });
</script>

<div class="overview">
  {#if tabs.length}
    <div class={['strip', { many: tabs.length > 4, faceless: crowded.size }]}>
      <Tabs label="Banners of {session.info.name}" {tabs} selected={tabs[chosen].id} onselect={choose} controls="pool-stage">
        {#snippet tab(it)}<PoolTab label={it.label} stage={it.stage} counted={it.counted} onroom={roomIn(it.id)} />{/snippet}
      </Tabs>
    </div>
    <!-- The room there is, which the stages do not change by being higher than it. -->
    <div class="room" {@attach sized((width, height) => { room = roomBefore = { width, height }; })}>
      <div class={['stages', { upright }]} bind:this={floor} {@attach sized((_, height) => { high = height; })}>
        <!-- Always the same stage, so that its pictures change into the next ones and the dial runs on from where it is. -->
        <div class="chosen" id="pool-stage" role="tabpanel" aria-labelledby="pool-stage-tab-{tabs[chosen].id}" style:--room={share(chosen)}>
          <PoolStage stage={tabs[chosen].stage} counted={tabs[chosen].counted} {told} {scrolls} instead={fresh ? begin : undefined} />
        </div>
        {#each row.slice(1) as i (tabs[i].id)}
          <section aria-label={tabs[i].label} style:--room={share(i, true)} style:max-width={upright ? null : `${room.height * 1.15}rem`}>
            <PoolStage stage={tabs[i].stage} counted={tabs[i].counted} {told} aside={{ title: tabs[i].label, choose: () => bring(tabs[i].id) }} />
          </section>
        {/each}
      </div>
    </div>
  {/if}
</div>
{#snippet begin()}<Begin />{/snippet}

<style>
  .overview { display: grid; grid-template-rows: auto minmax(0, 1fr); gap: var(--space-3); height: 100%; }
  /* The pools share the strip evenly, before anything is known of them but their names. One that is always open has neither a
     rate-up nor a time, so it takes no more than it needs. */
  .strip :global([role=tab]) { flex: 1 1 0; min-width: min-content; max-width: 27rem; }
  .strip :global([role=tab]:has(.fixed)) { flex: none; }
  /* Closer together where the window is narrow, or so low that every line counts. */
  @container page (width < 56rem) or (height < 36rem) {
    .overview { gap: var(--space-2); }
    .strip { --size: 2.25rem; --tab-inner: var(--space-2); --tab-padding: var(--space-1) var(--space-2); }
  }
  @container page (width < 86rem) { .many { --size: 2.25rem; --tab-padding: var(--space-1) 0.375rem; } }
  /* Six pools with the longest names and words there are, both collaborations of Star Rail among them, take 67rem with those sizes and
     58rem with these. */
  @container page (width < 67rem) { .many { --size: 2rem; --tab-inner: 0.375rem; --tab-padding: var(--space-1); } }

  /* From 960 by 504 up it is one screen. In less the stage keeps the height it needs, and the page scrolls. */
  /* A stage that has no height of its own to ask about (`PoolStage`) asks for this room instead: it has the same name. */
  .room { container: stage / size; min-width: 0; min-height: 0; }
  .stages { position: relative; isolation: isolate; display: flex; gap: var(--space-6); height: 100%; min-height: 21rem; }
  @container page (width < 44rem) { .strip { --size: 2rem; --tab-padding: var(--space-1) 0.375rem; } }
  .chosen, section { flex: var(--room) 1 0; min-width: 0; min-height: 0; }
  .upright { flex-direction: column; }
  /* What `heightOf` counts on, whatever the stage under it leaves of the height: the dial under the art, and a line for every banner. */
  .upright .chosen { --under: 1; --lines: 1; }
  @container page (width < 46rem) and (height < 80rem) {
    .stages { height: auto; min-height: 100%; }
    .chosen { display: grid; grid-template-columns: minmax(0, 1fr); min-height: auto; }
  }
</style>
