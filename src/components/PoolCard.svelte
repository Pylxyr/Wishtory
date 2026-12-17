<script lang="ts">
  import { app } from '../lib/state.svelte';
  import type { PoolCard } from '../lib/live';
  import { artUrls, iconUrls } from '../lib/icons';
  import { dayLabel, groupDigits } from '../lib/gameinfo';
  import Art from './Art.svelte';
  import Gauge from './Gauge.svelte';

  let { card, selected, index, onSelect }: { card: PoolCard; selected: boolean; index: number; onSelect: (key: string) => void } = $props();
  const p = $derived(card.pity);
  const inSoft = $derived(p.soft_pity != null && p.pity >= p.soft_pity);
  const toHard = $derived((p.hard_pity - p.pity) * app.info.pullCost);
  // One line says what the next 5★ is: guaranteed, or the chance it is the featured one.
  const odds = $derived(p.guaranteed === true ? 'Guaranteed featured' : p.guarantee_odds ? `${p.guarantee_odds}% chance featured` : '');
  const shown = $derived(card.fives.slice(0, 3));
  const FOURS = 5;
</script>

<div class="poolwrap pop" style="--i:{index}">
  <button class="panel pool {app.game}" class:live={card.live} class:lit={selected} aria-pressed={selected} onclick={() => onSelect(card.key)}>
    {#if app.game === 'genshin' && card.live}
      <svg class="orn tl" viewBox="0 0 40 40" aria-hidden="true"><path d="M2 38V14C2 7 7 2 14 2h24M2 14c5 0 9-4 9-9M10 38c0-6 4-10 10-10" /></svg>
      <svg class="orn br" viewBox="0 0 40 40" aria-hidden="true"><path d="M2 38V14C2 7 7 2 14 2h24M2 14c5 0 9-4 9-9M10 38c0-6 4-10 10-10" /></svg>
    {/if}

    {#if card.live}
      <span class="frame" class:weapon={card.weapon} data-n={shown.length}>
        {#each shown as it (it.id)}<span class="slice"><Art urls={artUrls(it)} fallback={it.name.charAt(0)} /></span>{:else}<span class="slice"><span class="fallback">★</span></span>{/each}
      </span>
    {/if}

    <span class="info">
      {#if card.label !== card.title}<span class="kind">{card.label}</span>{/if}
      <span class="ttl" data-n={card.names.length} title={card.title}>{#each card.names as n (n)}<span class="nm">{n}</span>{/each}</span>
      {#if card.caption}<span class="cap">{card.caption}</span>{/if}
    </span>

    <span class="read">
      <Gauge value={p.pity} max={p.hard_pity} soft={p.soft_pity} size={card.live ? 92 : 84} />
      <span class="gtext">
        {#if card.empty}<span class="muted">No pulls yet</span>
        {:else if !card.live}<span>{groupDigits(p.total)} pulls · {p.five_stars}× {app.info.r5}</span>{/if}
        {#if odds}<span class:gold={p.guaranteed === true}>{odds}</span>{/if}
        {#if p.soft_pity != null}<span class:gold={inSoft} class:muted={!inSoft}>{inSoft ? 'In soft pity' : `Soft pity in ${p.soft_pity - p.pity}`}</span>{/if}
      </span>
      {#if app.game === 'star_rail' && card.live}<svg class="orn chart" viewBox="0 0 120 70" aria-hidden="true"><path d="M4 56 30 38 52 46 78 18 116 26M52 46 64 64" /><circle cx="4" cy="56" r="2.4" /><circle cx="30" cy="38" r="2" /><circle cx="52" cy="46" r="2.4" /><circle cx="78" cy="18" r="3" /><circle cx="116" cy="26" r="2" /><circle cx="64" cy="64" r="1.8" /></svg>{/if}
    </span>

    {#if card.live}
      <span class="foot">
        <span class="when"><b>{card.left} left</b><span class="faint">{dayLabel(card.start)} – {dayLabel(card.end)}</span></span>
        <span class="bar" aria-hidden="true"><i style="transform:scaleX({card.ahead})"></i></span>
        <span class="extras">
          <span class="fours" aria-label="{app.info.r4} rate-up">
            {#each card.fours.slice(0, FOURS) as it (it.id)}<span class="c4" title={it.name}><Art urls={iconUrls(it)} fallback={it.name.charAt(0)} /></span>{/each}
            {#if card.fours.length > FOURS}<span class="faint">+{card.fours.length - FOURS}</span>
            {:else if !card.fours.length && app.game === 'zenless'}<span class="faint">{app.info.r4}: your pick</span>{/if}
          </span>
          {#if toHard > 0}<span class="faint">{groupDigits(toHard)} {app.info.currency} to hard pity</span>{/if}
        </span>
      </span>
    {:else if toHard > 0}
      <span class="foot quiet"><span class="faint">{groupDigits(toHard)} {app.info.currency} to hard pity</span></span>
    {/if}
  </button>
</div>
