import { Director, type Kind } from './director';
import { Governor, LADDER, STILL, type Quality } from './governor';
import { Renderer, type SceneCanvas } from './renderer';
import type { Look, SceneCalls, SceneNews } from './types';

const GAME_FADE = 0.95;
const DAY_FADE = 0.55;
/** The other games' programs are built in quiet moments, one kind at a time, so that changing game never waits. */
const WARM_AFTER = 1.5;

/** Runs a scene on a canvas: the clock, the governor, lost contexts and crossfades. The same in a worker and on the page. */
export class Engine implements SceneCalls {
  private renderer: Renderer;
  private director = new Director();
  private governor: Governor;
  private want: Look | null = null;
  private raf = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private last = -1;
  private visible = true;
  private lost = false;
  private sized = false;
  private drawnOnce = false;
  private fade: { from: number; time: number; way: number } | null = null;
  private warm: Kind[] = [];
  private warmAt = Infinity;
  private dead = false;
  private half = false;

  constructor(
    private canvas: SceneCanvas,
    private tell: (news: SceneNews) => void,
    level = 0
  ) {
    this.renderer = new Renderer(canvas);
    // A scene that ended on a still picture tries again with the lightest moving one.
    this.governor = new Governor(Math.min(level, STILL - 1));
    canvas.addEventListener('webglcontextlost', this.onLost as EventListener);
    canvas.addEventListener('webglcontextrestored', this.onBack as EventListener);
  }

  look(look: Look) {
    const first = !this.want,
      was = this.want;
    this.want = look;
    if (first) this.director.kind = { game: look.game, day: look.day };
    const same = this.director.kind.game === look.game && this.director.kind.day === look.day;
    // Another game or mode waits for its programs; `advance` then starts the crossfade.
    if (same) this.director.setLook(look, first || !look.motion);
    if (was && !was.motion && look.motion) this.governor.reset();
    this.refresh();
  }

  size(width: number, height: number, dpr: number) {
    if (width < 1 || height < 1) return;
    this.renderer.size(width, height, dpr);
    this.sized = true;
    this.governor.reset();
    // Draw in the same task: a canvas that changed size is empty until the next draw.
    if (!this.lost && this.want && this.visible) this.paint();
    this.refresh();
  }

  shown(visible: boolean) {
    if (visible === this.visible) return;
    this.visible = visible;
    this.governor.reset(true);
    this.refresh();
  }

  pointer(x: number, y: number) {
    this.director.point(x, y);
  }

  pulse() {
    if (!this.want?.motion) return;
    this.director.pulse();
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
  /** A scene the governor has stilled still moves while something changes, at the lightest moving level. */
  private get quality(): Quality {
    return this.governor.level === STILL ? LADDER[STILL - 1] : this.governor.quality;
  }
  private get moving() {
    return !!this.want?.motion && (this.governor.level !== STILL || this.director.busy || !!this.fade || this.waiting);
  }

  /** Starts, stops or draws one picture, whichever the present state asks for. */
  private refresh() {
    if (!this.able) return this.stop();
    if (this.moving) {
      this.run();
      return;
    }
    this.stop();
    if (this.want!.motion) {
      this.rest();
      return;
    }
    if (this.waiting) this.change(true);
    this.paint();
  }

  private run() {
    clearTimeout(this.timer);
    if (this.raf) return;
    this.last = -1;
    this.raf = requestAnimationFrame(this.onFrame);
  }

  private stop() {
    clearTimeout(this.timer);
    if (this.raf) cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  /** Still because the computer could not keep up: try again after a rest. */
  private rest() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.governor.wake(performance.now());
      this.tell({ kind: 'level', level: this.governor.level });
      this.refresh();
    }, this.governor.rest);
  }

  private onFrame = (now: number) => {
    this.raf = 0;
    if (!this.able || !this.moving) return this.refresh();
    this.raf = requestAnimationFrame(this.onFrame);
    const level = this.governor.level;
    const draw = level === STILL ? this.last < 0 || now - this.last > 30 : this.governor.tick(now);
    if (this.governor.level !== level) this.tell({ kind: 'level', level: this.governor.level });
    if (!draw) return;
    // A held-up frame slows the scene down for a moment instead of making it jump.
    const dt = this.last < 0 ? 0 : Math.min(0.05, (now - this.last) / 1000);
    this.last = now;
    this.director.step(dt);
    if (this.fade && this.director.time - this.fade.from > this.fade.time) {
      this.fade = null;
      this.renderer.release();
    }
    if (this.waiting && this.renderer.prepare(this.wanted)) this.change(false);
    // The soft field is redrawn every second time, except when it has something quick to show.
    this.half = !this.half;
    this.paint(this.half || this.director.lively || !!this.fade || this.quality.fps === 30);
    this.warmUp();
  };

  private get wanted(): Kind {
    return { game: this.want!.game, day: this.want!.day };
  }

  /** Puts the other game or mode on. The picture before stays on top and fades. */
  private change(cut: boolean) {
    const before = this.director.kind,
      next = this.wanted;
    if (!cut && this.drawnOnce) {
      this.paint();
      this.renderer.hold();
      const game = before.game !== next.game;
      this.fade = {
        from: this.director.time,
        time: game ? GAME_FADE : DAY_FADE,
        way: game ? { genshin: 0, star_rail: 1, zenless: 2 }[next.game] : 3
      };
    }
    this.director.kind = next;
    this.director.setLook(this.want!, true);
    this.governor.reset();
  }

  private paint(soft = true) {
    if (this.lost || !this.sized) return;
    const veil = this.fade ? { gone: Math.min(1, (this.director.time - this.fade.from) / this.fade.time), way: this.fade.way } : null;
    this.renderer.draw(
      this.director.frame(this.renderer.aspect, this.renderer.heightCss),
      this.want!.motion ? this.quality : { ...this.quality, scale: 1, sprites: 1 },
      veil,
      soft
    );
    if (this.drawnOnce) return;
    this.drawnOnce = true;
    this.warmAt = this.director.time + WARM_AFTER;
    const { game, day } = this.director.kind;
    this.warm = [
      { game, day: !day },
      ...(['genshin', 'star_rail', 'zenless'] as const).filter((g) => g !== game).map((g) => ({ game: g, day }))
    ];
    this.tell({ kind: 'drawn' });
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
