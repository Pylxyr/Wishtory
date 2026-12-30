import { artSrc } from '../backend/client';
import type { CatalogItem } from '../backend/types.gen';
import { artUrls, iconUrls } from '../domain/art';
import { artShape } from '../domain/art-shape';
import { measureArt } from '../scene/measure';
import { pictures } from '../state/pictures.svelte';
import { sample } from './halftone';
import { copyOf, makeCopy } from './small-copy';

/** How many large pictures are held on to: those of all three games, with room for some that were looked up. */
const KEPT = 24;
const kept = new Map<string, HTMLImageElement>();

const load = (url: string) => Object.assign(new Image(), { referrerPolicy: 'no-referrer', fetchPriority: 'low', src: artSrc(url) });

/**
 * Holds on to a large picture after its place on the page is gone. Without this the browser takes the files of the last game
 * apart, megabytes each, in the middle of the collection of what the page left behind, and stands still for two frames.
 */
export function keep(url: string, held = kept.get(url) ?? load(url)): void {
  kept.delete(url); // the one seen last comes last
  kept.set(url, held);
  const [oldest] = kept.keys();
  if (kept.size > KEPT) kept.delete(oldest);
}

/** Whether a large picture is held, so that it can be shown within a frame or two. */
export const atHand = (url: string): boolean => kept.has(url);

/** Somebody whose picture will be asked for: the large one, `whole` as for `Art`, or the icon. */
export interface Coming { item: CatalogItem | undefined; large: boolean; whole?: boolean }

/**
 * Everything `Art` waits for before it shows a picture, or `ItemIcon`. Says what has come: a small copy, which is all a small
 * picture takes, or the file itself; 'none' when the host does not have it.
 */
async function prepare(url: string, { large, whole }: Coming): Promise<'copy' | 'file' | 'none'> {
  if (!large) {
    await makeCopy(url);
    if (copyOf(url)) return 'copy';
  }
  const img = load(url);
  try { await img.decode(); } catch { return 'none'; }
  if (large) {
    if (artShape(url) === 'thing' || (whole && artShape(url) === 'painting')) await measureArt(url);
    if (artShape(url) === 'small') await sample(artSrc(url));
    keep(url, img);
  }
  return 'file';
}

/** Seeing a small copy does not bring the file, and the other way round. Where no copy can be made, the file has to do. */
function isThere(url: string, large: boolean): boolean {
  if (large) return artShape(url) === 'thing' ? atHand(url) : pictures.seen(url);
  const copy = copyOf(url);
  return copy !== undefined && (copy !== null || pictures.seen(url));
}

/**
 * Fetches the pictures of who may be looked at next, in this order and one at a time, so that a change shows them at once and
 * what is on screen never waits for them. Returns what stops it.
 */
export function fetchAhead(coming: readonly Coming[]): () => void {
  let stopped = false;
  void (async () => {
    for (const one of coming) {
      const { item, large } = one;
      for (let url; !stopped && (url = pictures.best(large ? artUrls(item) : iconUrls(item))) && !isThere(url, large);) {
        const came = await prepare(url, one);
        if (came === 'file') pictures.loaded(url); // never for a copy: the file would be taken for one that is there
        else if (came === 'none') pictures.failed(url);
      }
      if (stopped) return;
    }
  })();
  return () => { stopped = true; };
}
