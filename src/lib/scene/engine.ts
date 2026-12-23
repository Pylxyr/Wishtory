import { Director, type Kind } from './director';
import { Governor, LADDER, STILL, type Quality } from './governor';
import { Renderer, type SceneCanvas } from './renderer';
import type { Look, Memory, SceneCalls, SceneNews } from './types';

const GAME_FADE = 0.95;
const DAY_FADE = 0.55;
/** The other games' programs are built in quiet moments, one kind at a time, so that changing game never waits. */
const WARM_AFTER = 1.5;
/** A window with more pixels than this starts one step down: whether the card can do better shows within seconds. */
const MANY_PIXELS = 4_000_000;
/** The clock starts over at a change of game once it is an hour old, and by itself, under a slow fade, after half a day. */
const OLD = 3600;
const VERY_OLD = 12 * 3600;
const RENEW_FADE = 4;

export type Painter = Pick<
  Renderer,
  'size' | 'aspect' | 'heightUnits' | 'draw' | 'prepare' | 'hold' | 'release' | 'build' | 'destroy'
>;

/** Runs a scene on a canvas: the clock, the governor, lost contexts and crossfades. The same in a worker and on the page. */
export class Engine implements SceneCalls {
  private governor: Governor;
  private want: Look | null = null;
  private raf = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private last = -1;
  private visible = true;
  private front = true;
  private lost = false;
  private sized = false;
  private drawnOnce = false;
  private telling = 0;
  private told: Memory;
  /** A pulse that was asked for. It starts with the next picture, or with the new game if one is on its way. */
  private due = false;
  private fade: { from: number; time: number; way: number } | null = null;
  private warm: Kind[] = [];
  private warmAt = Infinity;
  private dead = false;
  private half = false;

  constructor(
    private canvas: SceneCanvas,
    private tell: (news: SceneNews) => void,
    private memory: Memory | null = null,
    private renderer: Painter = new Renderer(canvas),
    private director = new Director()
  ) {
    // A scene that ended on a still picture tries again with the lightest moving one.
    this.governor = new Governor(memory ? { ...memory, level: Math.min(memory.level, STILL - 1) } : undefined);
    this.told = this.governor.memory;
    canvas.addEventListener('webglcontextlost', this.onLost as EventListener);
    canvas.addEventListener('webglcontextrestored', this.onBack as EventListener);
  }

  look(look: Look) {
    const was = this.want;
    this.want = look;
    if (!was) this.director.kind = { game: look.game, day: look.day };
    if (was?.motion && !look.motion) this.calm();
    // Another game or mode waits for its programs; `move` then starts the crossfade.
    if (!this.waiting) this.director.setLook(look, !was || !look.motion);
    if (was && !was.motion && look.motion) this.governor.reset();
    this.refresh();
  }

  /** Only noted here: while a window is dragged several sizes can arrive between two pictures. */
  size(width: number, height: number, unit: number) {
    if (width < 1 || height < 1) return;
    if (!this.sized && !this.memory && width * height > MANY_PIXELS) this.governor.level = Math.max(1, this.governor.level);
    this.renderer.size(width, height, unit);
    this.sized = true;
    this.governor.reset();
    this.refresh();
  }

  shown(visible: boolean) {
    if (visible === this.visible) return;
    this.visible = visible;
    this.governor.reset(true);
    this.refresh();
  }

  focus(on: boolean) {
    this.front = on;
    this.governor.ease(!on);
    // What was found out while a game had the graphics card says nothing about the next start.
    this.told = this.governor.memory;
  }

  pointer(x: number, y: number) {
    this.director.point(x, y);
  }

  pulse() {
    if (!this.want?.motion) return;
    this.due = true;
    this.refresh();
  }

  burst(x: number, y: number) {
    if (!this.want?.motion) return;
    this.director.burst(x, y);
    this.refresh();
  }

  destroy() {
    this.dead = true;
    this.stop();
    this.canvas.removeEventListener('webglcontextlost', this.onLost as EventListener);
    this.canvas.removeEventListener('webglcontextrestored', this.onBack as EventListener);
    this.renderer.destroy();
  }

  private get able() {
    return !this.dead && !this.lost && this.visible && this.sized && !!this.want;
  }
  private get waiting() {
    const { kind } = this.director;
    return !!this.want && (kind.game !== this.want.game || kind.day !== this.want.day);
  }
  private get moving() {
    return (
      !!this.want?.motion && (this.governor.level !== STILL || this.director.busy || !!this.fade || this.waiting || this.due)
    );
  }

  /** Books the next picture, moving or still, or stops. All changes that arrive before it are drawn once, together. */
  private refresh() {
    clearTimeout(this.timer);
    if (!this.able) return this.stop();
    if (!this.raf) this.raf = requestAnimationFrame(this.onFrame);
  }

  private stop() {
    clearTimeout(this.timer);
    if (this.raf) cancelAnimationFrame(this.raf);
    if (this.telling) cancelAnimationFrame(this.telling);
    this.raf = this.telling = 0;
    this.last = -1;
  }

  private onFrame = (now: number) => {
    this.raf = 0;
    if (!this.able) return;
    try {
      if (this.moving) {
        this.move(now);
        this.refresh();
      } else this.settle();
    } catch {
      // A driver that refuses a program, for example. A frozen scene of the wrong game must not stay behind the page.
      this.dead = true;
      this.stop();
      this.tell({ kind: 'failed' });
    }
  };

  private move(now: number) {
    // A scene the governor has stilled still moves while something changes, at the lightest moving level.
    const still = this.governor.level === STILL,
      quality = still ? LADDER[STILL - 1] : this.governor.quality;
    const draw = still ? this.last < 0 || now - this.last > 30 : this.governor.tick(now);
    this.remember();
    if (!draw) return;
    // A held-up frame slows the scene down for a moment instead of making it jump.
    const dt = this.last < 0 ? 0 : Math.min(0.05, (now - this.last) / 1000);
    this.last = now;
    const { director } = this;
    director.step(dt);
    if (this.fade && director.time - this.fade.from > this.fade.time) {
      this.fade = null;
      this.renderer.release();
    }
    if (this.waiting) {
      if (this.renderer.prepare(this.wanted)) this.change(quality);
    } else if (director.time > VERY_OLD && !this.fade && !director.busy) {
      this.cover(quality, RENEW_FADE, 3, () => director.rewind());
    }
    if (this.due && !this.waiting) {
      this.due = false;
      director.pulse();
    }
    // The soft field is redrawn every second time, except when it has something quick to show.
    this.half = !this.half;
    this.paint(quality, this.half || director.busy || !!this.fade || this.governor.gap > 25);
    this.warmUp();
  }

  /** One picture that stays: motion is off, or the computer could not keep up. In that case it tries again after a rest. */
  private settle() {
    this.last = -1;
    if (this.waiting) this.turn();
    this.paint(LADDER[STILL]);
    if (!this.want!.motion) return;
    this.timer = setTimeout(() => {
      this.governor.wake(performance.now());
      this.remember();
      this.refresh();
    }, this.governor.memory.wait);
  }

  /** Ends everything that is only passing, so that motion can stop at any moment on a clean picture. */
  private calm() {
    this.due = false;
    this.fade = null;
    this.renderer.release();
    this.director.calm();
  }

  private remember() {
    const now = this.governor.memory;
    if (!this.front || (now.level === this.told.level && now.wait === this.told.wait)) return;
    this.told = now;
    this.tell({ kind: 'level', ...now });
  }

  private get wanted(): Kind {
    return { game: this.want!.game, day: this.want!.day };
  }

  private turn() {
    this.director.kind = this.wanted;
    this.director.setLook(this.want!, true);
  }

  /** Puts the other game or mode on. */
  private change(quality: Quality) {
    const game = this.director.kind.game !== this.want!.game,
      way = game ? { genshin: 0, star_rail: 1, zenless: 2 }[this.want!.game] : 3;
    this.cover(quality, game ? GAME_FADE : DAY_FADE, way, () => {
      this.turn();
      if (this.director.time > OLD) this.director.rewind();
    });
    this.governor.reset();
  }

  /** Changes the scene under the picture before, which stays on top and fades. */
  private cover(quality: Quality, time: number, way: number, change: () => void) {
    const before = this.drawnOnce;
    if (before) {
      this.paint(quality);
      this.renderer.hold();
    }
    change();
    this.fade = before ? { from: this.director.time, time, way } : null;
  }

  private paint(quality: Quality, soft = true) {
    const { director, renderer, fade } = this;
    const veil = fade ? { gone: Math.min(1, (director.time - fade.from) / fade.time), way: fade.way } : null;
    renderer.draw(director.frame(renderer.aspect, renderer.heightUnits), quality, veil, soft);
    if (this.drawnOnce) return;
    this.drawnOnce = true;
    this.warmAt = director.time + WARM_AFTER;
    const { game, day } = director.kind;
    this.warm = [
      { game, day: !day },
      ...(['genshin', 'star_rail', 'zenless'] as const).filter((g) => g !== game).map((g) => ({ game: g, day }))
    ];
    // The picture reaches the screen a frame or two after it was drawn, later still from a worker.
    this.telling = requestAnimationFrame(() => {
      this.telling = requestAnimationFrame(() => {
        this.telling = 0;
        this.tell({ kind: 'drawn' });
      });
    });
  }

  private warmUp() {
    if (!this.warm.length || this.director.time < this.warmAt || this.fade) return;
    if (this.renderer.prepare(this.warm[0])) this.warm.shift();
    this.warmAt = this.director.time + 0.25;
  }

  private onLost = (e: Event) => {
    e.preventDefault();
    if (this.dead) return;
    this.lost = true;
    this.drawnOnce = false;
    this.fade = null;
    this.stop();
    this.tell({ kind: 'lost' });
  };

  private onBack = () => {
    if (this.dead) return;
    try {
      this.renderer.build();
      this.lost = false;
      this.governor.reset(true);
      this.refresh();
    } catch {
      this.tell({ kind: 'failed' });
    }
  };
}
