<script lang="ts">
  // Copies as a row of marks: six for a character, in the hand of each game, and five stars for a weapon. The words beside it say the same.
  import type { ItemKind } from '../../lib/backend/types.gen';
  import type { CopyLevel } from '../../lib/domain/games';
  import { session } from '../../lib/state';

  let { kind, label }: { kind: ItemKind; label: Pick<CopyLevel, 'level' | 'most'> } = $props();

  const STAR = 'm12 2.2 2.9 6.3 6.9.8-5.1 4.7 1.4 6.8L12 17.4l-6.1 3.4 1.4-6.8L2.2 9.3l6.9-.8Z';
  const HANDS = {
    genshin: 'M12 1.5Q13.4 10.6 22.5 12Q13.4 13.4 12 22.5Q10.6 13.4 1.5 12Q10.6 10.6 12 1.5Z', // the star every wish begins with
    star_rail: 'M12 3 21 12 12 21 3 12Z',
    zenless: 'M8.5 4H21.5L15.5 20H2.5Z'
  };
  const mark = $derived(kind === 'weapon' ? STAR : HANDS[session.game]);
</script>

<svg viewBox="0 0 {label.most * 24} 24" style:aspect-ratio={label.most} aria-hidden="true">
  {#each { length: label.most }, i (i)}<path class={{ lit: i < label.level }} transform="translate({i * 24})" d={mark} />{/each}
</svg>

<style>
  svg { flex: none; height: var(--marks, 1.125rem); color: var(--gold-bright); overflow: visible; }
  path { fill: none; stroke: var(--muted); stroke-width: 1.5; stroke-linejoin: round; }
  .lit { fill: currentColor; stroke: currentColor; }
</style>
