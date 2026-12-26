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
  // The cost of a guaranteed 5★ is second-level information: it lives in the gauge's tooltip and label.
  const hardNote = $derived(toHard > 0 ? `${p.hard_pity - p.pity} pulls to the guaranteed ${app.info.r5} · ${groupDigits(toHard)} ${app.info.currency}` : '');
  // One line says what the next 5★ is: guaranteed, or the chance it is the featured one.
  const odds = $derived(p.guaranteed === true ? 'Guaranteed featured' : p.guarantee_odds ? `${p.guarantee_odds}% chance featured` : '');
  const FOURS = 5;
  const chips = $derived(card.live && (card.fours.length > 0 || app.game === 'zenless'));
  const tiles = $derived(card.banners.reduce((n, b) => n + Math.max(1, b.fives.length), 0));
  /**
   * How a unit's picture fits its tile. Splash art (Genshin and Star Rail characters) is a transparent illustration whose
   * figure sits anywhere in the frame, so it is shown whole and centred on the figure. Light Cones and Zenless agents are
   * full-bleed portraits that fill the tile. Genshin weapons and W-Engines are small icons that sit in it.
   */
  const fit = $derived(card.weapon ? (app.game === 'star_rail' ? 'f-cover' : 'f-icon') : app.game === 'zenless' ? 'f-cover' : 'f-splash');
  const several = $derived(card.banners.length > 1);
</script>

<div class="poolwrap pop" class:wide={tiles >= 3 || several} style="--i:{index}">
  <button class="panel pool {app.game}" class:live={card.live} class:lit={selected} aria-pressed={selected} onclick={() => onSelect(card.key)}>
    {#if app.game === 'genshin' && card.live}
      <svg class="orn tl" viewBox="0 0 40 40" aria-hidden="true"><path d="M2 38V14C2 7 7 2 14 2h24M2 14c5 0 9-4 9-9M10 38c0-6 4-10 10-10" /></svg>
      <svg class="orn br" viewBox="0 0 40 40" aria-hidden="true"><path d="M2 38V14C2 7 7 2 14 2h24M2 14c5 0 9-4 9-9M10 38c0-6 4-10 10-10" /></svg>
    {/if}

    {#if card.live}
      <span class="head"><span class="ttl" title={card.title}>{card.label}</span></span>
      <span class="banners" style="--total:{tiles}">
        {#each card.banners as b (b.id)}
          <span class="bgroup" style="--n:{Math.max(1, b.fives.length)}">
            <span class="bname">{b.name}{#if several}<span class="faint">{dayLabel(b.start)}{#if b.end} – {dayLabel(b.end)}{/if}</span>{/if}</span>
            <span class="tiles">
              {#each b.fives as it (it.id)}
                <span class="tile" class:weapon={card.weapon}>
                  <span class="art {fit}"><Art urls={artUrls(it)} fallback={it.name.charAt(0)} centre={fit === 'f-splash'} /></span>
                  <span class="nm">{it.name}</span>
                </span>
              {:else}
                <span class="tile"><span class="art {fit}"><span class="fallback">★</span></span></span>
              {/each}
            </span>
          </span>
        {/each}
      </span>
    {:else}
      <span class="info"><span class="ttl" title={card.title}>{#each card.names as n (n)}<span class="nm">{n}</span>{/each}</span></span>
    {/if}

    <span class="read">
      <span class="gwrap" title={hardNote}><Gauge value={p.pity} max={p.hard_pity} soft={p.soft_pity} size={card.live ? 120 : 84} note={hardNote} /></span>
      <span class="gtext">
        {#if card.empty}<span class="muted">No pulls yet</span>
        {:else if !card.live}<span>{groupDigits(p.total)} pulls · {p.five_stars}× {app.info.r5}</span>{/if}
        {#if odds}<span class="odds" class:gold={p.guaranteed === true}>{odds}</span>{/if}
        {#if p.soft_pity != null}<span class:gold={inSoft} class:muted={!inSoft}>{inSoft ? 'In soft pity' : `Soft pity in ${p.soft_pity - p.pity}`}</span>{/if}
      </span>
    </span>

    {#if card.live}
      <span class="foot">
        {#if card.end}
          <span class="when">
            <b>{card.left} left</b>
            <span class="bar" aria-hidden="true"><i style="transform:scaleX({card.ahead})"></i></span>
            <span class="faint">Ends {dayLabel(card.end)}</span>
          </span>
        {/if}
        {#if chips}
          <span class="fours" aria-label="{app.info.r4} rate-up">
            {#each card.fours.slice(0, FOURS) as it (it.id)}<span class="c4" title={it.name}><Art urls={iconUrls(it)} fallback={it.name.charAt(0)} /></span>{/each}
            {#if card.fours.length > FOURS}<span class="faint">+{card.fours.length - FOURS}</span>
            {:else if !card.fours.length}<span class="faint">{app.info.r4}: your pick</span>{/if}
          </span>
        {/if}
      </span>
    {/if}
  </button>
</div>
