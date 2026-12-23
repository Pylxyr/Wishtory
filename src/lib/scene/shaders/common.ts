/**
 * Every game is drawn in three passes: a small "field" texture with everything soft, a full-size composite with everything
 * sharp, and instanced sprites. Each program is built once per game and mode: DAY is 0 or 1 at compile time.
 */

/**
 * Two kinds of smooth noise. `n4` reads four independent values from a small texture of random bytes, for the grid. `vn` works one
 * value out from the cell number: for single values a pixel needs, that is cheaper than a filtered read.
 */
export const NOISE = `
uniform sampler2D uNoise;
vec4 n4(vec2 p) {
  vec2 i = floor(p), f = p - i;
  f = f * f * (3. - 2. * f);
  return textureLod(uNoise, (i + f + .5) / 256., 0.);
}
const mat2 TURN = mat2(.8, .6, -.6, .8);
vec4 fbm(vec2 p) {
  vec4 s = n4(p) * .60;
  p = TURN * p * 2.03 + 17.1; s += n4(p) * .28;
  p = TURN * p * 2.01 + 31.7; s += n4(p) * .12;
  return s;
}
`;
export const VALUE = `
float vn(vec2 p) {
  vec2 i = floor(p), f = p - i;
  f = f * f * (3. - 2. * f);
  vec2 x = fract(vec2(i.x, i.x + 1.) * .1031), y = fract(vec2(i.y, i.y + 1.) * .1031), a = x * (x + 66.66), b = y * 33.33;
  vec4 d = 2. * x.xyxy * y.xxyy + a.xyxy + b.xxyy;
  d = fract((x.xyxy + y.xxyy + 2. * d) * (x.xyxy + d));
  vec2 m = mix(d.xy, d.zw, f.y);
  return mix(m.x, m.y, f.x);
}
`;

/**
 * The field is drawn as a grid. Everything slow and wide (warps, veils, where a colour lives) is worked out at the grid's points
 * and only blended between them; a pixel then has to add nothing but detail. That is most of the scene's cost saved.
 */
export const GRID_ROWS = 20;
export const fieldVs = (day: boolean, body: string) => `#version 300 es
#define DAY ${day ? 1 : 0}
precision highp float;
precision highp sampler2D;
out vec2 uv;
out vec4 vA, vB, vC;
uniform vec2 uPtr;
uniform float uAspect, uTime;
uniform int uColumns;
${NOISE}
void main() {
  uv = vec2(gl_VertexID % (uColumns + 1), gl_VertexID / (uColumns + 1)) / vec2(uColumns, ${GRID_ROWS});
  gl_Position = vec4(uv * 2. - 1., 0., 1.);
  ${body}
}`;

/** One triangle that covers the view, made from the vertex number alone. */
export const FULL_VS = `#version 300 es
out vec2 uv;
void main() {
  uv = vec2(gl_VertexID == 1 ? 2. : 0., gl_VertexID == 2 ? 2. : 0.);
  gl_Position = vec4(uv * 2. - 1., 0., 1.);
}`;

export const HEAD = (day: boolean, field = true) => `#version 300 es
#define DAY ${day ? 1 : 0}
#define SATURATION ${day ? '1.08' : '1.22'}
#define BLOOM ${day ? '3.6' : '7.'}
precision highp float;
precision highp sampler2D;
in vec2 uv;
${field ? 'in vec4 vA, vB, vC;' : ''}
out vec4 o;
uniform vec2 uRes, uPtr;
uniform float uAspect, uTime, uHeat, uDim, uPulse, uPulseAge, uLimit;
uniform vec3 uBg, uAccent, uA, uB, uGold, uRose;        // base, accent, the art's two lights, five-star gold, rose
uniform vec4 uBurst;
`;

/**
 * The brightness limit. Text sits on this picture, so no pixel may be brighter (night) or darker (day) than uLimit, a relative
 * luminance. Light runs up to it along a curve that never arrives, so bright places keep their shape instead of turning into a
 * flat patch. It works in linear light and keeps the hue. Everything later only mixes capped colours, and a mix of two colours
 * is never brighter than the brighter one.
 */
export const CAP = `
const vec3 LUMA = vec3(.2126, .7152, .0722);
// Relative luminance of a screen colour, by a cubic that stays within a percent of the real curve where it matters here.
float light(vec3 c) { return dot(c * (c * (c * .305306011 + .682171111) + .012522878), LUMA); }
vec3 cap(vec3 c) {
  c = max(mix(vec3(dot(c, LUMA)), c, SATURATION), 0.);  // light at the limit is dark, and dark colours need to be purer to look alive
#if DAY
  c = min(c, 1.);
  float y = light(c), k = uLimit + (1. - uLimit) * .5;
  // Washing out in screen colours gains light more slowly than the arithmetic says, hence the 1.35.
  if (y < k) c = mix(c, vec3(1.), min(1., (uLimit + (k - uLimit) * exp(-(k - y) / (k - uLimit)) - y) / (1. - y) * 1.35));
  return c;
#else
  // Screen colours times the root of the wanted ratio: the curve is steeper than a square, so this never overshoots.
  float y = light(c) + 1e-5;
  return c * sqrt(uLimit * (1. - exp(-y / uLimit)) / y);
#endif
}
`;

/** Interleaved gradient noise: one step of an 8-bit screen, so slow gradients never show bands. */
export const DITHER = `
float grain(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))) - .5; }
`;

/**
 * Gold light. Mixed straight into blue it goes through grey, and as faint gold over a dark ground it is brown. A sunset takes the way
 * through rose, so that is what lies between: `s` from 0, the colour given, to 1, gold.
 */
export const WARM = `
vec3 warmed(vec3 c, float s) { return s < .5 ? mix(c, uRose, s * 2.) : mix(uRose, uGold, s * 2. - 1.); }
`;

/** The light of a burst, small and brightest where it began: the sparks carry the moment, and a wide pool of dim gold is a stain. */
export const BURST = `
float burstLight(vec2 p) {
  if (uBurst.w <= 0.) return 0.;
  float d = length((p - uBurst.xy) * vec2(uAspect, 1.));
  // At night it goes out before the sparks have flown apart, or a dull red ball would stay behind.
  return uBurst.w * (DAY == 1 ? 1. : smoothstep(.55, .12, uBurst.z)) * exp(-d * (BLOOM + 4. * uBurst.z));
}
`;

/** The full-size pass of the soft worlds: the field drawn large, with the grain that hides 8-bit steps. */
export const SOFT_FS = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 o;
uniform sampler2D uField;
${DITHER}
void main() { o = vec4(texture(uField, uv).rgb + grain(gl_FragCoord.xy) / 255., 1.); }`;

/** Two triangles for every cell of the grid. */
export function gridCells(nx: number): Uint16Array {
  const ny = GRID_ROWS,
    out = new Uint16Array(nx * ny * 6),
    row = nx + 1;
  for (let y = 0, i = 0; y < ny; y++)
    for (let x = 0; x < nx; x++, i += 6) {
      const a = y * row + x;
      out.set([a, a + 1, a + row, a + row, a + 1, a + row + 1], i);
    }
  return out;
}
