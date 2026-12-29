import type { ComponentProps } from 'svelte';
import type { GameId } from '../backend/types.gen';
import { artUrls } from '../domain/art';
import { closeness } from '../domain/pity';
import type Backdrop from '../scene/Backdrop.svelte';
import { measureArt } from '../scene/measure';
import { catalog } from './catalog.svelte';
import { library } from './library.svelte';
import { pictures } from './pictures.svelte';
import { session } from './session.svelte';

type Hues = ComponentProps<typeof Backdrop>['hues'];
interface Light { game: GameId; hues: Hues }

/** What the backdrop takes from the page: the colours of who is on stage and how warm the light is. */
class Scenery {
  #art = $state.raw<Light | null>(null);
  /** The light of a page that gives it back. */
  #lent = $state.raw<Light | null>(null);

  /** The colours of who is on stage, also after that page was left; null lights the scene in the game's own. */
  get hues(): Hues { return [this.#lent, this.#art].find((light) => light?.game === session.game)?.hues ?? null; }

  /** 0 to 1: rises slowly with the pity of the pool that is looked at, then to full in soft pity. */
  heat = $derived.by(() => {
    const near = library.pool ? closeness(library.pool) : 0;
    return near < 1 ? near / 2 : 1;
  });

  /**
   * Says who is on stage, most important first, by item id. The scene takes both colours of the only one, or the main
   * colour of each of the first two. For an effect: it takes note of everything it needs, and what it returns keeps a late
   * answer about somebody who has left the stage from changing the light.
   *
   *     $effect(() => scenery.stage(featured));
   */
  stage(ids: readonly string[]): () => void { return this.#light(ids, (light) => { this.#art = light; }); }

  /**
   * The same for a page that only borrows the scene: when it closes the colours are those from before. Called while the page is set up.
   *
   *     const lent = scenery.lend();
   *     $effect(() => lent([id]));
   */
  lend(): (ids: readonly string[]) => () => void {
    $effect(() => () => { this.#lent = null; });
    return (ids) => this.#light(ids, (light) => { this.#lent = light; });
  }

  #light(ids: readonly string[], shine: (light: Light) => void): () => void {
    const game = session.game;
    const urls = ids.slice(0, 2).map((id) => pictures.best(artUrls(catalog.itemById(id)))).filter((url) => url !== null);
    let left = false;
    void Promise.all(urls.map(measureArt)).then((all) => {
      if (left) return;
      const [one, two] = all.filter((art) => art !== null);
      shine({ game, hues: one ? [one.hues[0], two ? two.hues[0] : one.hues[1]] : null });
    });
    return () => { left = true; };
  }
}
export const scenery = new Scenery();
