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
  img {
    --corner: min(var(--radius-control), calc(var(--size) * 0.25)); --cut: min(var(--cut-control), calc(var(--size) * 0.17));
    display: block; width: var(--size); height: var(--size); border-radius: var(--corner); clip-path: polygon(0 0, calc(100% - var(--cut)) 0, 100% var(--cut), 100% 100%, 0 100%);
  }
</style>
