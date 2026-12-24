<script lang="ts">
  import { untrack } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { Tween } from 'svelte/motion';
  import type { GameId } from '../backend/types.gen';
  import { dialTicks, dialWords } from '../domain/dial';
  import { rankLabel } from '../domain/games';
  import { motionOn } from '../motion/preference';
  import { session } from '../state/session.svelte';
  import { tickShape } from './dial-shapes';

  interface Props {
    /** Whose counter it is, for a screen reader: "Character Event Wish". */
    label: string;
    /** Chance of a 5★ on every pull of a run, as the pool has them: one tick each, and its length is that chance. */
    rates: readonly number[];
    /** Pulls since the last 5★; null when nobody can say. `counterOf` in `domain/dial` gives this and `atLeast`. */
    pity: number | null;
    /** The run began before the saved pulls do: "at least 12". */
    atLeast?: boolean;
    /** Pulls of this run that gave a 4★. */
    fours?: readonly number[];
    /** Only for a pool of another game than the open one. */
    game?: GameId;
  }
  let { label, rates, pity, atLeast = false, fours = [], game = session.game }: Props = $props();

  // The number is there at once; the ticks run up to it from wherever they were.
  const fill = new Tween(untrack(() => (motionOn() ? 0 : pity ?? 0)), { easing: cubicOut });
  $effect(() => { void fill.set(pity ?? 0, { duration: motionOn() ? 700 : 0 }); });
  const spent = $derived(Math.round(fill.current));

  // Worked out once per pool; while the dial fills only the classes change, and the few that reach inward.
  const shapes = $derived(rates.map((chance, i) => tickShape(game, i, rates.length, chance)));
  const ticks = $derived(dialTicks(rates, spent, fours));
  const words = $derived(dialWords(rates, pity, { fours, atLeast, four: rankLabel(game, 4) }));
</script>

<div class={['dial', game]} role="img" aria-label="{label}: {words}">
  <svg viewBox="-100 -100 200 200" aria-hidden="true">
    {#each ticks as { chance, lit, soft, four }, i (i)}
      <path d={four ? tickShape(game, i, rates.length, chance, true) : shapes[i]} class={{ lit, soft, four }} />
    {/each}
  </svg>
  <div class="middle" aria-hidden="true">
    {#if atLeast}<span class="word">at least</span>{/if}
    <span class="count">{pity ?? '?'}</span>
    <span class="word">of {rates.length} pulls</span>
  </div>
</div>

<style>
  /* As wide as the place it is given. Drawn once: nothing here moves or is painted again until the numbers change. */
  .dial { position: relative; width: 100%; aspect-ratio: 1; container-type: inline-size; }
  svg { display: block; width: 100%; height: 100%; overflow: visible; }
  path { fill: var(--track); }
  /* The gold of `--gold-wash`, but strong enough for a thin tick; `--gold` itself would be brown here in light looks. */
  .soft { fill: color-mix(in srgb, #f2bd4b 42%, transparent); }
  :global([data-mode='light']) .soft { fill: color-mix(in srgb, #d99a1c 55%, transparent); }
  .lit { fill: var(--accent); }
  .lit.soft { fill: var(--gold); }
  .lit.four { fill: var(--purple); }
  .middle { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; text-align: center; }
  .count { font: var(--display-weight) 36cqw / 0.95 var(--font-display); letter-spacing: -0.02em; font-variant-numeric: lining-nums; }
  .word { color: var(--muted); font-size: clamp(var(--size-small), 6cqw, 1.25rem); line-height: 1.4; }
  /* Its digits stand high in their line, and Zenless' are very wide. */
  .star_rail .count { line-height: 0.75; padding-top: 0.12em; }
  .zenless .count { font-size: 27cqw; line-height: 1.12; }
</style>
