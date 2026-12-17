<script lang="ts">
  import type { BannerPity, FiveStar, FourStar } from '../lib/types';
  import { app } from '../lib/state.svelte';
  import { api, asError } from '../lib/api';
  import { elementOf } from '../lib/icons';
  import PullIcon from './PullIcon.svelte';

  let { p }: { p: BannerPity } = $props();
  const outcome = { win: 'Won 50/50', loss: 'Lost 50/50', guaranteed: 'Guaranteed' } as const;

  // get_pity carries only the newest pulls of a banner; "Show all" asks the core for the rest.
  const FIVES_SHOWN = 12;
  const FOURS_SHOWN = 12;
  let allFives = $state<FiveStar[] | null>(null);
  let allFours = $state<FourStar[] | null>(null);
  let openFives = $state(false);
  let openFours = $state(false);
  $effect(() => {
    void p.banner;
    void app.account?.uid;
    allFives = allFours = null;
    openFives = openFours = false;
  });
  const fives = $derived([...(allFives ?? p.recent_fives)].reverse());
  const fours = $derived([...(allFours ?? p.recent_fours)].reverse());
  const shownFives = $derived(openFives ? fives : fives.slice(0, FIVES_SHOWN));
  const shownFours = $derived(openFours ? fours : fours.slice(0, FOURS_SHOWN));
  const moreFives = $derived(p.five_stars > FIVES_SHOWN);
  const moreFours = $derived(p.four_stars > FOURS_SHOWN);

  async function expand(rank: 4 | 5) {
    const acc = app.account;
    if (!acc) return;
    try {
      if (rank === 5) {
        if (!openFives && allFives === null && p.five_stars > p.recent_fives.length) allFives = (await api.getBannerPulls(acc.game, acc.uid, p.banner, 5)).fives;
        openFives = !openFives;
      } else {
        if (!openFours && allFours === null && p.four_stars > p.recent_fours.length) allFours = (await api.getBannerPulls(acc.game, acc.uid, p.banner, 4)).fours;
        openFours = !openFours;
      }
    } catch (e) {
      app.toast(asError(e).message, 'err');
    }
  }
</script>

<section class="panel detail" aria-label="{p.label} history">
  {#key p.banner}
    <div class="pop">
      <div class="dhead">
        <h2>{p.label}</h2>
        <dl class="stats">
          <div><dt class="label">Pulls</dt><dd class="num">{p.total}</dd></div>
          <div><dt class="label">{app.info.r5}</dt><dd class="num gold">{p.five_stars}</dd></div>
          <div><dt class="label">{app.info.r4}</dt><dd class="num purple">{p.four_stars}</dd></div>
          <div><dt class="label">Avg {app.info.r5}</dt><dd class="num">{p.avg_five_pity?.toFixed(1) ?? '–'}</dd></div>
          <div><dt class="label">Avg {app.info.r4}</dt><dd class="num">{p.avg_four_pity?.toFixed(1) ?? '–'}</dd></div>
        </dl>
      </div>

      <div class="more-head row">
        <h3>Recent {app.info.fives}</h3>
        {#if moreFives}<button class="linkbtn" onclick={() => expand(5)}>{openFives ? 'Show fewer' : `Show all ${p.five_stars}`}</button>{/if}
      </div>
      <div class="fives">
        {#each shownFives as f, i (f.time + f.name + i)}
          <div class="five"><PullIcon name={f.name} rank={5} /><div><div class="fname">{f.name}</div><div class="row" style="gap:8px"><span class="p gold">{f.pity}</span>{#if f.outcome}<span class="res {f.outcome}">{outcome[f.outcome]}</span>{/if}</div></div></div>
        {:else}<span class="muted">None on this banner yet.</span>{/each}
      </div>

      {#if p.four_stars}
        <div class="more-head row" style="margin-top:24px">
          <h3>Recent {app.info.r4}</h3>
          {#if moreFours}<button class="linkbtn" onclick={() => expand(4)}>{openFours ? 'Show fewer' : `Show all ${p.four_stars}`}</button>{/if}
        </div>
        <div class="fives">
          {#each shownFours as f, i (f.time + f.name + i)}
            <span class="chip"><span class="purple num">{f.pity}</span>{f.name}{#if f.is_character && elementOf(f.name) !== 'neutral'}<small class="faint">{elementOf(f.name)}</small>{/if}</span>
          {/each}
        </div>
      {/if}
    </div>
  {/key}
</section>
