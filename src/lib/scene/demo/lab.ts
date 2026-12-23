// Draws single, repeatable pictures and measures them: contrast against the text colours, light over time, cost per picture.
import { contrast, hex, luminance } from '../color';
import { Director } from '../director';
import { LADDER } from '../governor';
import { Renderer } from '../renderer';
import { paintStill } from '../still';
import type { Look, RGB, SceneGame } from '../types';
import { GOLD, THEMES, rem } from './themes';
export interface Shot {
  game: SceneGame;
  day: boolean;
  hues?: RGB[] | null;
  heat?: number;
  dim?: number;
  w?: number;
  h?: number;
  dpr?: number;
  /** Units per CSS pixel; as the app would have it at this size unless given. */
  unit?: number;
  level?: number;
  bg?: string;
  accent?: string;
}

const inkOf = (s: Shot) => [THEMES[s.game].muted, GOLD].map((c) => hex(c[s.day ? 1 : 0])!);
const canvas = document.querySelector('canvas')!;
const renderer = new Renderer(canvas);
const { gl } = renderer;
let director = new Director();
let level = 0;
let look: Look;

function open(s: Shot, time = 40, seed = 1) {
  const i = s.day ? 1 : 0;
  let n = seed * 7919;
  director = new Director(() => (n = (n * 16807) % 2147483647) / 2147483647);
  director.time = time;
  look = {
    game: s.game,
    day: s.day,
    bg: hex(s.bg ?? THEMES[s.game].bg[i])!,
    accent: hex(s.accent ?? THEMES[s.game].accent[i])!,
    hues: s.hues ?? null,
    ink: inkOf(s),
    heat: s.heat ?? 0.4,
    dim: s.dim ?? 0,
    motion: true
  };
  director.kind = { game: s.game, day: s.day };
  director.setLook(look, true);
  const w = s.w ?? 1360,
    h = s.h ?? 900,
    dpr = s.dpr ?? 1;
  renderer.size(w * dpr, h * dpr, dpr * (s.unit ?? rem(w, h) / 16));
  canvas.style.width = `${w}px`;
  canvas.style.height = `${h}px`;
  level = s.level ?? 0;
}
const draw = (soft = true) => renderer.draw(director.frame(renderer.aspect, renderer.heightUnits), LADDER[level], null, soft);
/** Lets time pass; rare events are decided while pictures are made, so it makes them too. */
const run = (seconds: number, dt = 1 / 30) => {
  for (let t = 0; t < seconds - 1e-6; t += dt) {
    director.step(dt);
    director.frame(renderer.aspect, renderer.heightUnits);
  }
};

/** The pixels of the whole picture, bottom row first. */
function read() {
  const w = canvas.width,
    h = canvas.height,
    px = new Uint8Array(w * h * 4);
  gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  return { w, h, px };
}
const LIN = Float64Array.from({ length: 256 }, (_, i) => luminance([i / 255, i / 255, i / 255]));

/** The lowest contrast of the faintest text colour against any pixel, and the mean luminance. */
function measure(s: Shot, px: ArrayLike<number> = read().px) {
  const inks = inkOf(s).map(luminance),
    faint = s.day ? Math.max(...inks) : Math.min(...inks);
  let worst = Infinity,
    at = 0,
    sum = 0,
    under = 0;
  for (let i = 0; i < px.length; i += 4) {
    const y = 0.2126 * LIN[px[i]] + 0.7152 * LIN[px[i + 1]] + 0.0722 * LIN[px[i + 2]];
    const c = (Math.max(y, faint) + 0.05) / (Math.min(y, faint) + 0.05);
    if (c < worst) {
      worst = c;
      at = i;
    }
    if (c < 4.5) under++;
    sum += y;
  }
  return { worst, rgb: [px[at], px[at + 1], px[at + 2]], mean: sum / (px.length / 4), under: under / (px.length / 4) };
}

/** Milliseconds per picture, with the queue emptied after each one: as in quiet moments, and when everything is redrawn. */
function cost(n = 40) {
  const one = new Uint8Array(4),
    wait = () => gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, one);
  const series = (every: boolean) => {
    const out: number[] = [];
    for (let i = -6; i < n; i++) {
      director.step(1 / 60);
      const t = performance.now();
      draw(every || i % 2 === 0);
      wait();
      if (i >= 0) out.push(performance.now() - t);
    }
    out.sort((a, b) => a - b);
    return { min: out[0], median: out[n >> 1], p90: out[Math.floor(n * 0.9)], mean: out.reduce((a, b) => a + b, 0) / n };
  };
  return { quiet: series(false), full: series(true) };
}

Object.assign(window, {
  lab: {
    open,
    draw,
    run,
    read,
    measure,
    cost,
    contrast,
    still: (s: Shot, w: number, h: number, unit = rem(w, h) / 16) => {
      open(s);
      const at = document.createElement('canvas');
      paintStill(at, look, w, h, unit);
      return at;
    },
    get director() {
      return director;
    },
    renderer
  }
});
