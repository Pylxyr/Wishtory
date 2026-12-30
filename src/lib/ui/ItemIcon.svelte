<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import { artSrc } from '../backend/client';
  import type { GameId, ItemKind } from '../backend/types.gen';
  import { iconUrls } from '../domain/art';
  import { artShape, isRound, isWhole } from '../domain/art-shape';
  import { catalog } from '../state/catalog.svelte';
  import { pictures } from '../state/pictures.svelte';
  import { session } from '../state/session.svelte';
  import ArtEmblem from './ArtEmblem.svelte';
  import { answersKey } from './hand-on';
  import { copyFor, copyOf, draws } from './small-copy';
  import { tip } from './tip.svelte';

  interface Props {
    /** The item's catalog id; "" when it is not known, then the name is looked up. */
    id: string; name: string; rank: number;
    /** What it is, where that is known: it tells two items of one name apart. */
    kind?: ItemKind;
    /** Its width and height in rem. With `place` it is as wide as its place, which says how high that makes it in `--shape` (1) and in
        `--size` about how wide it is. */
    size?: number | 'place';
    /** Set where no name stands next to it: the picture then says it to a screen reader and in a tooltip. Not enough for a
        name that is nowhere else on the screen: a tooltip is out of reach for the keyboard. */
    alone?: boolean;
    /** Only for an item of another game than the open one. */
    game?: GameId;
  }
  let { id, name, rank, kind, size = 2.25, alone = false, game }: Props = $props();

  const item = $derived(catalog.itemById(id, game) ?? catalog.itemByName(name, game, kind));
  // A string, so a reloaded catalog that leads to the same picture leaves the one on screen alone.
  const url = $derived(pictures.best(iconUrls(item)));
  let arrived = $state(''), atOnce = $state(true);
  /** The picture whose copy this place has waited for: that one fades in, once. One that was there, or that answers a key, is
      there at once. */
  let waited = $state('');
  const faded = () => { waited = ''; };
  /** Without a picture the game's emblem stands behind the letter, where there is room for both. On a smaller one it would only hide the letter. */
  const emblem = $derived(url === null && (size === 'place' || size >= 2.75));
  /**
   * A picture with a size of its own is drawn from a small copy into a canvas of exactly its dots, which is clean at every
   * size. On the wall, where it is as large as its place, a small file is clean as it is, and only a large one has a copy.
   * undefined until the copy is there, and null when the file itself has to do.
   */
  const copy = $derived(url !== null && (size !== 'place' || artShape(url) === 'thing') ? copyOf(url) : null);
  const fit = $derived(url !== null && isWhole(url) ? 'whole' : url !== null && isRound(url) ? 'round' : 'cover');
  /** Whether the letter is not wanted: the picture is there, or it was seen before and is only a moment away. */
  const visible = $derived(url !== null && (!!copy || arrived === url || pictures.seen(url)));
  /** Which picture it is is settled when it is asked for: it can come when this place is gone, and nothing here can say it then. */
  const awaits = (asked: string): Attachment<HTMLImageElement> => (img) => {
    img.onload = () => {
      atOnce = pictures.seen(asked) || answersKey();
      pictures.loaded(asked);
      arrived = asked;
    };
    img.onerror = () => pictures.failed(asked);
  };
  const waitsForCopy = (asked: string): Attachment => (place) => {
    if (!pictures.seen(asked)) waited = asked;
    return copyFor(asked)(place);
  };
</script>

<span class={['icon', { five: rank === 5, four: rank === 4, place: size === 'place' }]} style:--size={size === 'place' ? null : `${size}rem`} {@attach tip(alone ? name : null)}
  {@attach url !== null && copy === undefined && waitsForCopy(url)}
  role={alone ? 'img' : undefined} aria-label={alone ? name : undefined} aria-hidden={alone ? undefined : 'true'}>
  {#if !visible}
    <span class="initial">
      {#if emblem}<ArtEmblem game={game ?? session.game} letter={name.trim().charAt(0).toUpperCase()} />
      {:else}{name.trim().charAt(0).toUpperCase()}{/if}
    </span>
  {/if}
  {#if copy}<canvas class={{ 'at-once': waited !== url || answersKey() }} ontransitionend={faded} ontransitioncancel={faded} {@attach draws(copy, fit, size)}></canvas>
  {:else if url && copy === null}
    {#key url}<!-- an element that is given another address goes on showing the last picture until the new one is there -->
      <img src={artSrc(url)} alt="" loading="lazy" referrerpolicy="no-referrer" class={{ visible, 'at-once': atOnce, round: isRound(url), whole: isWhole(url) }} {@attach awaits(url)} />
    {/key}
  {/if}
</span>

<style>
  .icon {
    position: relative; display: inline-grid; place-items: center; flex: none; width: var(--size); height: var(--size); overflow: hidden;
    border-radius: min(var(--radius-control), calc(var(--size) * 0.28)); background: var(--track); border: var(--stroke) solid transparent;
  }
  .place { display: grid; width: 100%; height: auto; aspect-ratio: var(--shape, 1); }
  .five { border-color: var(--gold-bright); background: var(--gold-wash); }
  .four { border-color: var(--purple); background: var(--purple-wash); }
  .initial { display: grid; place-items: center; position: absolute; inset: 0; font-weight: 600; font-size: max(var(--size-note), calc(var(--size) * 0.42)); line-height: 1; }
  img, canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  img.whole { object-fit: contain; }
  img { visibility: hidden; opacity: 0; } /* a transparent one would be unpacked and painted too */
  canvas, img.visible { visibility: inherit; opacity: 1; transition: opacity var(--quick) var(--ease-out); } /* one that is not wanted any more is gone at once */
  @starting-style { canvas { opacity: 0; } } /* after the rule above, which would win over it */
  :is(img, canvas).at-once, :global(:root[data-motion='less']) :is(img.visible, canvas) { transition: none; } /* like the large pictures */
  img.round { scale: 1.42; } /* the side of a square over the side of the one that fits into its circle; `draws` does the same */
</style>
