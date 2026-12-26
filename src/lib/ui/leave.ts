import { tick } from 'svelte';
import { linear } from 'svelte/easing';
import type { TransitionConfig } from 'svelte/transition';
import { motionOn } from '../motion/preference';
import { answersKey } from './hand-on';

interface Place {
  /** Since when somebody else stands in for the one who should be there; null when nobody does. */
  readonly waitsSince: number | null;
  /** To begin anew where it stands now. If it has to wait, it has waited since then. */
  begin: (since: number) => void;
}
/** Each large picture on the page, by its element. `Art` enters itself. */
export const beginnings = new WeakMap<Element, Place>();

/**
 * How long pictures melt, in ms, and the curve along which they come: `--calm` and `--ease-out`, by which the styles move them too.
 * `tokens.css` is the only place that says it, and is asked once, when the first one moves.
 */
let said: { length: number; comes: string; along: (x: number) => number } | undefined;
function pace() {
  if (said) return said;
  const tokens = getComputedStyle(document.documentElement), calm = tokens.getPropertyValue('--calm'), comes = tokens.getPropertyValue('--ease-out');
  const length = parseFloat(calm) * (calm.endsWith('ms') ? 1 : 1000); // a build can write "200ms" as ".2s"
  // Svelte wants the curve as a function. The browser knows how far along it is.
  const effect = new KeyframeEffect(null, null, { duration: 1, fill: 'both', easing: comes }), clock = new Animation(effect);
  return (said = { length, comes, along: (x) => { clock.currentTime = x; return effect.getComputedTiming().progress ?? x; } });
}

/** How long something melts now. Nothing does when nothing may move, and for a key. */
export const melts = (): number => (motionOn() && !answersKey() ? pace().length : 0);
/** For what is there again in another place. What comes is there quickly and what leaves goes evenly: together they always cover it. */
export const comeIn = (one: Element): void => { one.animate({ opacity: [0, 1] }, { duration: melts(), easing: pace().comes }); };
/** The same for what Svelte puts there and takes away. It turns round where it is. */
export const melt = (_: Element) => (now?: { direction: 'in' | 'out' }): TransitionConfig =>
  ({ duration: melts(), easing: now?.direction === 'out' ? linear : pace().along, css: (t) => `opacity: ${t}` });

interface Left { art: HTMLElement; box: DOMRect; copy: HTMLElement; parts: { part: HTMLElement; strength: number }[] }

/** What of a place can be seen, as a copy that does not need the place any more. */
function copyOf(art: HTMLElement, floor: HTMLElement, ground: DOMRect): Left {
  const copy = document.importNode(art, false), style = getComputedStyle(art), box = art.getBoundingClientRect(), parts: Left['parts'] = [];
  let around = 1; // where nobody is known yet the whole place cannot be seen
  for (let e = art.parentElement; e && e !== floor; e = e.parentElement) around *= Number(getComputedStyle(e).opacity);
  copy.setAttribute('aria-hidden', 'true');
  copy.dataset.leaves = '';
  for (const own of ['--stretch', '--reach']) copy.style.setProperty(own, style.getPropertyValue(own));
  Object.assign(copy.style, { position: 'absolute', zIndex: '-1', pointerEvents: 'none', left: `${box.x - ground.x}px`, top: `${box.y - ground.y}px`, width: `${box.width}px`, height: `${box.height}px` });
  for (const one of art.querySelectorAll<HTMLElement>('.picture, .emblem')) {
    const { opacity, visibility } = getComputedStyle(one), strength = visibility === 'hidden' ? 0 : around * Number(opacity);
    if (!strength) continue;
    const part = document.importNode(one, true), drawn = one.querySelector('canvas');
    if (drawn) part.querySelector('canvas')?.getContext('2d')?.drawImage(drawn, 0, 0); // a copy of a canvas is empty
    Object.assign(part.style, { visibility: 'visible', opacity: String(strength), transition: 'none' });
    copy.append(part);
    parts.push({ part, strength });
  }
  return { art, box, copy, parts };
}

const stays = (a: DOMRect, b: DOMRect) => [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].every((d) => Math.abs(d) < 1);

/**
 * For stages whose pictures and places change together. Called before the change; what it returns, after it. A picture whose place
 * has gone or is another one now melts away where it stood, under everything else, and is not carried off to where the next one
 * comes. It stays as it is until those have come, so there is no hole. What still stands in the same place is left to `Art`.
 */
export function leaveBehind(floor: HTMLElement): () => void {
  const places = () => [...floor.querySelectorAll<HTMLElement>('.art:not([data-leaves])')], ground = floor.getBoundingClientRect();
  const stood = places().map((art) => copyOf(art, floor, ground));
  // Those who were waited for already are not given more time by another change: the last ones would stand under one name after the other.
  const since = Math.min(performance.now(), ...places().map((art) => beginnings.get(art)?.waitsSince ?? Infinity));
  return () => {
    const now = places(), stayed = new Set(now.filter((art) => stood.some((one) => one.art === art && stays(one.box, art.getBoundingClientRect()))));
    const gone = stood.filter(({ art, parts }) => parts.length && !stayed.has(art));
    floor.prepend(...gone.map(({ copy }) => copy));
    for (const art of now) if (!stayed.has(art)) beginnings.get(art)?.begin(since);
    const there = () => places().every((art) => art.querySelector('.picture.visible, .emblem'));
    const leave = () => {
      if (!floor.isConnected) return;
      if (!there()) { requestAnimationFrame(leave); return; }
      for (const { copy, parts } of gone) {
        const all = parts.map(({ part, strength }) => part.animate({ opacity: [strength, 0] }, { duration: melts(), fill: 'forwards' }).finished);
        void Promise.allSettled(all).then(() => copy.remove());
      }
    };
    void tick().then(leave); // what begins anew has let go of its last picture by then
  };
}
