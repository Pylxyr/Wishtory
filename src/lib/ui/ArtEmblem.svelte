<script lang="ts">
  import type { GameId } from '../backend/types.gen';

  // Stands where there is no picture, and behind one that is too small to stand alone. Drawn in the shapes of the game's own dial.
  interface Props { game: GameId; /** The item's first letter, or nothing behind a picture. */ letter?: string }
  let { game, letter = '' }: Props = $props();

  const round = (v: number) => Math.round(v * 100) / 100;
  /** Half of a round track seen from the side: two rails and the sleepers between them. The near half passes in front of the planet. */
  const track = (near: boolean) => {
    const side = near ? 1 : -1, place = (r: number, a: number) => `${round(r * Math.cos(a))} ${round(side * r * 0.34 * Math.sin(a))}`;
    const rails = [80, 92].map((r) => `M${place(r, 0)}A${r} ${r * 0.34} 0 0 ${near ? 1 : 0} ${place(r, Math.PI)}`);
    const sleepers = Array.from({ length: 12 }, (_, i) => ((i + 0.5) * Math.PI) / 12).map((a) => `M${place(80, a)}L${place(92, a)}`);
    return [...rails, ...sleepers].join('');
  };
  /** Dots in offset rows, like the print on the backdrop, that grow toward the middle. One shape: they would be half the page as elements. */
  const dots = () => Array.from({ length: 169 }, (_, i) => {
    const row = Math.floor(i / 13), x = ((i % 13) - 6) * 14 + (row % 2 ? 7 : 0), y = (row - 6) * 13;
    const r = round(6.4 * (1 - Math.hypot(x, y) / 96)), half = `a${r} ${r} 0 0 1 `;
    return r > 0.6 ? `M${x - r} ${y}${half}${2 * r} 0${half}${-2 * r} 0` : '';
  }).join('');
</script>

<svg viewBox="-100 -100 200 200" class={game} aria-hidden="true">
  {#if game === 'genshin'}
    <!-- The star every wish begins with, in a ring of small ones. -->
    <path class="faint" d="M0 -96Q9 -9 96 0Q9 9 0 96Q-9 9 -96 0Q-9 -9 0 -96Z" />
    <circle class="line" r="62" />
    {#each [45, 135, 225, 315] as turn (turn)}
      <path class="mark" transform="rotate({turn}) translate(0 -62)" d="M0 -9Q1 -1 6 0Q1 1 0 9Q-1 1 -6 0Q-1 -1 0 -9Z" />
    {/each}
  {:else if game === 'star_rail'}
    <!-- A rail around a planet. -->
    <path class="line" transform="rotate(-24)" d={track(false)} />
    <circle class="planet" r="58" />
    <path class="line" transform="rotate(-24)" d={track(true)} />
  {:else}
    <!-- A screen without a signal. -->
    <path class="faint" d={dots()} />
  {/if}
  {#if letter}<text text-anchor="middle" dominant-baseline="central">{letter}</text>{/if}
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; overflow: visible; }
  .faint { fill: color-mix(in srgb, var(--accent) 16%, transparent); }
  .planet { fill: color-mix(in srgb, var(--accent) 20%, var(--bg)); }
  .line { fill: none; stroke: color-mix(in srgb, var(--accent) 55%, transparent); vector-effect: non-scaling-stroke; }
  .mark { fill: var(--accent); }
  text { fill: var(--text); font: var(--display-weight) 72px var(--font-display); }
  .zenless text { font-size: 60px; }
</style>
