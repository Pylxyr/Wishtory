import { describe, expect, it } from 'vitest';
import { Governor, LADDER, STILL } from './governor';
import { rem } from './demo/themes';
import { canvasFor } from './renderer';

const at = (level: number, wait = 8000) => new Governor({ level, wait });

/** A display with its own pace, and a scene whose pictures take `cost` milliseconds at each level. Ticks wait for a late picture. */
class Desk {
  now = 1000;
  drawn = 0;
  levels: number[] = [];
  constructor(
    readonly g: Governor,
    public pace: number,
    public cost: (level: number) => number,
    public busy = 0
  ) {}

  run(seconds: number) {
    const end = this.now + seconds * 1000;
    while (this.now < end) {
      let took = this.busy;
      if (this.g.level === STILL) {
        if (this.now + this.g.memory.wait > end) {
          this.now = end;
          break;
        }
        this.now += this.g.memory.wait;
        this.g.wake(this.now);
        this.note();
        continue;
      }
      if (this.g.tick(this.now)) {
        took += this.cost(this.g.level);
        this.drawn++;
      }
      this.note();
      this.now += Math.max(1, Math.ceil((took - 0.01) / this.pace)) * this.pace;
    }
    return this;
  }
  private note() {
    if (this.levels.at(-1) !== this.g.level) this.levels.push(this.g.level);
  }
}
const HZ60 = 1000 / 60;
/** Cost that follows the number of pixels, plus a fixed part. */
const pixels =
  (full: number, fixed = 1) =>
  (l: number) =>
    fixed + full * LADDER[l].scale ** 2;

describe('ladder', () => {
  it('gives up resolution first, then sprites, then the frame rate, then motion', () => {
    const steps = LADDER.slice(1).map((q, i) =>
      q.scale < LADDER[i].scale ? 'scale' : q.sprites < LADDER[i].sprites ? 'sprites' : q.fps === 30 ? 'fps' : 'still'
    );
    expect(steps).toEqual(['scale', 'scale', 'scale', 'sprites', 'fps', 'still']);
  });
});

describe('governor', () => {
  it('leaves a computer that keeps up alone', () => {
    const d = new Desk(new Governor(), HZ60, () => 5).run(120);
    expect(d.levels).toEqual([0]);
    expect(d.drawn).toBeGreaterThan(120 * 60 * 0.99);
  });

  it('goes down one step at a time until the pictures fit', () => {
    const d = new Desk(new Governor(), HZ60, pixels(30)).run(7);
    expect(d.levels).toEqual([0, 1, 2]);
    expect(LADDER[d.g.level].scale).toBe(0.62);
  });

  it('reaches a still picture on a computer that can carry nothing, and soon', () => {
    const d = new Desk(new Governor(), HZ60, () => 90).run(5);
    expect(d.levels.at(-1)).toBe(STILL);
    expect(d.levels).toEqual([...d.levels].sort((a, b) => a - b));
  });

  it('does not blame the scene for a slow display', () => {
    const d = new Desk(new Governor(), 1000 / 30, () => 5).run(90);
    expect(d.levels).toEqual([0]);
    expect(d.g.pace).toBeCloseTo(1000 / 30, 0);
  });

  it('does not blame the scene for a busy page', () => {
    const d = new Desk(new Governor(), HZ60, () => 3).run(5);
    d.busy = 40;
    d.run(8);
    expect(d.levels).toEqual([0]);
    d.busy = 0;
    expect(d.run(20).levels).toEqual([0]);
  });

  it('ignores a few late pictures', () => {
    const d = new Desk(new Governor(), HZ60, () => 5);
    for (let i = 0; i < 20; i++) {
      d.run(2);
      d.now += 80;
    }
    expect(d.levels).toEqual([0]);
  });

  it('climbs back when the load goes away', () => {
    const d = new Desk(new Governor(), HZ60, pixels(50)).run(12);
    expect(d.g.level).toBeGreaterThanOrEqual(3);
    d.cost = () => 4;
    expect(d.run(200).g.level).toBe(0);
  });

  it('does not see-saw: failed tries to climb get rarer', () => {
    const d = new Desk(new Governor(), HZ60, pixels(30)).run(3600);
    const tries = d.levels.filter((l) => l === 1).length;
    expect(Math.min(...d.levels.slice(2))).toBe(1);
    expect(tries).toBeLessThanOrEqual(12);
    expect(d.g.memory.wait).toBeGreaterThan(300_000);
  });

  it('tries again after a rest when it had to stand still', () => {
    const d = new Desk(new Governor(), HZ60, () => 90).run(5);
    expect(d.g.level).toBe(STILL);
    d.cost = () => 4;
    d.run(d.g.memory.wait / 1000 + 1);
    expect(d.drawn).toBeGreaterThan(30);
    expect(d.g.level).toBeLessThan(STILL);
  });

  it('draws no more than about a hundred pictures a second, at an even pace', () => {
    for (const [hz, wanted] of [
      [60, 60],
      [75, 75],
      [100, 100],
      [120, 60],
      [144, 72],
      [165, 82.5],
      [240, 80]
    ]) {
      const d = new Desk(new Governor(), 1000 / hz, () => 1).run(10);
      expect(d.levels).toEqual([0]);
      expect(Math.abs(d.drawn / 10 - wanted)).toBeLessThan(wanted * 0.04);
    }
  });

  it('halves the frame rate on the 30 fps step', () => {
    const d = new Desk(at(5), HZ60, () => 20).run(6);
    expect(d.levels).toEqual([5]);
    expect(Math.abs(d.drawn / 6 - 30)).toBeLessThan(2);
  });

  it('takes a long gap for a pause, not for a slow picture', () => {
    const d = new Desk(new Governor(), HZ60, () => 5);
    for (let i = 0; i < 30; i++) {
      d.run(0.7);
      d.now += 5000;
    }
    expect(d.levels).toEqual([0]);
  });

  it('measures the display again after a reset, and draws the first picture at once', () => {
    const g = new Governor(),
      d = new Desk(g, HZ60, () => 3).run(3);
    g.reset(true);
    expect(g.tick(d.now)).toBe(true);
    d.pace = 1000 / 144;
    d.run(3);
    expect(g.pace).toBeCloseTo(1000 / 144, 1);
  });

  it('survives a broken saved level', () => {
    for (const v of [NaN, -3, 99, 2.7]) {
      expect(LADDER[at(v, v).level]).toBeDefined();
      expect(at(v, v).memory.wait).toBe(8000);
    }
  });

  it('remembers across starts how long to wait before it climbs', () => {
    const d = new Desk(new Governor(), HZ60, pixels(30)).run(400),
      { level, wait } = d.g.memory;
    expect(wait).toBeGreaterThan(40_000);
    const next = new Desk(new Governor({ level, wait }), HZ60, pixels(30)).run(wait / 1000 - 1);
    expect(next.levels).toEqual([level]);
  });

  it('draws 30 pictures a second while something else is in front, and climbs only after that', () => {
    const d = new Desk(at(2), HZ60, () => 4);
    d.g.ease(true);
    d.run(60);
    expect(Math.abs(d.drawn / 60 - 30)).toBeLessThan(1);
    expect(d.levels).toEqual([2]);
    d.g.ease(false);
    d.run(30);
    expect(d.g.level).toBe(0);
  });
});

describe('canvas size', () => {
  // Every size of the design at every usual display scale: real pixels, and the units the root font size gives there.
  const SIZES = `640x480 960x504 960x1008 1280x640 1280x720 1366x768 1536x864 1920x1080 2560x1080 2560x1440 3440x1440 3840x1600
    3840x2160 5120x1440 1080x1920`;
  const windows = SIZES.split(/\s+/).flatMap((size) =>
    [1, 1.25, 1.5, 2].map((dpr): [string, number, number, number] => {
      const [w, h] = size.split('x').map(Number);
      return [`${size} at ${dpr}`, w, h, (dpr * rem(w / dpr, h / dpr)) / 16];
    })
  );
  const moving = LADDER.slice(0, 4);

  it('gets smaller with every step of resolution, on large windows too', () => {
    for (const [name, w, h, unit] of windows) {
      const sizes = moving.map((q) => canvasFor(w, h, unit, q.scale)).map((c) => c.w * c.h);
      sizes.slice(1).forEach((s, i) => expect(s / sizes[i], `${name}, step ${i + 1}`).toBeLessThan(0.82));
      expect(sizes[0], name).toBeLessThan(4.8e6);
    }
  });

  it('keeps the dots of the halftone the same size on the screen at every step', () => {
    for (const [name, w, h, unit] of windows)
      for (const q of moving) {
        const { k, cell } = canvasFor(w, h, unit, q.scale);
        expect(Number.isInteger(cell), name).toBe(true);
        expect(cell / k, name).toBeCloseTo(Math.round(6.2 * unit), 6);
      }
  });

  it('gives small windows every pixel', () => {
    for (const [name, w, h, unit] of windows.filter(([, w, h]) => w * h <= 2560 * 1440))
      expect(canvasFor(w, h, unit, 1), name).toMatchObject({ w, h, k: 1 });
  });
});
