<script lang="ts">
  import type { GameId } from '../backend/types.gen';
  import { session } from '../state/session.svelte';
  import { arc } from './dial-shapes';

  interface Props {
    /** Pulls since the last 5★; null when the saved pulls cannot say. */
    pity: number | null;
    /** The pull on which a 5★ is certain, and the one where its chance begins to rise. */
    hard: number; soft?: number | null;
    /** The run began before the saved history. */
    atLeast?: boolean;
    /** Its width and height in rem. */
    size?: number;
    /** Only for a pool of another game than the open one. */
    game?: GameId;
  }
  let { pity, hard, soft = null, atLeast = false, size = 3, game = session.game }: Props = $props();

  const spent = $derived(Math.min(pity ?? 0, hard)), rises = $derived(soft ?? hard);
  /**
   * There is no room for a tick per pull, so Star Rail and Zenless have a piece for every ten and Genshin one line. A piece
   * that is spent in part is lit in part.
   */
  const look = $derived({ genshin: { step: hard, gap: 0, width: 3 }, star_rail: { step: 10, gap: 1, width: 3.5 }, zenless: { step: 10, gap: 1.6, width: 6 } }[game]);
  const pieces = $derived(Array.from({ length: Math.ceil(hard / look.step) }, (_, i) => {
    const from = i * look.step + (i ? look.gap / 2 : 0), to = Math.min(hard, (i + 1) * look.step - ((i + 1) * look.step < hard ? look.gap / 2 : 0));
    const cut = (kind: string, a: number, b: number) => (b > a ? [{ kind, d: arc(23.5 - look.width / 2, a / hard, b / hard) }] : []);
    return [
      ...cut('rest', from, to), ...cut('soft', Math.max(from, rises), to),
      ...cut('lit', from, Math.min(to, spent)), ...cut('lit soft', Math.max(from, rises), Math.min(to, spent))
    ];
  }).flat());
  const inSoft = $derived(soft !== null && pity !== null && pity >= soft);
  const words = $derived(pity === null ? `pity not known, of ${hard}` : `${atLeast ? 'at least ' : ''}${pity} of ${hard} pulls${inSoft ? ', in soft pity' : ''}`);
</script>

<span class={['mini', game, { gold: inSoft }]} role="img" aria-label={words} style:--size="{size}rem">
  <svg viewBox="0 0 48 48" aria-hidden="true" stroke-width={look.width}>
    {#each pieces as piece, i (i)}<path d={piece.d} class={piece.kind} />{/each}
  </svg>
  <span class="number" aria-hidden="true">{pity ?? '?'}{#if atLeast}<span class="more">+</span>{/if}</span>
</span>

<style>
  .mini { position: relative; display: inline-grid; place-items: center; flex: none; width: var(--size); height: var(--size); }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; fill: none; }
  .genshin svg { stroke-linecap: round; }
  path { stroke: var(--track); }
  /* The gold of `--gold-wash`, but strong enough for a thin line; `--gold` itself would be brown here in light looks. */
  .soft { stroke: color-mix(in srgb, #f2bd4b 42%, transparent); }
  :global([data-mode='light']) .soft { stroke: color-mix(in srgb, #d99a1c 55%, transparent); }
  .lit { stroke: var(--accent); }
  .lit.soft { stroke: var(--gold); }
  .number { position: relative; font: var(--display-weight) calc(var(--size) * 0.44) / 1 var(--font-display); font-variant-numeric: lining-nums; }
  .more { font-size: max(0.75rem, 0.7em); }
  .star_rail .number { padding-top: 0.12em; }
  .zenless .number { font-size: calc(var(--size) * 0.32); }
</style>
