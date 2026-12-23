import { brightnessLimit, fromLab, GOLD, ROSE, inkOf, lights, mix, toLab } from './color';
import { HEART, ORBITS } from './shaders/star_rail';
import { STROKE_FLOATS } from './shaders/sprites';
import type { Look, RGB, SceneGame } from './types';

/** Which program set a picture needs. */
export interface Kind {
  game: SceneGame;
  day: boolean;
}

/** Everything the renderer needs for one picture. */
export interface Frame {
  kind: Kind;
  /** Seconds since the scene began. */
  time: number;
  /** Slow clocks from 0 to 1: twinkling, drifting, travelling. */
  loops: [number, number, number];
  bg: RGB;
  accent: RGB;
  a: RGB;
  b: RGB;
  gold: RGB;
  rose: RGB;
  /** Colours of small bright things, already within the brightness limit. */
  inks: [RGB, RGB, RGB];
  /** Flat inks at the limit: accent, the art's two colours, gold, rose. */
  prints: [RGB, RGB, RGB, RGB, RGB];
  rim: RGB;
  shade: RGB;
  orbitInk: RGB;
  heat: number;
  dim: number;
  limit: number;
  pointer: [number, number];
  pulse: number;
  pulseAge: number;
  burst: [number, number, number, number];
  band: [number, number];
  /** Where the sky clears for a star picture, and how much. */
  clear: [number, number, number];
  /** Orbit light angles. */
  orbits: number[];
  strokes: Float32Array;
  strokeCount: number;
}

const SPARK: Record<'night' | 'day', RGB> = { night: [1, 0.84, 0.46], day: [0.86, 0.58, 0.06] };
/** Seconds the clock shows at the beginning: by then every slow drift is under way. */
const START = 40;
export const PULSE_TIME = 0.9;
export const BURST_TIME = 1.6;
const SPARKS = 170;
const MAX_STROKES = 200;
const TAU = Math.PI * 2;

const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const wrap = (v: number, by: number) => ((v % by) + by) % by;

/** Star pictures made up for this app, in a unit square: points, then lines between them. */
const PICTURES: { at: [number, number][]; lines: [number, number][] }[] = [
  {
    at: [
      [0, 0.1],
      [0.2, 0.38],
      [0.42, 0.5],
      [0.6, 0.44],
      [0.85, 0.72],
      [1, 0.95],
      [0.5, 0.78],
      [0.66, 0.12]
    ],
    lines: [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 4],
      [4, 5],
      [2, 6],
      [3, 7]
    ]
  },
  {
    at: [
      [0.5, 0],
      [0.34, 0.3],
      [0.66, 0.3],
      [0.1, 0.62],
      [0.9, 0.62],
      [0.5, 0.56],
      [0.24, 0.96],
      [0.76, 0.96]
    ],
    lines: [
      [0, 1],
      [0, 2],
      [1, 5],
      [2, 5],
      [1, 3],
      [2, 4],
      [3, 6],
      [4, 7]
    ]
  },
  {
    at: [
      [0, 0.55],
      [0.22, 0.3],
      [0.5, 0.18],
      [0.78, 0.3],
      [1, 0.55],
      [0.62, 0.62],
      [0.38, 0.62],
      [0.5, 0.98]
    ],
    lines: [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 4],
      [4, 5],
      [0, 6],
      [5, 7],
      [6, 7]
    ]
  },
  {
    at: [
      [0.05, 0.9],
      [0.3, 0.7],
      [0.36, 0.36],
      [0.62, 0.1],
      [0.95, 0.2],
      [0.8, 0.5],
      [0.56, 0.72]
    ],
    lines: [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 4],
      [4, 5],
      [5, 6],
      [6, 1]
    ]
  },
  {
    at: [
      [0, 0.3],
      [0.24, 0.48],
      [0.5, 0.4],
      [0.76, 0.5],
      [1, 0.3],
      [0.5, 0.75],
      [0.5, 1]
    ],
    lines: [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 4],
      [2, 5],
      [5, 6]
    ]
  }
];

interface Drawing {
  picture: number;
  x: number;
  y: number;
  size: number;
  turn: number;
  flip: number;
  born: number;
}
interface Meteor {
  x: number;
  y: number;
  dx: number;
  dy: number;
  born: number;
  time: number;
}
interface Spark {
  angle: number;
  speed: number;
  life: number;
  width: number;
  delay: number;
  star: boolean;
}

/** Turns what the page wants into what each picture shows: it glides, it keeps time and it decides when something rare happens. */
export class Director {
  time = START;
  /** What the canvas shows now. The engine changes it once the next game's programs are ready. */
  kind: Kind = { game: 'genshin', day: false };
  private look: Look | null = null;
  private now = { bg: [0, 0, 0], accent: [0, 0, 0], a: [0, 0, 0], b: [0, 0, 0] } as Record<
    'bg' | 'accent' | 'a' | 'b',
    [number, number, number]
  >;
  private aim = this.now;
  private limit = 0.05;
  private heat = 0;
  private dim = 0;
  private want: [number, number] = [0, 0];
  private lean: [number, number] = [0, 0];
  private pulseAt = -9;
  private burstAt = -9;
  private burstPos: [number, number] = [0.5, 0.5];
  private sparks: Spark[] = [];
  private drawing: Drawing | null = null;
  private nextDrawing = 0;
  private meteor: Meteor | null = null;
  private nextMeteor = 0;
  private trainAt = -99;
  private nextTrain = 0;
  private trainOrbit = 2;
  private bandAt = -99;
  private nextBand = 0;
  private clear: [number, number, number] = [0, 0, 0];
  private travel = 0;
  private settled = 0;
  private strokes = new Float32Array(MAX_STROKES * STROKE_FLOATS);
  private count = 0;

  constructor(private random: () => number = Math.random) {
    this.nextMeteor = this.time + 5 + 6 * random();
    this.nextDrawing = this.time + 2 + 3 * random();
    this.nextTrain = this.time + 6 + 8 * random();
    this.nextBand = this.time + 8 + 8 * random();
  }

  /** `cut` skips the glide: for the first picture, a new game under a crossfade, or motion off. */
  setLook(look: Look, cut = false) {
    const l = lights(look.hues, look.bg, look.accent, look.day);
    this.look = look;
    this.aim = { bg: toLab(look.bg), accent: toLab(look.accent), a: toLab(l.a), b: toLab(l.b) };
    this.limit = brightnessLimit(look.ink, look.bg, look.day);
    this.settled = 0;
    if (cut) this.cut();
  }

  cut() {
    if (!this.look) return;
    this.now = { bg: [...this.aim.bg], accent: [...this.aim.accent], a: [...this.aim.a], b: [...this.aim.b] };
    this.heat = this.look.heat;
    this.dim = this.look.dim;
    this.settled = 9;
  }

  point(x: number, y: number) {
    this.want = [x, y];
  }
  pulse() {
    this.pulseAt = this.time;
  }

  burst(x: number, y: number) {
    this.burstAt = this.time;
    this.burstPos = [x, 1 - y];
    this.sparks = Array.from({ length: SPARKS }, (_, i) => {
      const r = this.random,
        fast = r();
      return {
        angle: r() * TAU,
        speed: 0.16 + 0.85 * fast * fast,
        life: 0.75 + 0.85 * r(),
        width: 1.1 + 2.6 * r() * r(),
        delay: 0.12 * r(),
        star: i % 7 === 0
      };
    });
  }

  /** Ends everything that is only passing: a still picture must not hold half a meteor. */
  calm() {
    this.pulseAt = this.burstAt = this.trainAt = this.bandAt = -99;
    this.drawing = this.meteor = null;
    this.nextDrawing = Math.max(this.nextDrawing, this.time + 4);
    this.nextMeteor = Math.max(this.nextMeteor, this.time + 8);
    this.nextTrain = Math.max(this.nextTrain, this.time + 6);
    this.nextBand = Math.max(this.nextBand, this.time + 8);
  }

  /**
   * Sets the clock back to its start, everything under way included. Shaders count in 32 bits: after some days a step from one
   * picture to the next gets lost in rounding, and movement turns uneven.
   */
  rewind() {
    const by = this.time - START;
    for (const k of ['time', 'pulseAt', 'burstAt', 'nextDrawing', 'nextMeteor', 'trainAt', 'nextTrain', 'bandAt', 'nextBand'] as const)
      this[k] -= by;
    if (this.drawing) this.drawing.born -= by;
    if (this.meteor) this.meteor.born -= by;
  }

  /**
   * True while something is still on its way to where it was asked to be. The lean towards the pointer does not count: it moves the
   * soft light by less than a pixel between two pictures, and it would keep everything busy whenever someone uses the app.
   */
  get busy() {
    return this.settled < 1.6 || this.time - this.pulseAt < PULSE_TIME + 0.1 || this.time - this.burstAt < BURST_TIME + 0.1;
  }

  /** The pulse as it stands now: up within a third of its time, then gently down. */
  private get swell() {
    const p = (this.time - this.pulseAt) / PULSE_TIME;
    return p >= 0 && p < 1 ? smooth(0, 0.3, p) * smooth(1, 0.35, p) : 0;
  }

  step(dt: number) {
    this.time += dt;
    this.travel = wrap(this.travel + (dt / 95) * (1 + 11 * this.swell), 1);
    this.settled += dt;
    const k = 1 - Math.exp(-dt / 0.33),
      slow = 1 - Math.exp(-dt / 0.6);
    for (const c of ['bg', 'accent', 'a', 'b'] as const)
      for (let i = 0; i < 3; i++) this.now[c][i] += (this.aim[c][i] - this.now[c][i]) * k;
    if (this.look) {
      this.heat += (this.look.heat - this.heat) * slow;
      this.dim += (this.look.dim - this.dim) * k;
    }
    for (const i of [0, 1]) this.lean[i] += (this.want[i] - this.lean[i]) * slow * 0.7;
  }

  /** `height` in units, see `SceneCalls.size`. */
  frame(aspect: number, height: number): Frame {
    const { time, kind } = this,
      day = kind.day,
      limit = this.limit;
    const bg = fromLab(this.now.bg),
      accent = fromLab(this.now.accent),
      a = fromLab(this.now.a),
      b = fromLab(this.now.b);
    const gold = GOLD[day ? 'day' : 'night'],
      rose = ROSE[day ? 'day' : 'night'];
    const ink = (c: RGB, strength = 1) => inkOf(c, limit, day, strength),
      white: RGB = [1, 1, 1];
    // At night small lights take all the brightness there is, and strong colour makes them look brighter still.
    let inks: [RGB, RGB, RGB];
    if (!day) inks = [ink(mix(a, white, 0.3)), ink(mix(b, white, 0.25)), ink(mix(mix(a, b, 0.3), white, 0.62))];
    else if (kind.game === 'star_rail') inks = [ink(a), ink(b), ink(accent)];
    else inks = [white, mix(white, a, 0.35), ink(a)];

    const pulse = this.swell,
      age = time - this.pulseAt;
    const boom = time - this.burstAt,
      blast = boom >= 0 && boom < BURST_TIME ? smooth(0, 0.1, boom) * smooth(BURST_TIME, 0.25, boom) : 0;

    this.count = 0;
    this.clear = [0, 0, 0];
    if (this.dim < 0.7) {
      if (kind.game === 'genshin') {
        this.constellation(aspect, inks, day);
        this.meteors(aspect, inks, day);
      }
      if (kind.game === 'star_rail') this.train(aspect, inks);
    }
    if (blast > 0) this.sparkle(boom, aspect, height, SPARK[day ? 'day' : 'night']);

    return {
      kind,
      time,
      bg,
      accent,
      a,
      b,
      gold,
      rose,
      inks,
      limit,
      loops: [wrap(time / 64, 1), wrap(time / 240, 1), this.travel],
      prints: [ink(accent), ink(a), ink(b), ink(gold), ink(rose)],
      rim: ink(mix(accent, a, 0.5)),
      shade: kind.game === 'genshin' ? (day ? ink(mix(a, b, 0.4), 0.72) : mix(bg, [0, 0, 0], 0.3)) : day ? ink(mix(a, b, 0.5), 0.6) : bg,
      orbitInk: ink(mix(accent, a, day ? 0.25 : 0.1)),
      heat: this.heat,
      dim: this.dim,
      pointer: [this.lean[0], this.lean[1]],
      pulse,
      pulseAge: Math.max(0, Math.min(PULSE_TIME, age)),
      burst: [this.burstPos[0], this.burstPos[1], Math.max(0, boom), blast],
      band: this.band(pulse),
      clear: this.clear,
      orbits: ORBITS.map((o) => wrap(o.from + (time / 480) * o.turns * TAU, TAU)),
      strokes: this.strokes,
      strokeCount: this.count
    };
  }

  private stroke(x0: number, y0: number, x1: number, y1: number, width: number, from: number, to: number, shape: 0 | 1 | 2, c: RGB) {
    if (this.count >= MAX_STROKES) return;
    this.strokes.set([x0, y0, x1, y1, width, from, to, shape, c[0], c[1], c[2]], this.count++ * STROKE_FLOATS);
  }

  /** The sky clears a little, lines grow from star to star, stay a while and fade. Mostly on the right, beside the art. */
  private constellation(aspect: number, inks: [RGB, RGB, RGB], day: boolean) {
    const r = this.random;
    if (!this.drawing && this.time > this.nextDrawing) {
      this.drawing = {
        picture: Math.floor(r() * PICTURES.length),
        x: 0.56 + 0.32 * r(),
        y: 0.7 + 0.1 * r(),
        size: 0.26 + 0.08 * r(),
        turn: (r() - 0.5) * 0.9,
        flip: r() < 0.5 ? -1 : 1,
        born: this.time
      };
    }
    const d = this.drawing;
    if (!d) return;
    const age = this.time - d.born,
      end = 17;
    if (age > end) {
      this.drawing = null;
      this.nextDrawing = this.time + 14 + 16 * r();
      return;
    }
    const { at, lines } = PICTURES[d.picture],
      fade = smooth(end, end - 4, age) * (day ? 0.95 : 1);
    const co = Math.cos(d.turn),
      si = Math.sin(d.turn);
    const pts = at.map(([x, y]) => {
      const u = (x - 0.5) * d.size * d.flip,
        v = (0.5 - y) * d.size;
      return [d.x + (co * u - si * v) / aspect - this.lean[0] * 0.008, d.y + si * u + co * v - this.lean[1] * 0.008];
    });
    this.clear = [d.x, d.y, fade * smooth(0, 3, age)];
    const line = inks[0],
      each = 0.75;
    lines.forEach(([i, j], n) => {
      const g = smooth(0, 1, (age - 0.5 - n * each) / 1.1);
      if (g <= 0) return;
      const [x0, y0] = pts[i],
        [x1, y1] = pts[j];
      this.stroke(x0, y0, x0 + (x1 - x0) * g, y0 + (y1 - y0) * g, 1.2, 0.8 * fade, 0.8 * fade, 0, line);
    });
    pts.forEach(([x, y], n) => {
      const first = lines.findIndex((l) => l[0] === n || l[1] === n),
        on = smooth(0, 0.8, age - (n === lines[first][0] ? 0 : 0.5 + first * each + 0.7));
      const beat = 0.8 + 0.2 * Math.sin(this.time * 1.7 + n * 2);
      this.stroke(x, y, x, y, (n % 3 === 0 ? 22 : 15) * (0.6 + 0.4 * on), 0, on * fade * beat, 1, day ? inks[0] : inks[2]);
    });
  }

  private meteors(aspect: number, inks: [RGB, RGB, RGB], day: boolean) {
    const r = this.random;
    if (day) return;
    if (!this.meteor && this.time > this.nextMeteor) {
      const left = r() < 0.5,
        slope = 0.34 + 0.3 * r(),
        far = 0.5 + 0.25 * r();
      this.meteor = {
        x: left ? 0.45 + 0.5 * r() : 0.05 + 0.5 * r(),
        y: 0.82 + 0.16 * r(),
        dx: ((left ? -1 : 1) * far) / aspect,
        dy: -far * slope,
        born: this.time,
        time: 1.3 + 0.5 * r()
      };
    }
    const m = this.meteor;
    if (!m) return;
    const t = (this.time - m.born) / m.time;
    if (t > 1.35) {
      this.meteor = null;
      this.nextMeteor = this.time + 16 + 22 * r();
      return;
    }
    const head = 1 - (1 - Math.min(1, t)) ** 1.7,
      tail = Math.max(0, 1 - (1 - Math.max(0, t - 0.32)) ** 1.7),
      glow = smooth(0, 0.12, t) * smooth(1.35, 0.8, t);
    const at = (k: number): [number, number] => [m.x + m.dx * k, m.y + m.dy * k];
    this.stroke(...at(tail), ...at(head), 2.2, 0, glow, 0, inks[2]);
    this.stroke(...at(head), ...at(head), 15, 0, glow, 1, inks[2]);
  }

  /** A train of lights runs once along an orbit, slowing into the bend that faces us. */
  private train(aspect: number, inks: [RGB, RGB, RGB]) {
    const r = this.random,
      LONG = 15;
    if (this.time > this.nextTrain) {
      this.trainAt = this.time;
      this.trainOrbit = r() < 0.5 ? 1 : 2;
      this.nextTrain = this.time + LONG + 14 + 16 * r();
    }
    const t = (this.time - this.trainAt) / LONG;
    if (t < 0 || t > 1) return;
    const R = ORBITS[this.trainOrbit].r,
      co = Math.cos(HEART.tilt),
      si = Math.sin(HEART.tilt),
      glow = smooth(0, 0.12, t) * smooth(1, 0.86, t);
    const place = (a: number): [number, number] => {
      const x = Math.cos(a) * R,
        y = (Math.sin(a) * R) / HEART.flat;
      return [HEART.x + (co * x - si * y - this.lean[0] * 0.028) / aspect, HEART.y + si * x + co * y - this.lean[1] * 0.028];
    };
    const lead = Math.PI * 0.75 + t * TAU * 0.92,
      car = 0.026 / R,
      room = 0.009 / R;
    for (let i = 0; i < 9; i++) {
      const a = lead - i * (car + room);
      this.stroke(...place(a - car), ...place(a), i ? 3 : 3.6, glow * (i ? 0.75 : 1), glow * (i ? 0.75 : 1), 0, i ? inks[0] : inks[2]);
    }
    this.stroke(...place(lead), ...place(lead), 20, 0, glow, 1, inks[2]);
  }

  /** The tracking band of an old screen rolls up now and then, and while a channel changes. */
  private band(pulse: number): [number, number] {
    if (this.time > this.nextBand) {
      this.bandAt = this.time;
      this.nextBand = this.time + 12 + 14 * this.random();
    }
    if (pulse > 0) return [1.1 - ((this.time - this.pulseAt) / PULSE_TIME) * 1.2, 90 * pulse];
    const t = (this.time - this.bandAt) / 3.4;
    return t >= 0 && t < 1 ? [-0.15 + 1.3 * t, 14 * Math.sin(Math.PI * t)] : [0, 0];
  }

  private sparkle(age: number, aspect: number, height: number, c: RGB) {
    const [ox, oy] = this.burstPos,
      drag = 2.6;
    for (const s of this.sparks) {
      const t = age - s.delay;
      if (t <= 0 || t > s.life) continue;
      const go = (u: number): [number, number] => {
        const run = ((s.speed * (1 - Math.exp(-drag * u))) / drag) * 2.1;
        return [ox + (Math.cos(s.angle) * run) / aspect, oy + Math.sin(s.angle) * run - 0.1 * u * u];
      };
      const fade = smooth(s.life, s.life * 0.45, t) * smooth(0, 0.06, t),
        [x, y] = go(t);
      if (s.star) this.stroke(x, y, x, y, 14 + s.width * 5, 0, fade, 1, c);
      else this.stroke(...go(Math.max(0, t - 0.05 - 0.05 * s.speed)), x, y, s.width * Math.max(1, height / 900), 0, fade, 0, c);
    }
  }
}
