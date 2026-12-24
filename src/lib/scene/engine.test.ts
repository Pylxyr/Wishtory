import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Director } from './director';
import { Engine, type Painter } from './engine';
import { STILL } from './governor';
import { Keeper } from './keeper';
import type { SceneCanvas } from './renderer';
import type { Look, Memory, SceneNews } from './types';

const HZ60 = 1000 / 60;
let frames: Map<number, (now: number) => void>;
let ids = 0;

beforeEach(() => {
  vi.useFakeTimers();
  frames = new Map();
  vi.stubGlobal('requestAnimationFrame', (f: (now: number) => void) => (frames.set(++ids, f), ids));
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id));
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** One display tick after the other. `took` is how long the page or the card holds the next tick up. */
function ticks(n: number, took = HZ60) {
  for (let i = 0; i < n; i++) {
    vi.advanceTimersByTime(took);
    const due = [...frames.values()];
    frames.clear();
    for (const f of due) f(performance.now());
  }
}
const seconds = (s: number) => ticks(Math.round(s * 60));

const LOOK: Look = {
  game: 'genshin',
  day: false,
  bg: [0.05, 0.06, 0.12],
  accent: [0.9, 0.8, 0.6],
  ink: [[0.7, 0.7, 0.75]],
  hues: null,
  heat: 0,
  dim: 0,
  motion: true
};

interface Drawn {
  game: string;
  day: boolean;
  scale: number;
  soft: boolean;
  veil: number | null;
  size: string;
  time: number;
  pulse: number;
  strokes: number;
}

/** Stands in for the graphics card: notes what it was asked to draw. */
class Card implements Painter {
  drawn: Drawn[] = [];
  /** Games whose programs are not built yet, and games whose programs the driver refuses. */
  building = new Set<string>();
  refused = new Set<string>();
  held = false;
  aspect = 1.6;
  heightUnits = 900;
  private at = '';
  size(w: number, h: number) {
    this.at = `${w}x${h}`;
  }
  prepare({ game }: { game: string }) {
    if (this.refused.has(game)) throw new Error('refused');
    return !this.building.has(game);
  }
  hold() {
    this.held = true;
  }
  release() {
    this.held = false;
  }
  build() {}
  destroy() {}
  draw: Painter['draw'] = (f, q, veil, soft = true) => {
    this.prepare(f.kind);
    const { kind, time, pulse, strokeCount } = f;
    this.drawn.push({ ...kind, scale: q.scale, soft, veil: veil && veil.gone, size: this.at, time, pulse, strokes: strokeCount });
  };
  /** What was drawn since the last time this was asked. */
  take() {
    return this.drawn.splice(0);
  }
}

function open(look: Partial<Look> = {}, memory: Memory | null = null, size: [number, number] = [1360, 900]) {
  const card = new Card(),
    news: SceneNews[] = [],
    canvas = new EventTarget(),
    director = new Director(() => 0.5),
    engine = new Engine(canvas as unknown as SceneCanvas, (n) => news.push(n), memory, card, director);
  const want = { ...LOOK, ...look };
  engine.look({ ...want });
  engine.size(...size, 1);
  return {
    card,
    news,
    canvas,
    director,
    engine,
    kinds: () => news.map((n) => n.kind),
    /** Changes some of what the page wants. */
    set(change: Partial<Look>) {
      Object.assign(want, change);
      engine.look({ ...want });
    }
  };
}

describe('start', () => {
  it('says a picture is there only two frames after it was drawn', () => {
    const { card, kinds } = open();
    ticks(1);
    expect(card.drawn.length).toBe(1);
    expect(kinds()).toEqual([]);
    ticks(1);
    expect(kinds()).toEqual([]);
    ticks(1);
    expect(kinds()).toEqual(['drawn']);
    seconds(2);
    expect(kinds()).toEqual(['drawn']);
  });

  it('says it for a still scene too, and draws that once', () => {
    const { card, kinds } = open({ motion: false });
    seconds(3);
    expect(card.drawn.length).toBe(1);
    expect(kinds()).toEqual(['drawn']);
  });

  it('says it again when a lost context came back, and never for a picture that was lost', () => {
    const { canvas, kinds } = open();
    ticks(2);
    canvas.dispatchEvent(new Event('webglcontextlost'));
    seconds(1);
    expect(kinds()).toEqual(['lost']);
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    seconds(1);
    expect(kinds()).toEqual(['lost', 'drawn']);
  });

  it('begins one step down in a very large window, unless an earlier start knows better', () => {
    const first = (memory: Memory | null, size: [number, number]) => {
      const { card } = open({}, memory, size);
      ticks(1);
      return card.drawn[0].scale;
    };
    expect(first(null, [1920, 1080])).toBe(1);
    expect(first(null, [3840, 2160])).toBe(0.8);
    expect(first({ level: 0, wait: 8000 }, [3840, 2160])).toBe(1);
  });
});

describe('a refused program', () => {
  it('ends the scene and says so instead of leaving the old game on', () => {
    const { card, news, kinds, set } = open();
    seconds(1);
    card.take();
    card.refused.add('zenless');
    set({ game: 'zenless' });
    seconds(4);
    expect(kinds()).toEqual(['drawn', 'failed']);
    expect(news.length).toBe(2);
    expect(card.drawn.length).toBe(0);
    expect(frames.size).toBe(0);
  });
});

describe('work per picture', () => {
  it('stays at half the soft pictures while the pointer moves', () => {
    const { card, engine } = open();
    seconds(3);
    card.take();
    for (let i = 0; i < 120; i++) {
      engine.pointer(Math.sin(i / 9), Math.cos(i / 7));
      ticks(1);
    }
    const drawn = card.take();
    expect(drawn.length).toBe(120);
    expect(drawn.filter((d) => d.soft).length).toBe(60);
  });

  it('draws a dragged window once per frame, at its last size', () => {
    for (const motion of [true, false]) {
      const { card, engine } = open({ motion });
      seconds(3);
      card.take();
      for (let i = 1; i <= 30; i++) {
        engine.size(1360 + i, 900, 1);
        engine.size(1360 + i, 900 + i, 1);
        expect(card.drawn.length).toBe(i - 1);
        ticks(1);
        expect(card.drawn.length).toBe(i);
        expect(card.drawn[i - 1].size).toBe(`${1360 + i}x${900 + i}`);
      }
    }
  });

  it('halves the pictures without focus and stops without a window', () => {
    const { card, engine } = open();
    seconds(3);
    engine.focus(false);
    ticks(10);
    card.take();
    seconds(2);
    expect(Math.abs(card.take().length - 60)).toBeLessThan(3);
    engine.shown(false);
    seconds(2);
    expect(card.take().length).toBe(0);
    engine.shown(true);
    engine.focus(true);
    ticks(10);
    card.take();
    seconds(1);
    expect(card.take().length).toBe(60);
  });

  it('keeps a sharp picture when the computer can carry no movement', () => {
    const { card, news } = open({}, { level: STILL - 1, wait: 8000 });
    for (let i = 0; i < 200 && !news.some((n) => n.kind === 'level' && n.level === STILL); i++) ticks(1, card.take().length ? 150 : HZ60);
    ticks(400);
    expect(card.drawn.at(-1)).toMatchObject({ scale: 1, soft: true });
    const n = card.drawn.length;
    ticks(5);
    expect(card.drawn.length).toBe(n);
  });
});

describe('motion turned off', () => {
  it('ends a change of game on the new one', () => {
    const { card, set } = open();
    seconds(3);
    set({ game: 'zenless' });
    seconds(0.4);
    expect(card.drawn.at(-1)).toMatchObject({ game: 'zenless' });
    expect(card.drawn.at(-1)!.veil).toBeGreaterThan(0);
    set({ motion: false });
    seconds(1);
    expect(card.drawn.at(-1)).toMatchObject({ game: 'zenless', veil: null });
    expect(card.held).toBe(false);
  });

  it('ends one that still waits for its programs, too', () => {
    const { card, set } = open();
    seconds(3);
    card.building.add('star_rail');
    set({ game: 'star_rail' });
    seconds(0.2);
    set({ motion: false });
    card.building.clear();
    seconds(1);
    expect(card.drawn.at(-1)).toMatchObject({ game: 'star_rail', veil: null });
  });

  it('leaves no half pulse, burst, meteor or star picture behind', () => {
    const { card, engine, set } = open();
    // The first star picture and the first meteor come within twelve seconds.
    let strokes = 0;
    for (let i = 0; i < 60 * 12 && !strokes; i++) {
      ticks(1);
      strokes = card.drawn.at(-1)!.strokes;
    }
    expect(strokes).toBeGreaterThan(0);
    engine.pulse();
    engine.burst(500, 400);
    seconds(0.3);
    expect(card.drawn.at(-1)!.pulse).toBeGreaterThan(0);
    set({ motion: false });
    seconds(1);
    expect(card.drawn.at(-1)).toMatchObject({ pulse: 0, strokes: 0 });
  });
});

describe('entering a game', () => {
  it('starts the pulse with the new game, not on the old one', () => {
    const { card, engine, set } = open();
    seconds(3);
    card.take();
    card.building.add('zenless');
    engine.pulse(); // asked for before the page hands over the new look
    set({ game: 'zenless' });
    seconds(0.5);
    expect(card.take().every((d) => d.game === 'genshin' && d.pulse === 0)).toBe(true);
    card.building.clear();
    seconds(0.5);
    const after = card.take().filter((d) => d.game === 'zenless');
    expect(Math.max(...after.map((d) => d.pulse))).toBeGreaterThan(0.9);
  });

  it('pulses at once when no change is on its way', () => {
    const { card, engine } = open();
    seconds(3);
    engine.pulse();
    ticks(4);
    expect(card.drawn.at(-1)!.pulse).toBeGreaterThan(0);
  });
});

describe('the clock', () => {
  it('starts over with a change of game after an hour, and nothing under way is lost', () => {
    const { card, director, engine, set } = open();
    seconds(3);
    director.time = 5000;
    set({ game: 'star_rail' });
    engine.pulse();
    seconds(0.3);
    expect(director.time).toBeLessThan(41);
    expect(card.drawn.at(-1)!.veil).toBeGreaterThan(0);
    expect(card.drawn.at(-1)!.pulse).toBeGreaterThan(0);
    seconds(2);
    expect(card.drawn.at(-1)!.veil).toBeNull();
  });

  it('starts over by itself under a slow fade when nobody changes the game for half a day', () => {
    const { card, director } = open();
    seconds(3);
    director.time = 12 * 3600 + 1;
    ticks(2);
    expect(director.time).toBeLessThan(41);
    expect(card.drawn.at(-1)!.veil).not.toBeNull();
    seconds(5);
    expect(card.drawn.at(-1)!.veil).toBeNull();
  });
});

describe('keeper', () => {
  const start = () => {
    const seen = { live: false, opened: 0, closed: 0 };
    const k = new Keeper({ live: (on) => (seen.live = on), open: () => seen.opened++, close: () => seen.closed++ });
    return { k, seen };
  };
  /** A context that is lost and not given back, and the new scene that takes over. */
  const lose = (k: Keeper) => {
    k.hear('lost');
    vi.advanceTimersByTime(4100);
  };

  it('shows the still picture at once when a context is lost, and waits for it to come back', () => {
    const { k, seen } = start();
    k.hear('drawn');
    k.hear('lost');
    expect(seen).toEqual({ live: false, opened: 0, closed: 0 });
    vi.advanceTimersByTime(1000);
    k.hear('drawn');
    vi.advanceTimersByTime(10_000);
    expect(seen).toEqual({ live: true, opened: 0, closed: 0 });
  });

  it('starts anew for as many days as the app stays open', () => {
    const { k, seen } = start();
    for (let i = 1; i <= 20; i++) {
      k.hear('drawn');
      vi.advanceTimersByTime(3600_000);
      lose(k);
      expect(seen.opened).toBe(i);
    }
  });

  it('gives up on a scene that never lasts, until another game is opened', () => {
    const { k, seen } = start();
    for (let i = 0; i < 10; i++) k.hear('failed');
    expect(seen).toMatchObject({ live: false, opened: 3 });
    k.retry();
    expect(seen.opened).toBe(4);
    k.hear('drawn');
    k.retry();
    expect(seen).toMatchObject({ live: true, opened: 4 });
  });
});
