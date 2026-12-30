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
  /** Without a picture the game's emblem stands behind the letter, where there is room for both. On a smaller one it would only hide the letter. */
  const emblem = $derived(url === null && (size === 'place' || size >= 2.75));
  /** Only a file that is far larger than this place has one: undefined until it is there, and null when the file itself has to do. */
  const copy = $derived(url !== null && artShape(url) === 'thing' ? copyOf(artSrc(url)) : null);
  const visible = $derived(copy ? true : copy === null && url !== null && (arrived === url || pictures.seen(url)));
  /** Which picture it is is settled when it is asked for: it can come when this place is gone, and nothing here can say it then. */
  const awaits = (asked: string): Attachment<HTMLImageElement> => (img) => {
    img.onload = () => {
      atOnce = pictures.seen(asked) || answersKey();
      pictures.loaded(asked);
      arrived = asked;
    };
    img.onerror = () => pictures.failed(asked);
  };
  const waitsForCopy = (src: string): Attachment => (place) => {
    atOnce = false;
    return copyFor(src)(place);
  };
</script>

<span class={['icon', { five: rank === 5, four: rank === 4, place: size === 'place' }]} style:--size={size === 'place' ? null : `${size}rem`} {@attach tip(alone ? name : null)}
  {@attach url !== null && copy === undefined && waitsForCopy(artSrc(url))}
  role={alone ? 'img' : undefined} aria-label={alone ? name : undefined} aria-hidden={alone ? undefined : 'true'}>
  {#if !visible}
    <span class="initial">
      {#if emblem}<ArtEmblem game={game ?? session.game} letter={name.trim().charAt(0).toUpperCase()} />
      {:else}{name.trim().charAt(0).toUpperCase()}{/if}
    </span>
  {/if}
  {#if copy}<canvas class={{ 'at-once': atOnce, whole: url !== null && isWhole(url) }} {@attach draws(copy)}></canvas>
  {:else if url && copy === null}
    <img src={artSrc(url)} alt="" loading="lazy" referrerpolicy="no-referrer" class={{ visible, 'at-once': atOnce, round: isRound(url), whole: isWhole(url) }} {@attach awaits(url)} />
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
  :is(img, canvas).whole { object-fit: contain; }
  img { visibility: hidden; opacity: 0; } /* a transparent one would be unpacked and painted too */
  @starting-style { canvas { opacity: 0; } }
  canvas, img.visible { visibility: inherit; opacity: 1; transition: opacity var(--quick) var(--ease-out); } /* one that is not wanted any more is gone at once */
  :is(img, canvas).at-once, :global(:root[data-motion='less']) :is(img.visible, canvas) { transition: none; } /* like the large pictures */
  img.round { scale: 1.42; } /* the side of a square over the side of the one that fits into its circle */
</style>
