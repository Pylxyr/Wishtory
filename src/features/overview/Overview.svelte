<script lang="ts">
  // The page the app opens for: every pool in a strip, and the chosen one on its stage, in one window without scrolling.
  import { tick } from 'svelte';
  import { artUrls } from '../../lib/domain/art';
  import { below, beside, castOf, heightOf, isUpright, openPools, roomOf, stagesOf } from '../../lib/domain/stage';
  import type { PoolKey } from '../../lib/backend/types.gen';
  import { motionOn } from '../../lib/motion';
  import { measureArt } from '../../lib/scene';
  import { catalog, library, pictures, prefs, rem, scenery, session } from '../../lib/state';
  import { Tabs } from '../../lib/ui';
  import Begin from './Begin.svelte';
  import PoolStage from './PoolStage.svelte';
  import PoolTab from './PoolTab.svelte';

  const running = $derived(catalog.running ?? []);
  /** Somebody without a saved pull sees who is on, and how to begin. */
  const fresh = $derived(!session.account?.pull_count);
  const known = $derived(fresh ? null : library.pity);
  const pools = $derived(known ?? openPools(catalog.pools, running).map(({ key, label }) => ({ pool: key, label })));
  const stages = $derived(stagesOf(pools, running, catalog.upcoming ?? []));
  const tabs = $derived(pools.map(({ pool, label }, i) => ({ id: pool, label, stage: stages[i], pity: known?.[i] ?? null })));

  const chosen = $derived.by(() => {
    const at = (pool: PoolKey | undefined) => pools.findIndex((p) => p.pool === pool);
    return Math.max(0, at(prefs.poolOf[session.game]) < 0 ? at('character') : at(prefs.poolOf[session.game]));
  });
  const choose = (pool: PoolKey) => { prefs.poolOf[session.game] = pool; };
  /** Chooses a stage beside the chosen one. It leaves its place then, and focus with it goes to its tab. */
  async function bring(pool: PoolKey) {
    choose(pool);
    await tick();
    document.getElementById(`pool-stage-tab-${pool}`)?.focus();
  }

  let clientWidth = $state(0), clientHeight = $state(0);
  const casts = $derived(stages.map((stage) => castOf(session.game, stage)));
  /** The room of the stages, in rem. Where it is much higher than wide they stand under each other. */
  const room = $derived({ width: clientWidth / rem.px, height: clientHeight / rem.px });
  const upright = $derived(isUpright(room));
  const row = $derived(stages.length ? (upright ? below : beside)(casts, chosen, room) : []);
  /** What a stage takes of that room, next to the others. */
  const share = (i: number, aside = false) => (upright ? heightOf(casts[i], room.width, aside) : roomOf(casts[i], room.height, aside));

  /** Where the pointer is, from -1 to 1 across the window. The art leans that way. */
  let lean = $state.raw({ x: 0, y: 0 });
  function follow({ pointerType, clientX, clientY }: PointerEvent) {
    if (pointerType === 'mouse' && motionOn()) lean = { x: (clientX / innerWidth) * 2 - 1, y: (clientY / innerHeight) * 2 - 1 };
  }

  /** The light on the stage has the colours of who stands on it: of the first two, or both of the one that is there. */
  const onStage = $derived.by(() => {
    const tab = tabs[chosen];
    const ids = tab?.stage.featured.map((f) => f.id) ?? [], last = tab?.pity?.recent_fives[0];
    return (ids.length ? ids : last ? [last.item_id] : []).slice(0, 2).map((id) => pictures.best(artUrls(catalog.itemById(id)))).filter((url) => url !== null).join(' ');
  });
  $effect(() => {
    if (!tabs.length || !catalog.running) return;
    const game = session.game, urls = onStage.split(' ').filter(Boolean);
    let left = false;
    void Promise.all(urls.map(measureArt)).then((all) => {
      if (left) return;
      const [one, two] = all.filter((art) => art !== null);
      scenery.light(game, one ? [one.hues[0], (two ?? { hues: [one.hues[1]] }).hues[0]] : null);
    });
    return () => { left = true; };
  });
</script>

<svelte:window onpointermove={follow} />
<svelte:document onpointerleave={() => { lean = { x: 0, y: 0 }; }} />

<div class="overview">
  {#if tabs.length}
    <div class={['strip', { many: tabs.length > 4 }]}>
      <Tabs label="Banners of {session.info.name}" {tabs} selected={tabs[chosen].id} onselect={choose} controls="pool-stage">
        {#snippet tab(it)}<PoolTab label={it.label} stage={it.stage} pity={it.pity} loading={!fresh && !library.error} />{/snippet}
      </Tabs>
    </div>
    <div style:--lean-x={lean.x} style:--lean-y={lean.y} class={['stages', { upright, crowd: casts[chosen].faces > 2, fresh }]} bind:clientWidth bind:clientHeight>
      <!-- Always the same stage, so that its pictures change into the next ones and the dial runs on from where it is. -->
      <div class="chosen" id="pool-stage" role="tabpanel" aria-labelledby="pool-stage-tab-{tabs[chosen].id}" style:--room={share(chosen)}>
        <PoolStage stage={tabs[chosen].stage} pity={tabs[chosen].pity} instead={fresh ? begin : undefined} />
      </div>
      {#each row.slice(1) as i (tabs[i].id)}
        <section aria-label={tabs[i].label} style:--room={share(i, true)} style:max-width={upright ? null : `${room.height * 1.15}rem`}>
          <PoolStage stage={tabs[i].stage} pity={tabs[i].pity} aside={{ title: tabs[i].label, choose: () => bring(tabs[i].id) }} />
        </section>
      {/each}
    </div>
  {/if}
</div>
{#snippet begin()}<Begin />{/snippet}

<style>
  .overview { display: grid; grid-template-rows: auto minmax(0, 1fr); gap: var(--space-3); height: 100%; }
  /* Closer together where the window is narrow, or so low that every line counts. */
  @container page (width < 56rem) or (height < 36rem) { .overview { gap: var(--space-2); } .strip { --size: 2.25rem; --tab-inner: var(--space-2); --tab-padding: var(--space-1) var(--space-2); } }
  @container page (width < 86rem) { .many { --size: 2.25rem; --tab-padding: var(--space-1) 0.375rem; } }
  @container page (width < 56rem) { .many { --size: 2rem; --tab-inner: 0.375rem; } }

  /* From 960 by 504 up it is one screen. In less the stage keeps the height it needs, and the page scrolls. */
  .stages { display: flex; gap: var(--space-6); min-height: 21rem; }
  @container page (width < 44rem) { .strip { --size: 2rem; --tab-padding: var(--space-1) 0.375rem; } }
  @container page (width < 46rem) { .crowd { min-height: 36rem; } }
  @container page (width < 33rem) { .stages { min-height: 58rem; } }
  @container page (width < 46rem) { .fresh { min-height: 48rem; } }
  .chosen, section { flex: var(--room) 1 0; min-width: 0; min-height: 0; }
  .upright { flex-direction: column; }
</style>
