<script lang="ts">
  import { app } from '../lib/state.svelte';
  import { poolCards } from '../lib/live';
  import { dayLabel } from '../lib/gameinfo';
  import StatStrip from '../components/StatStrip.svelte';
  import PoolCard from '../components/PoolCard.svelte';
  import BannerDetail from '../components/BannerDetail.svelte';
  import RefreshPanel from '../components/RefreshPanel.svelte';
  import Glyph from '../components/Glyph.svelte';

  const labels = $derived(new Map((app.meta.find((m) => m.game === app.game)?.banners ?? []).map((b) => [b.key, b.label])));
  const cards = $derived(
    app.account
      ? poolCards(app.banners, app.game, app.account.timezone, (g, id) => app.index.byId.get(`${g}|${id}`), app.info.key, app.pity, labels)
      : { live: [], rest: [], upcoming: [] }
  );
  const selected = $derived(app.selectedBanner ?? cards.live[0]?.key ?? cards.rest[0]?.key ?? '');
  const detail = $derived(app.pity.find((p) => p.banner === selected));
  const pick = (key: string) => (app.selectedBanner = key);
  const icon = $derived(app.game === 'genshin' ? 'sparkle' : app.game === 'star_rail' ? 'train' : 'tv');
</script>

<div class="page">
  <RefreshPanel />
  {#if !app.account}
    <div class="panel empty pad">
      <span class="big"><Glyph name={icon} size={96} /></span>
      <h2>No {app.info.short} history yet</h2>
      <p class="muted" style="max-width:480px;margin:0">{app.info.howTo} Then switch back here and press Refresh. Wishtory only reads the file the game already wrote.</p>
      <div class="row">
        <button class="btn primary" disabled={app.refreshing} onclick={() => app.refreshGame()}><Glyph name="refresh" size={16} />{app.refreshing ? 'Refreshing…' : 'Refresh'}</button>
        <button class="btn" onclick={() => app.go('import')}><Glyph name="import" size={16} />Import a file</button>
      </div>
    </div>
  {:else if app.pityLoading && !app.pity.length}
    <div class="skeleton" style="min-height:230px"></div><div class="skeleton" style="min-height:90px"></div>
  {:else}
    <section class="sec">
      <h2 class="sech"><span class="pulse" aria-hidden="true"></span>{app.info.liveTitle}</h2>
      {#if cards.live.length}
        <div class="pools">
          {#each cards.live as c, i (c.key)}<PoolCard card={c} selected={selected === c.key} index={i} onSelect={pick} />{/each}
        </div>
      {:else}
        <p class="muted none">No banner is running right now.{#if cards.upcoming[0]} The next one starts on {dayLabel(cards.upcoming[0].start)}.{/if}</p>
      {/if}
    </section>

    <StatStrip />

    {#if cards.rest.length}
      <section class="sec">
        <h2 class="sech">Always open</h2>
        <div class="pools small">
          {#each cards.rest as c, i (c.key)}<PoolCard card={c} selected={selected === c.key} index={i} onSelect={pick} />{/each}
        </div>
      </section>
    {/if}

    {#if cards.upcoming.length}
      <section class="sec">
        <h2 class="sech">Up next</h2>
        <ul class="next">
          {#each cards.upcoming as u (u.key + u.start)}
            <li><span class="num">{dayLabel(u.start)}</span><span class="muted">{u.label}</span><span>{u.names}</span></li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if detail}<BannerDetail p={detail} />{/if}
  {/if}
</div>
