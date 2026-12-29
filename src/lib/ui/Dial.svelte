<script lang="ts" module>
  /** The accounts whose dials were on screen since the app was opened. */
  const seen = new Set<string>();
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { Tween } from 'svelte/motion';
  import type { GameId } from '../backend/types.gen';
  import { dialTicks, dialWords } from '../domain/dial';
  import { rankLabel } from '../domain/games';
  import { motionOn } from '../motion/preference';
  import { accountKey } from '../state/prefs.svelte';
  import { session } from '../state/session.svelte';
  import { dialMarks, MARKS } from './dial-shapes';
  import { answersKey } from './hand-on';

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
    /** Pulls that could be made now: how far they reach is lit faintly. */
    saved?: number;
    /** Only for a pool of another game than the open one. */
    game?: GameId;
  }
  let { label, rates, pity, atLeast = false, fours = [], saved = 0, game = session.game }: Props = $props();

  // The number is there at once; the ticks run to it from wherever they were. They take their time where that is news: for pulls that
  // were added, and when an account is seen for the first time. For another pool they are quick, and for a key they are there.
  const NEWS = 700, OTHER = 300;
  const count = $derived(pity ?? 0); // the same answer a second time is no news
  const account = $derived(session.account ? accountKey(session.account) : game), whose = $derived(`${account}|${label}`);
  const first = untrack(() => !seen.has(account));
  let before = '';
  function pace(): number {
    const same = whose === before, begins = !before && first;
    before = whose;
    seen.add(account);
    return !motionOn() || (!same && answersKey()) ? 0 : same || begins ? NEWS : OTHER;
  }
  const fill = new Tween(untrack(() => (motionOn() ? 0 : count)), { easing: cubicOut });
  $effect(() => { void fill.set(count, { duration: pace() }); });
  const spent = $derived(Math.round(fill.current));
  const reach = new Tween(untrack(() => (motionOn() ? 0 : saved)), { easing: cubicOut });
  $effect(() => { void reach.set(Math.min(saved, rates.length), { duration: motionOn() && !answersKey() ? OTHER : 0 }); });

  const marks = $derived(dialMarks(game, dialTicks(rates, pity === null ? null : spent, { fours, saved: Math.round(reach.current) })));
  const words = $derived(dialWords(rates, pity, { fours, atLeast, four: rankLabel(game, 4) }));
</script>

<div class={['dial', game]} role="img" aria-label="{label}: {words}">
  <svg viewBox="-100 -100 200 200" aria-hidden="true">
    {#each MARKS as mark (mark)}<path class={mark} d={marks[mark]} />{/each}
  </svg>
  <div class={['middle', { least: atLeast }]} aria-hidden="true">
    {#if atLeast}<span class="word">at least</span>{/if}
    <span class="count">{pity ?? '?'}</span>
    <span class="word">of {rates.length}<span class="unit">{' '}pulls</span></span>
  </div>
</div>

<style>
  /* As wide as the place it is given. Drawn once: nothing here moves or is painted again until the numbers change. */
  .dial { position: relative; width: 100%; aspect-ratio: 1; container-type: inline-size; }
  svg { display: block; width: 100%; height: 100%; overflow: visible; }
  path { fill: var(--track); }
  .soft { fill: var(--gold-soft); stroke: var(--gold-line); stroke-width: 0.6; }
  .near { fill: color-mix(in srgb, var(--accent) 50%, transparent); }
  .near.soft { fill: color-mix(in srgb, var(--gold-bright) 60%, var(--gold-soft)); }
  .lit { fill: var(--accent); }
  .lit.soft { fill: var(--gold-bright); }
  .lit.four { fill: var(--purple); }
  .middle { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; text-align: center; }
  .count { font: var(--display-weight) 36cqw / 0.95 var(--font-display); letter-spacing: -0.02em; font-variant-numeric: lining-nums; }
  .word { color: var(--muted); font-size: clamp(var(--size-small), 6cqw, 1.25rem); line-height: 1.4; }
  /* Its digits stand high in their line, and Zenless' are very wide. */
  .star_rail .count { line-height: 0.75; padding-top: 0.12em; }
  .zenless .count { font-size: 27cqw; line-height: 1.12; }
  /* In a small dial the words need the room that is left between its ticks. */
  @container (width < 10rem) { .least .unit { display: none; } } /* a line above it brings it nearer to them */
  @container (width < 8.5rem) { .unit { display: none; } .count { font-size: 28cqw; } .zenless .count { font-size: 23cqw; } }
</style>
