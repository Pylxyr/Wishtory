<script lang="ts" module>
  import dark from './melt/dark.png';
  import edges from './melt/edges.png';
  import ground from './melt/ground.png';
  import light from './melt/light.png';
  import sides from './melt/sides.png';

  /**
   * The curves paintings melt along, loaded with the page. What this answers holds on to them, so a change to the light look finds
   * its own there. As text in the styles they would need no waiting, but the browser reads that text again for every picture that
   * comes, thousands of letters each.
   */
  const curves = Promise.allSettled([dark, light, ground, edges, sides].map(async (src) => {
    const curve = Object.assign(new Image(), { src });
    await curve.decode();
    return curve;
  }));
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import type { Attachment } from 'svelte/attachments';
  import { artSrc } from '../backend/client';
  import type { GameId, ItemKind } from '../backend/types.gen';
  import { artUrls, iconUrls } from '../domain/art';
  import { artShape } from '../domain/art-shape';
  import { measureArt, type Box } from '../scene/measure';
  import { catalog } from '../state/catalog.svelte';
  import { pictures } from '../state/pictures.svelte';
  import { session } from '../state/session.svelte';
  import { atHand, keep } from './ahead';
  import ArtEmblem from './ArtEmblem.svelte';
  import ArtPrint from './ArtPrint.svelte';
  import { sample } from './halftone';
  import { answersKey } from './hand-on';
  import { beginnings, comeIn, melt, melts } from './leave';
  import { copyOf, drawsAsItIs } from './small-copy';

  interface Props {
    /** The item's catalog id; "" when it is not known, then the name is looked up. */
    id: string; name: string;
    /** What it is, where that is known: it tells two items of one name apart. */
    kind?: ItemKind;
    /** How far the picture may reach over each side of the place it is given, as a share of its width. A page whose layout
        changes with its room says it in CSS instead: `--reach`, a length, in which 1cqw is a hundredth of that width. */
    reach?: number;
    /** For one that stands alone: a painting is as large as it can be without losing anything, however wide it is. Where several stand
        close together it fills the height of its place instead, and its sides melt away. */
    whole?: boolean;
    /** Set where no name stands next to it: the picture then says it to a screen reader. */
    alone?: boolean;
    /** Only for an item of another game than the open one. */
    game?: GameId;
    /** For a place through which somebody walks past faces that are on the page already: the small picture of each stands in for the large
        one until that has come. A key that is held down `passes`: then a large one that is not at hand is not even asked for. */
    walk?: 'stands' | 'passes';
  }
  let { id, name, kind, reach, whole = false, alone = false, game = session.game, walk }: Props = $props();

  /** A picture of somebody else is not left standing longer than this while the right one is on its way. Where the small one of the
      new one can stand in (`walk`), that is hardly at all: a click or a step shows them at once. */
  const PATIENCE = 400, STEP = 50;

  const item = $derived(catalog.itemById(id, game) ?? catalog.itemByName(name, game, kind));
  const who = $derived(`${game}|${item?.id ?? name}`);
  const wanted = $derived(pictures.best(artUrls(item)));
  /** The picture on screen, decoded. It stays until the next one is, so a change never shows a hole. */
  let shown = $state.raw<{ url: string; who: string; atOnce: boolean } | null>(null);
  const waits = $derived(shown?.who !== who);
  /** It is taking longer than a person should look at the wrong one, or at nothing. */
  let late = $state(false);

  const face = $derived(walk ? pictures.best(iconUrls(item)) : null);
  /** Both can be one file: then the page has it already. That of a Light Cone is large all the same, and takes longer to unpack than a key takes to repeat. */
  const quick = $derived(wanted !== null && (atHand(wanted) || (wanted === face && artShape(wanted) !== 'thing' && pictures.seen(wanted))));
  const asked = $derived(walk === 'passes' && !quick ? null : wanted);
  /** The small picture, while the large one is not there and nobody else is to stand here any more. */
  const standIn = $derived(waits && face !== wanted && (late || walk === 'passes') && face && pictures.seen(face) ? face : null);
  /** The same for one whose small picture is only a copy of the large one. */
  const copy = $derived(waits && wanted && face === wanted && artShape(wanted) === 'thing' && (late || walk === 'passes') ? copyOf(wanted) ?? null : null);
  const current = $derived(shown && (shown.who === who || (wanted && !late && !copy)) ? shown.url : null);
  /** The pictures that are on their way out stay as long as that takes. One that is wanted again meanwhile turns round where it is. */
  let leaving = $state.raw<string[]>([]), place = $state.raw<HTMLElement>();
  const layers = $derived([...new Set([...leaving, current, standIn, asked])].filter((url) => url !== null));
  $effect(() => {
    const stay = [current, standIn, asked].filter((url) => url !== null);
    const all = [...new Set([...untrack(() => leaving), ...stay])];
    const stayed = all.filter((url) => stay.includes(url)); // in the order they stand in: one that is moved on the page fades in anew
    const length = melts();
    if (!length) { leaving = stayed; return; }
    leaving = all;
    // The styles move them, and their clock begins with the frame that shows the change. On a busy PC that can be much later than now, so
    // they are asked themselves whether the next one is there. Asking begins what has not begun yet.
    let over = false;
    const timer = setTimeout(async () => {
      const moving = [...place?.querySelectorAll('.picture') ?? []].flatMap((one) => one.getAnimations());
      await Promise.allSettled(moving.map((one) => one.finished));
      if (!over) leaving = stayed;
    }, length);
    return () => { over = true; clearTimeout(timer); };
  });
  const bare = $derived(!current && !copy && (!wanted || late));
  /** The colours of the small pictures that stand in front of a print of themselves, by address. */
  let prints = $state.raw<Record<string, Uint8ClampedArray>>({});

  /** The emblem behind the one before goes as fast as their picture does: where somebody walks past, in half the time. */
  const emblemMelts = (node: Element) => {
    const says = melt(node);
    return (now?: { direction: 'in' | 'out' }) => {
      const how = says(now);
      return walk && now?.direction === 'out' ? { ...how, duration: (how.duration ?? 0) / 2 } : how;
    };
  };

  let waitsSince: number | null = null, patience: ReturnType<typeof setTimeout>;
  function waitFrom(since: number) {
    waitsSince = since;
    clearTimeout(patience);
    patience = setTimeout(() => { late = true; waitsSince = null; }, since + (walk ? STEP : PATIENCE) - performance.now());
  }
  // From the first change on whose picture has not come. The ones after it do not begin to count again.
  $effect(() => {
    if (!waits) return;
    waitFrom(performance.now());
    return () => { clearTimeout(patience); late = false; waitsSince = null; };
  });

  /** How long a picture waits to be measured or printed before it is shown as it is. */
  const MEASURING = 500;
  const soon = <T,>(answer: Promise<T | null>) => Promise.race([answer, new Promise<null>((done) => { setTimeout(done, MEASURING, null); })]);
  /** Files of weapons are mostly empty around a narrow blade, and those of Genshin's paintings beside them. So what is there is measured, and that fills the place. */
  async function frame(img: HTMLImageElement, url: string) {
    const fit = ({ x0, y0, x1, y1 }: Box) => {
      const box = { ratio: ((x1 - x0) * img.naturalWidth) / img.naturalHeight, high: y1 - y0, x: (x0 + x1) / 2, bottom: y1 };
      for (const [name, size] of Object.entries(box)) img.style.setProperty(`--box-${name}`, String(size));
    };
    const asks = measureArt(url), measured = await soon(asks);
    fit(measured?.box ?? { x0: 0, y0: 0, x1: 1, y1: 1 });
    if (!measured) void asks.then((late) => { if (late) fit(late.box); }); // on a busy PC: rather once larger than small for good
  }

  /** What is there when the page opens and was seen before does not fade in again. It leaves like any other, and comes back like any other. */
  let known = $state.raw(untrack(() => (wanted && pictures.seen(wanted) ? wanted : null)));
  $effect(() => { if (known !== wanted) known = null; });
  /** For a place that is new or another one: what stood here has been left behind there, and what stands here now has just come. */
  const begins: Attachment<HTMLElement> = (node) => {
    beginnings.set(node, {
      get waitsSince() { return waitsSince; },
      begin(since) {
        if (waitsSince !== null) waitFrom(since);
        known = null;
        leaving = [];
        if (shown && shown.url !== wanted) shown = null;
        for (const one of node.querySelectorAll('.visible, .emblem')) comeIn(one);
      }
    });
  };

  async function arrived(img: HTMLImageElement, url: string) {
    try { await img.decode(); } catch { if (img.isConnected) pictures.failed(url); return; }
    const shape = artShape(url);
    if (shape === 'thing' || (shape === 'painting' && whole)) await frame(img, url);
    if (shape === 'painting') await curves; // without its curve it would not be seen, and then be there at once
    // The place can be gone by now, and knows nothing of its game or its face then. The picture is loaded all the same, and kept.
    if (img.isConnected && game === 'zenless' && artShape(url) === 'small' && !prints[url] && !walk) await print(url);
    pictures.loaded(url);
    if (!img.isConnected || url !== face || artShape(url) === 'thing') keep(url);
    if (img.isConnected && (url === asked || url === standIn)) shown = { url, who, atOnce: answersKey() };
  }
  async function print(url: string) {
    const pixels = await soon(sample(artSrc(url)));
    if (pixels) prints = { ...prints, [url]: pixels };
  }
  // Who walks past does not wait for a print. It comes to the one that stays, and is there at once when it was made ahead.
  $effect(() => { if (walk === 'stands' && game === 'zenless' && current && current === wanted && artShape(current) === 'small' && !prints[current]) void print(current); });
  /** One that is wanted again while it leaves is still loaded and says so no second time. */
  const waitsFor = (url: string): Attachment<HTMLImageElement> => (img) => {
    img.onload = () => arrived(img, url);
    img.onerror = () => pictures.failed(url);
    if ((url === asked || url === standIn) && img.complete && img.naturalWidth) void arrived(img, url);
  };
</script>

<div class={['art', { walks: walk }]} role={alone ? 'img' : undefined} aria-label={alone ? name : undefined} aria-hidden={alone ? undefined : 'true'}
  style:--reach={reach === undefined ? null : `${reach * 100}cqw`} {@attach begins} bind:this={place}>
  {#if bare || (current && artShape(current) === 'small' && !prints[current])}
    <div class="emblem" transition:emblemMelts>
      <ArtEmblem {game} letter={bare ? name.trim().charAt(0).toUpperCase() : ''} />
    </div>
  {/if}
  {#if copy}<div class="picture thing visible known"><canvas {@attach drawsAsItIs(copy)}></canvas></div>{/if}
  {#each layers as url (url)}
    <div class={['picture', artShape(url), game, { whole, visible: url === current, known: url === known || (url === current && shown?.atOnce), printed: prints[url] }]}>
      {#if prints[url]}<ArtPrint pixels={prints[url]} />{/if}
      <img src={artSrc(url)} alt="" referrerpolicy="no-referrer" draggable="false" {@attach waitsFor(url)} />
    </div>
  {/each}
</div>

<style>
  /* Fills the place it is given; every size below is a share of that. `--stretch` is how many times as high as its place is wide a
     painting may get: more of its sides melt away the higher it is. */
  .art { position: relative; width: 100%; height: 100%; container-type: size; }
  /* A picture goes in this time. Where somebody walks past faces the new one must not stand in the light of the last for long. */
  .walks { --goes: var(--instant); }
  /* Each on a layer of its own for good: painting it into the page again after a fade makes the graphics card build a shader, for
     which the first visit to a pool stood still. And hidden until it is decoded, not only transparent: a transparent picture is
     painted too, and the whole page waits while it is decoded for that. */
  .picture { position: absolute; inset: 0; visibility: hidden; opacity: 0; transition: opacity var(--goes, var(--calm)) linear, visibility var(--goes, var(--calm)); will-change: opacity; }
  /* It comes quickly and the last one goes evenly, so that together they cover the place all the time. One that is decoded already is
     visible before the browser has seen it hidden, and would be there at once. */
  .visible { visibility: visible; opacity: 1; transition: opacity var(--calm) var(--ease-out); }
  @starting-style { .visible { opacity: 0; } }
  .known, :global(:root[data-motion='less']) .picture { transition: none; } /* the other half of the change, `melts`, asks `motionOn` */
  img { position: absolute; max-width: none; user-select: none; }

  /*
   * A painting ends in its own brush strokes, which look right on a dark scene and on a light one, so they are left alone. It
   * melts only where the room ends, along a curve, so that no straight edge shows. On a light scene a long melt of dark paint
   * is a grey smudge: there it is short. `scripts/draw-melts.mjs` draws these curves, and says why they are pictures.
   */
  .painting:not(.whole) {
    --tall: min(100cqh, var(--stretch, 1.8) * 100cqw);
    inset: auto calc(-1 * var(--reach, 0px)) 0; height: var(--tall); overflow: clip; /* what the mask hides must not make a page scroll */
    mask: url('./melt/dark.png') 0 0 / 100% 100%;
  }
  :global([data-mode='light']) .painting:not(.whole) { mask-image: url('./melt/light.png'); }
  /* In a narrow place it gets smaller before its figure would be cut. It stands on the ground, above its name. */
  .painting:not(.whole) img { left: 50%; bottom: 0; height: var(--tall); translate: -50%; }
  /* Genshin's files are cut off flat below the ground the figure stands on. */
  .genshin.painting img { mask: url('./melt/ground.png') 0 0 / 100% 100%; }
  /* A whole one melts only where its own file is cut. */
  .whole.painting img { mask: url('./melt/sides.png') 0 0 / 100% 100%; }
  .whole.genshin.painting img { mask-image: url('./melt/edges.png'); }

  .figure { inset: 0 calc(-1 * var(--reach, 0px)); }
  .figure img { inset: 0; width: 100%; height: 100%; object-fit: contain; object-position: 50% 100%; }
  /* What is measured of it stands on the ground too, close to its name. The empty rest of the file must not make a page scroll. */
  .thing, .whole.painting { overflow: clip; overflow-clip-margin: var(--space-4); }
  .whole.painting { --fit: calc(100cqw + 2 * var(--reach, 0px)); inset: 0 calc(-1 * var(--reach, 0px)); overflow-clip-margin: min(var(--space-4), var(--gutter) - var(--reach, 0px)); }
  :is(.thing, .whole.painting) img {
    left: 50%; top: 100%; height: min(100cqh / var(--box-high, 1), var(--fit, 100cqw) / var(--box-ratio, 1)); /* not `--wide`, which is a length of the whole app */
    translate: calc(-100% * var(--box-x, 0.5)) calc(-100% * var(--box-bottom, 1));
  }

  .thing canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; object-position: 50% 100%; } /* a card fills its file */

  /* A small picture would blur if it were stretched to fill the place, so the emblem does that around it. Both stand in the middle
     of the height that a figure would fill: at its feet they would leave the stage empty above them. */
  .emblem, .small { --emblem: min(88cqw, 88cqh, 34rem); --ground: calc((min(100cqh, var(--stretch, 1.8) * 100cqw) - var(--emblem)) / 2); }
  .emblem { position: absolute; inset: auto 0 var(--ground); margin: 0 auto; width: var(--emblem); aspect-ratio: 1; }
  .small img { inset: auto 0 calc(var(--ground) + var(--emblem) * 0.19); margin: 0 auto; width: calc(var(--emblem) * 0.62); aspect-ratio: 1; object-fit: contain; }
  /* In front of its own print it needs no more than twice the size of the file, and is sharp. */
  .printed img { bottom: 0; width: clamp(min(62cqw, 62cqh, 9rem), min(46cqw, 42cqh), max(15rem, 290px)); }
  /* Some of Genshin's icons are cut off square in the file, so the ring of the emblem holds them. */
  .genshin.small img { border-radius: 50%; }
</style>
