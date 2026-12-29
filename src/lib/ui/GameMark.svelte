<script lang="ts" module>
  // The official app icons, © COGNOSPHERE, as they are published: nothing on them is changed. The credits stand on About
  // (`about.rs`), in the README and in `docs/credits.md`.
  import genshin from './games/genshin.png';
  import star_rail from './games/star_rail.png';
  import zenless from './games/zenless.png';

  const ICONS = { genshin, star_rail, zenless };
</script>

<script lang="ts">
  // Which game something belongs to, by the icon people know from their own screen, in the corners of that game.
  import type { GameId } from '../backend/types.gen';

  /** In rem. The name of the game stands beside it or on the button around it. */
  let { game, size = 1.75 }: { game: GameId; size?: number } = $props();
</script>

<img src={ICONS[game]} alt="" draggable="false" data-game={game} style:--size="{size}rem" />

<style>
  /* Round corners are drawn as a path: with `border-radius` or `inset(… round …)` on these pictures the first frames of the window
     took about a tenth of a second longer. */
  img {
    --corner: min(var(--radius-control), calc(var(--size) * 0.25)); --cut: min(var(--cut-control), calc(var(--size) * 0.17)); --end: calc(100% - var(--corner));
    display: block; width: var(--size); height: var(--size);
    clip-path: inset(0 round var(--corner)); /* where `shape` is not known */
    clip-path: shape(from var(--corner) 0, hline to var(--end), arc to 100% var(--corner) of var(--corner) cw, vline to var(--end), arc to var(--end) 100% of var(--corner) cw,
      hline to var(--corner), arc to 0 var(--end) of var(--corner) cw, vline to var(--corner), arc to var(--corner) 0 of var(--corner) cw, close);
  }
  [data-game='star_rail'] { clip-path: polygon(0 0, calc(100% - var(--cut)) 0, 100% var(--cut), 100% 100%, 0 100%); }
  [data-game='zenless'] { clip-path: none; }
</style>
