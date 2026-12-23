import type { Memory } from './types';

/**
 * Decides how much of the scene a computer can carry, from real frame times.
 *
 * Late frames alone prove nothing: the display may simply be slow (a remote desktop at 30 Hz), or the page may be busy. So
 * before it takes anything away the governor stops drawing for a few display ticks and looks at how fast they come without the
 * scene. Only when they come clearly faster is the scene the cause.
 */
export interface Quality {
  /** Share of the full resolution, per side. On very large windows full is already less than one to one; see the renderer. */
  scale: number;
  /** Share of the stars, streaks and motes. */
  sprites: number;
  /** 0 is a still picture. */
  fps: 60 | 30 | 0;
}

export const LADDER: readonly Quality[] = [
  { scale: 1, sprites: 1, fps: 60 },
  { scale: 0.8, sprites: 1, fps: 60 },
  { scale: 0.62, sprites: 1, fps: 60 },
  { scale: 0.5, sprites: 1, fps: 60 },
  { scale: 0.5, sprites: 0.5, fps: 60 },
  { scale: 0.5, sprites: 0.5, fps: 30 },
  // One picture that stays may cost what it likes.
  { scale: 1, sprites: 1, fps: 0 }
];
export const STILL = LADDER.length - 1;

/** Nothing here moves fast enough to gain from more than about 100 pictures a second. */
const SHORTEST_GAP = 9.9;
const PROBE_TICKS = 8;
const PROBE_SKIP = 2;
/** A pause this long is a sleeping computer or a hidden window, not a slow frame. */
const PAUSE = 1000;
const FIRST_WAIT = 8_000;
const LONGEST_WAIT = 600_000;
/** A step up that fails within this time makes the next try wait longer; one that lasts makes it come sooner. */
const SETTLED = 60_000;

const median = (v: number[]) => [...v].sort((a, b) => a - b)[v.length >> 1] ?? 0;

export class Governor {
  level: number;
  /** Time between two display ticks, as measured without the scene. */
  pace = 1000 / 60;
  private last = -1;
  private drawn = -1;
  private gaps: number[] = [];
  private late = 0;
  private since = 0;
  private probe: number[] | null = [];
  /** The usual gap when the probe was asked for; 0 when it only measures the display. */
  private accused = 0;
  private quietUntil = 0;
  private patience = 2_000;
  private calmFrom = -1;
  private wait = FIRST_WAIT;
  private climbed = -Infinity;
  private eased = false;

  constructor({ level, wait }: Memory = { level: 0, wait: FIRST_WAIT }) {
    this.level = Math.min(Math.max(0, Math.trunc(level) || 0), STILL);
    this.wait = Math.min(LONGEST_WAIT, Math.max(FIRST_WAIT, wait || 0));
  }

  get memory(): Memory {
    return { level: this.level, wait: this.wait };
  }

  /** Half the pictures while something else is in front. Calm then proves nothing about full speed, so nothing climbs. */
  ease(on: boolean) {
    if (on === this.eased) return;
    this.eased = on;
    this.reset();
  }

  get quality(): Quality {
    return LADDER[this.level];
  }

  /** Time between two pictures at the present level: a whole number of display ticks, so motion stays even. */
  get gap(): number {
    const floor = this.eased || this.quality.fps === 30 ? 30 : SHORTEST_GAP;
    return this.pace * Math.max(1, Math.ceil((floor - 0.05) / this.pace));
  }

  /** Forget timings, not decisions: after the window was hidden, resized or moved to another display. */
  reset(measure = false) {
    this.last = this.drawn = this.calmFrom = -1;
    this.gaps = [];
    this.late = 0;
    if (measure) {
      this.probe = [];
      this.accused = 0;
    } else if (this.accused) {
      this.probe = null;
      this.accused = 0;
    }
  }

  /** Called when a still scene has rested long enough. */
  wake(now: number) {
    if (this.level !== STILL) return;
    this.climb(now);
    this.reset();
  }

  /** One display tick. True when a picture should be drawn now. */
  tick(now: number): boolean {
    const step = this.last < 0 ? 0 : now - this.last;
    this.last = now;
    if (step > PAUSE) {
      this.reset();
      this.last = now;
    }
    if (this.probe) return this.measure(now, step);
    if (this.drawn < 0) return this.draw(now);
    const gap = now - this.drawn;
    if (gap < this.gap - this.pace * 0.5) return false;
    this.watch(now, gap);
    return this.probe ? false : this.draw(now);
  }

  private draw(now: number) {
    this.drawn = now;
    return true;
  }

  private measure(now: number, step: number): boolean {
    const probe = this.probe!;
    // The first picture is not held back for the measurement that opens every run.
    const first = this.drawn < 0;
    if (step > 0) probe.push(step);
    if (probe.length < PROBE_TICKS) return first ? this.draw(now) : false;
    const calm = probe.slice(PROBE_SKIP).sort((a, b) => a - b);
    this.pace = Math.min(50, Math.max(3.9, calm[calm.length >> 2]));
    this.probe = null;
    if (this.accused) this.judge(now);
    this.gaps = [];
    this.late = 0;
    this.since = now;
    this.calmFrom = now;
    return this.draw(now);
  }

  private judge(now: number) {
    const was = this.accused;
    this.accused = 0;
    if (this.pace > was * 0.8) {
      // Just as slow without the scene. Leave it alone, and ask less often.
      this.quietUntil = now + this.patience;
      this.patience = Math.min(60_000, this.patience * 2);
      return;
    }
    this.patience = 2_000;
    if (now - this.climbed < SETTLED) this.wait = Math.min(LONGEST_WAIT, this.wait * 2.5);
    this.climbed = -Infinity;
    this.level = Math.min(STILL, this.level + (was > this.gap * 2.6 ? 2 : 1));
  }

  private watch(now: number, gap: number) {
    if (this.calmFrom < 0) this.calmFrom = this.since = now;
    this.gaps.push(gap);
    if (gap > this.gap + this.pace * 0.6) this.late++;
    const n = this.gaps.length,
      time = now - this.since;
    const swamped = n >= 12 && time > 600 && this.late > n * 0.6;
    const uneven = time > 3_000 && n >= 20 && this.late > n * 0.12;
    if (swamped || uneven) {
      this.calmFrom = now;
      if (now < this.quietUntil) return this.turn(now);
      this.accused = median(this.gaps.filter((g) => !uneven || swamped || g > this.gap + this.pace * 0.6));
      this.probe = [];
      return;
    }
    if (time > 3_000) this.turn(now);
    if (now - this.climbed > SETTLED && this.climbed > 0) {
      this.climbed = -Infinity;
      this.wait = Math.max(FIRST_WAIT, this.wait / 2);
    }
    if (this.level > 0 && !this.eased && now - this.calmFrom > this.wait) this.climb(now);
  }

  private turn(now: number) {
    this.gaps = [];
    this.late = 0;
    this.since = now;
  }

  private climb(now: number) {
    this.level--;
    this.climbed = now;
    this.calmFrom = now;
    this.turn(now);
  }
}
