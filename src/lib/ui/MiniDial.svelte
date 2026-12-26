<script lang="ts">
  import type { GameId } from '../backend/types.gen';
  import { session } from '../state/session.svelte';
  import { arc } from './dial-shapes';

  interface Props {
    /** Pulls since the last 5★; null when nobody can say. `counterOf` in `domain/dial` gives this and `atLeast`. */
    pity: number | null;
    /** The pull on which a 5★ is certain, and the one where its chance begins to rise. */
    hard: number; soft?: number | null;
    /** The run began before the saved pulls do: "at least 12". */
    atLeast?: boolean;
    /** Its width and height in rem; without it, what `--size` says where it stands. */
    size?: number;
    /** Only for a pool of another game than the open one. */
    game?: GameId;
  }
  let { pity, hard, soft = null, atLeast = false, size, game = session.game }: Props = $props();

  const spent = $derived(Math.min(pity ?? 0, hard)), rises = $derived(soft ?? hard);
  /**
   * There is no room for a tick per pull, so Star Rail and Zenless have a piece for every ten and Genshin one line. A piece
   * that is spent in part is lit in part.
   */
  const look = $derived({
    genshin: { step: hard, gap: 0, width: 3 }, star_rail: { step: 10, gap: 1, width: 3.5 }, zenless: { step: 10, gap: 1.6, width: 6 }
  }[game]);
  const pieces = $derived(Array.from({ length: Math.ceil(hard / look.step) }, (_, i) => {
    const end = (i + 1) * look.step, from = i * look.step + (i ? look.gap / 2 : 0), to = end < hard ? end - look.gap / 2 : hard;
    const cut = (kind: string, a: number, b: number) => (b > a ? [{ kind, d: arc(23.5 - look.width / 2, a / hard, b / hard) }] : []);
    return [
      ...cut('rest', from, to), ...cut('soft', Math.max(from, rises), to), ...cut('soft-line', Math.max(from, rises), to),
      ...cut('lit', from, Math.min(to, spent)), ...cut('lit soft', Math.max(from, rises), Math.min(to, spent))
    ];
  }).flat());
  const inSoft = $derived(soft !== null && pity !== null && pity >= soft);
  const words = $derived(pity === null ? `not known how many of ${hard} pulls`
    : `${atLeast ? 'at least ' : ''}${pity} of ${hard} pulls${inSoft ? ', in soft pity' : ''}`);
</script>

<span class={['mini', game, { gold: inSoft }]} role="img" aria-label={words} style:--size={size && `${size}rem`}>
  <svg viewBox="0 0 48 48" aria-hidden="true" stroke-width={look.width}>
    {#each pieces as piece, i (i)}<path d={piece.d} class={piece.kind} />{/each}
  </svg>
  <span class="count" aria-hidden="true">{pity ?? '?'}{#if atLeast}<span class="more">+</span>{/if}</span>
</span>

<style>
  .mini { --across: var(--size, 3rem); position: relative; display: inline-grid; place-items: center; flex: none; width: var(--across); height: var(--across); }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; fill: none; }
  .genshin svg { stroke-linecap: round; }
  path { stroke: var(--track); }
  .soft { stroke: color-mix(in srgb, var(--gold-bright) 46%, transparent); }
  /* On a light look that is too faint to be seen coming: a thin line runs in it, which the spent part covers. */
  .soft-line { stroke: var(--gold-line); stroke-width: 1.25; }
  .lit { stroke: var(--accent); }
  .lit.soft { stroke: var(--gold-bright); }
  .count {
    position: relative;
    font: var(--display-weight) calc(var(--across) * 0.44) / 1 var(--font-display); font-variant-numeric: lining-nums;
  }
  .more { font-size: max(0.75rem, 0.7em); }
  .star_rail .count { padding-top: 0.12em; }
  .zenless .count { font-size: max(0.75rem, calc(var(--across) * 0.32)); }
</style>
