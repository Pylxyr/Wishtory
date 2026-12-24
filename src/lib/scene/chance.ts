export const NOISE_SIZE = 256;
export const RIDGE_SIZE = 1024;
/** As many stars as the widest window needs; four numbers each. */
export const SPRITES = 1040;

export interface Chance {
  sprites: Float32Array;
  noise: Uint8Array;
  ridge: Float32Array;
}
let made: Chance | null = null;

/** Everything random the pictures are built from. Always the same numbers, so the still picture shows the very place the scene starts from. */
export function chance(): Chance {
  if (made) return made;
  let seed = 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647,
    sprites = new Float32Array(SPRITES * 4),
    noise = new Uint8Array(NOISE_SIZE * NOISE_SIZE * 4),
    half = sprites.length / 2;
  for (let i = 0; i < half; i++) sprites[i] = rnd();
  for (let i = 0; i < noise.length; i++) noise[i] = rnd() * 256;
  const ridge = ridges(RIDGE_SIZE, rnd);
  for (let i = half; i < sprites.length; i++) sprites[i] = rnd();
  return (made = { sprites, noise, ridge });
}

/** Three mountain lines that meet themselves at the ends: sharp far peaks, softer near hills. */
function ridges(n: number, rnd: () => number): Float32Array {
  const out = new Float32Array(n * 4);
  for (let layer = 0; layer < 3; layer++) {
    const line = new Float32Array(n);
    for (let octave = 0; octave < 6; octave++) {
      const cells = (6 + layer * 2) * 2 ** octave,
        knots = Array.from({ length: cells }, rnd),
        amp = 0.55 ** octave * (octave > 3 ? 0.8 - layer * 0.2 : 1);
      for (let i = 0; i < n; i++) {
        const x = (i / n) * cells,
          k = Math.floor(x),
          f = x - k,
          s = layer ? f * f * (3 - 2 * f) : f;
        const v = knots[k] + (knots[(k + 1) % cells] - knots[k]) * s;
        line[i] += amp * (layer === 2 ? v : 1 - Math.abs(v * 2 - 1));
      }
    }
    const lo = Math.min(...line),
      hi = Math.max(...line);
    for (let i = 0; i < n; i++) out[i * 4 + layer] = (line[i] - lo) / (hi - lo);
  }
  return out;
}
