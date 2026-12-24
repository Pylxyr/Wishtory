import { chance } from './chance';
import { Director, type Frame } from './director';
import { canvasFor, starShare } from './renderer';
import { ridge, softPicture } from './still-fields';
import { HEART, ORBITS, PLANET } from './shaders/star_rail';
import type { Look, RGB } from './types';

/** One pixel of the soft layer for this many units, and never more than this many in all: a picture has to be ready within a frame or two. */
const SOFT_SHARE = 6;
const SOFT_PIXELS = 30_000;
const MOST_PIXELS = 1920 * 1200;

const clamp = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const smooth = (a: number, b: number, x: number) => {
  const t = clamp((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};
const css = (c: RGB, a = 1) => `rgb(${c.map((v) => Math.round(v * 255)).join(' ')} / ${a.toFixed(3)})`;
/** Half a step of an 8-bit screen up or down, so that slow gradients never show bands. The same pattern as in the shaders. */
const TILE = 128;
const grain = Float32Array.from({ length: TILE * TILE }, (_, i) => {
  const a = 0.06711056 * (i % TILE) + 0.00583715 * Math.floor(i / TILE),
    b = 52.9829189 * (a - Math.floor(a));
  return b - Math.floor(b) - 0.5;
});
const grainRow = (y: number) => (y % TILE) * TILE;

/**
 * The picture the live scene starts from, painted by the processor: for the moment before the first frame, and for a computer without
 * WebGL2, where it is all there ever is. `w` and `h` in real pixels, `unit` as in `SceneCalls.size`.
 */
export function paintStill(at: HTMLCanvasElement, look: Look, w: number, h: number, unit: number) {
  const small = Math.min(1, Math.sqrt(MOST_PIXELS / (w * h)));
  at.width = Math.max(1, Math.round(w * small));
  at.height = Math.max(1, Math.round(h * small));
  const ctx = at.getContext('2d', { alpha: false });
  if (!ctx) return;
  const director = new Director();
  director.kind = { game: look.game, day: look.day };
  director.setLook(look, true);
  const frame = director.frame(w / h, h / unit),
    image = ctx.createImageData(at.width, at.height);
  paintPixels(frame, image.data, at.width, at.height, unit * small);
  ctx.putImageData(image, 0, 0);
  if (look.game === 'star_rail') orbits(ctx, frame, at.width, at.height, unit * small);
  if (look.game !== 'zenless') stars(ctx, frame, at.width, at.height, unit * small);
}

/** Everything but the small lights: the soft layer enlarged, with the ridge, the planet or the halftone cut sharply out of it. */
export function paintPixels(f: Frame, px: Uint8ClampedArray, w: number, h: number, unit: number) {
  const share = Math.max(SOFT_SHARE, Math.sqrt((w * h) / (unit * unit * SOFT_PIXELS))) * unit,
    fw = Math.max(16, Math.round(w / share)),
    fh = Math.max(9, Math.round(h / share)),
    soft = softPicture(f, fw, fh);
  if (f.kind.game === 'zenless') return halftone(f, soft, fw, fh, px, w, h, unit);
  const genshin = f.kind.game === 'genshin',
    [sr, sg, sb] = f.shade.map((v) => v * 255),
    deep = (f.kind.day ? 0.8 : 0.86) * (1 - 0.5 * f.dim);
  // Where each column stands between two points of the soft layer.
  const left = new Int32Array(w),
    part = new Float32Array(w),
    near = new Float32Array(w);
  for (let x = 0; x < w; x++) {
    const at = Math.min(fw - 1, Math.max(0, ((x + 0.5) / w) * fw - 0.5));
    const l = Math.min(fw - 2, Math.floor(at));
    left[x] = l * 3;
    part[x] = at - l;
    if (genshin) near[x] = 0.21 + ridge(1, ((x + 0.5) / h) * 0.16 + 0.48) * 0.115;
  }
  const row = new Float32Array(fw * 3);
  for (let y = 0; y < h; y++) {
    const v = 1 - (y + 0.5) / h,
      at = Math.min(fh - 1, Math.max(0, v * fh - 0.5)),
      low = Math.min(fh - 2, Math.floor(at)),
      k = at - low;
    for (let x = 0; x < fw; x++)
      for (let i = 0; i < 3; i++) {
        const a = soft[(low * fw + x) * 4 + i];
        row[x * 3 + i] = (a + (soft[((low + 1) * fw + x) * 4 + i] - a) * k) * 255;
      }
    const gy = grainRow(y);
    for (let x = 0, o = y * w * 4; x < w; x++, o += 4) {
      const l = left[x],
        p = part[x],
        g = grain[gy + (x & (TILE - 1))];
      let r = row[l] + (row[l + 3] - row[l]) * p,
        green = row[l + 1] + (row[l + 4] - row[l + 1]) * p,
        b = row[l + 2] + (row[l + 5] - row[l + 2]) * p;
      const inside = near[x] - v;
      if (inside > 0 && inside < 0.17) {
        const fall = 1 - inside / 0.17,
          cut = Math.min(1, inside * h * 0.7) * fall * fall * deep;
        r += (sr - r) * cut;
        green += (sg - green) * cut;
        b += (sb - b) * cut;
      }
      px[o] = r + g;
      px[o + 1] = green + g;
      px[o + 2] = b + g;
      px[o + 3] = 255;
    }
  }
  if (!genshin) planet(f, px, w, h);
}

/** See `PLANET_FS`. */
function planet(f: Frame, px: Uint8ClampedArray, w: number, h: number) {
  const { day } = f.kind,
    aspect = w / h,
    reach = PLANET.r + 0.23,
    thin = 1.5 / h,
    calm = 1 - 0.55 * f.dim,
    [, , , gold, rose] = f.prints;
  const top = Math.max(0, Math.floor((1 - PLANET.y - reach) * h)),
    rim: RGB = [0, 0, 0];
  for (let y = top; y < h; y++) {
    const gy = grainRow(y),
      vy = 1 - (y + 0.5) / h - PLANET.y,
      half = Math.sqrt(Math.max(0, reach * reach - vy * vy)) / aspect,
      to = Math.min(w, Math.ceil((PLANET.x + half) * w));
    for (let x = Math.max(0, Math.floor((PLANET.x - half) * w)); x < to; x++) {
      const vx = ((x + 0.5) / w - PLANET.x) * aspect,
        R = Math.sqrt(vx * vx + vy * vy),
        d = R - PLANET.r;
      if (d > 0.23) continue;
      const face = smooth(-0.15, 1, (vx * -0.52 + vy * 0.854) / R),
        inside = smooth(thin, -thin, d),
        haze = 1 - Math.max(d, 0) / 0.23,
        line = smooth(thin * 1.25, 0, Math.abs(d)),
        risen = Math.min(1, f.heat * 5) * smooth(0.9 - 0.9 * f.heat, 1.25 - 0.6 * f.heat, face),
        body = day ? inside * (0.45 + 0.5 * face) * calm : inside * 0.96,
        glow = haze ** 3 * 0.6 * face * calm * (1 - inside),
        far = smooth(0, 0.62, -d + (1 - face) * 0.3),
        air = day ? line * 0.55 * face * calm : (d > 0 ? haze ** 4 * 0.62 : 0.8 * Math.exp(d * 26)) * face * face * calm,
        g = grain[gy + (x & (TILE - 1))],
        o = (y * w + x) * 4;
      for (let i = 0; i < 3; i++) {
        rim[i] = risen < 0.5 ? f.rim[i] + (rose[i] - f.rim[i]) * risen * 2 : rose[i] + (gold[i] - rose[i]) * (risen * 2 - 1);
        let c = px[o + i] / 255;
        if (day) {
          c += (1 - c) * glow;
          c += (1 + (f.shade[i] - 1) * far - c) * body;
          c += (rim[i] - c) * air;
        } else {
          c += (f.bg[i] * (0.42 + 0.25 * face) - c) * body;
          c += (rim[i] - c) * air;
          c += (rim[i] - c) * line * face * calm;
        }
        px[o + i] = c * 255 + g;
      }
    }
  }
}

/** See `zenlessComp`. The colours are looked up once for each dot. */
function halftone(f: Frame, soft: Float32Array, fw: number, fh: number, px: Uint8ClampedArray, w: number, h: number, unit: number) {
  const { day } = f.kind,
    { cell } = canvasFor(w, h, unit, 1),
    wash = day ? 0.2 : 0.16,
    lines = day ? 0.022 : 0.1;
  // The lattice stands at 45 degrees: `a` counts along x + y, `b` along x - y.
  const across = Math.ceil((w + h) / (2 * cell)) + 2,
    shift = Math.ceil(h / (2 * cell)) + 1,
    dots = new Float32Array(across * across * 4);
  for (let a = 0; a < across; a++)
    for (let b = 0; b < across; b++) {
      const cx = ((a + b - shift + 1) * cell) / w,
        cy = ((a - b + shift) * cell) / h,
        x = Math.min(fw - 1, Math.max(0, cx * fw - 0.5)),
        y = Math.min(fh - 1, Math.max(0, cy * fh - 0.5)),
        l = Math.min(fw - 2, Math.floor(x)),
        t = Math.min(fh - 2, Math.floor(y)),
        i = (t * fw + l) * 4,
        up = i + fw * 4;
      for (let k = 0; k < 4; k++) {
        const p = soft[i + k] + (soft[i + 4 + k] - soft[i + k]) * (x - l),
          q = soft[up + k] + (soft[up + 4 + k] - soft[up + k]) * (x - l);
        dots[(a * across + b) * 4 + k] = p + (q - p) * (y - t);
      }
    }
  const by = 0.5 / cell;
  for (let row = 0; row < h; row++) {
    const y = h - row - 0.5,
      grainy = grainRow(row),
      n = (y * 2) / cell,
      bright = (1 - lines * Math.abs(n - Math.floor(n) - 0.5) * 2) * 255,
      lift = day ? 0.16 + (0.3 * y) / h : 0,
      [pr, pg, pb] = f.bg.map((v) => v + (1 - v) * lift);
    for (let col = 0, o = row * w * 4; col < w; col++, o += 4) {
      const x = col + 0.5,
        gx = (x + y) * by,
        gy = (x - y) * by,
        a = Math.floor(gx),
        b = Math.floor(gy),
        i = (a * across + b + shift) * 4,
        r = dots[i + 3],
        dx = gx - a - 0.5,
        dy = gy - b - 0.5,
        edge = clamp((r * 0.7071 - Math.sqrt(dx * dx + dy * dy)) * cell * 0.8 + 0.5) * Math.min(1, r * 9),
        thin = r * r * wash,
        ink = thin + edge * (1 - thin),
        g = grain[grainy + (col & (TILE - 1))];
      px[o] = (pr + (dots[i] - pr) * ink) * bright + g;
      px[o + 1] = (pg + (dots[i + 1] - pg) * ink) * bright + g;
      px[o + 2] = (pb + (dots[i + 2] - pb) * ink) * bright + g;
      px[o + 3] = 255;
    }
  }
}

/** Tilted ellipses that pass behind the planet, each with a light that trails off behind it. */
function orbits(ctx: CanvasRenderingContext2D, f: Frame, w: number, h: number, unit: number) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, w, h);
  ctx.arc(PLANET.x * w, (1 - PLANET.y) * h, PLANET.r * h, 0, 2 * Math.PI);
  ctx.clip('evenodd');
  ctx.lineWidth = 1.1 * unit;
  const strength = (f.kind.day ? 0.8 : 0.95) * (1 - 0.6 * f.dim);
  ORBITS.forEach((o, n) => {
    const part = (from: number, to: number, alpha: number) => {
      ctx.strokeStyle = css(f.orbitInk, alpha * strength);
      ctx.beginPath();
      // The page counts angles downwards, the scene upwards.
      ctx.ellipse(HEART.x * w, (1 - HEART.y) * h, o.r * h, (o.r / HEART.flat) * h, -HEART.tilt, -from, -to, from < to);
      ctx.stroke();
    };
    const way = Math.sign(o.turns),
      light = f.orbits[n];
    part(0, 2 * Math.PI, 0.16);
    for (let i = 0; i < 24; i++) part(light - way * i * 0.09, light - way * (i + 1) * 0.09, 0.84 * Math.exp(-(i + 0.5) * 0.079));
  });
  ctx.restore();
}

/** The same stars as in the scene, at the same places. See `SPRITE_VS`. */
function stars(ctx: CanvasRenderingContext2D, f: Frame, w: number, h: number, unit: number) {
  const { sprites } = chance(),
    { day, game } = f.kind,
    genshin = game === 'genshin',
    calm = (genshin ? 1 : day ? 0.55 : 0.9) * (1 - 0.6 * f.dim);
  if (genshin && day) return;
  for (let i = 0; i < Math.round((genshin ? 520 : 260) * starShare(w / h)); i++) {
    const [x, y, z, k] = sprites.subarray(i * 4, i * 4 + 4),
      beat = 0.5 + 0.5 * Math.sin(2 * Math.PI * (f.loops[0] * Math.floor(6 + k * 22) + z * 7)),
      big = k > 0.955,
      r = (big ? (7 + 6 * ((z * 13) % 1)) * (0.72 + 0.28 * beat) : 1 + 1.3 * z ** 3) * unit,
      strong = (0.28 + 0.72 * z) * (big ? 0.45 + 0.55 * beat : 0.42 + 0.58 * beat) * (genshin ? smooth(0.4, 0.56, y) : 1) * calm,
      cx = x * w,
      cy = (1 - y) * h;
    if (strong < 0.02 || (!genshin && Math.hypot((x - PLANET.x) * (w / h), y - PLANET.y) < PLANET.r)) continue;
    ctx.fillStyle = css(f.inks[z > 0.8 ? 2 : (k * 7) % 1 < 0.5 ? 0 : 1], strong);
    ctx.beginPath();
    if (big) {
      // Four thin rays.
      const thin = 0.7 * unit;
      for (let p = 0; p < 8; p++) {
        const far = p % 2 ? thin : r * 0.8;
        ctx.lineTo(cx + Math.cos((p * Math.PI) / 4) * far, cy + Math.sin((p * Math.PI) / 4) * far);
      }
    } else ctx.arc(cx, cy, r * 0.75, 0, 2 * Math.PI);
    ctx.fill();
  }
}
