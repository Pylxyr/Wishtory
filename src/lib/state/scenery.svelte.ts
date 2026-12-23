import type { ComponentProps } from 'svelte';
import type { GameId } from '../backend/types.gen';
import { closeness } from '../domain/pity';
import type Backdrop from '../scene/Backdrop.svelte';
import { library } from './library.svelte';
import { session } from './session.svelte';

type Hues = ComponentProps<typeof Backdrop>['hues'];

/** What the backdrop takes from the page: the colours of the art on stage and how warm the light is. */
class Scenery {
  #art = $state.raw<{ game: GameId; hues: Hues } | null>(null);

  /** The colours of the featured art, as `measureArt` gives them; null lights the scene in the game's own. */
  get hues(): Hues { return this.#art?.game === session.game ? this.#art.hues : null; }
  /** Lights the scene for a game. Late answers for a game that was left again change nothing. */
  light(game: GameId, hues: Hues): void { this.#art = { game, hues }; }

  /** 0 to 1: rises slowly with the character pool's pity, then to full in soft pity. */
  heat = $derived.by(() => {
    const pool = library.pity?.find((p) => p.pool === 'character');
    const near = pool ? closeness(pool) : 0;
    return near < 1 ? near / 2 : 1;
  });
}
export const scenery = new Scenery();
