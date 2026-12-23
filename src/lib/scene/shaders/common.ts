/**
 * Every game is drawn in three passes: a small "field" texture with everything soft, a full-size composite with everything
 * sharp, and instanced sprites. Each program is built once per game and mode: DAY is 0 or 1 at compile time.
 */

/** One triangle that covers the view, made from the vertex number alone. */
export const FULL_VS = `#version 300 es
out vec2 uv;
void main() {
  uv = vec2(gl_VertexID == 1 ? 2. : 0., gl_VertexID == 2 ? 2. : 0.);
  gl_Position = vec4(uv * 2. - 1., 0., 1.);
}`;

export const HEAD = (day: boolean) => `#version 300 es
#define DAY ${day ? 1 : 0}
#define SATURATION ${day ? '1.08' : '1.22'}
precision highp float;
precision highp sampler2D;
in vec2 uv;
out vec4 o;
uniform vec2 uRes, uPtr;
uniform float uAspect, uTime, uHeat, uDim, uPulse, uPulseAge, uLimit;
uniform vec3 uBg, uAccent, uA, uB, uGold;               // base, accent, the art's two lights, five-star gold
uniform vec4 uBurst;
`;

/**
 * Smooth noise from a small texture of random bytes: four independent values for one read. The texture repeats after 256 cells,
 * far more than a window ever shows.
 */
export const NOISE = `
uniform sampler2D uNoise;
vec4 n4(vec2 p) {
  vec2 i = floor(p), f = p - i;
  f = f * f * (3. - 2. * f);
  return texture(uNoise, (i + f + .5) / 256.);
}
const mat2 TURN = mat2(.8, .6, -.6, .8);
vec4 fbm(vec2 p) {
  vec4 s = n4(p) * .53;
  p = TURN * p * 2.03 + 17.1; s += n4(p) * .27;
  p = TURN * p * 2.01 + 31.7; s += n4(p) * .135;
  p = TURN * p * 2.02 + 53.3; s += n4(p) * .065;
  return s;
}
`;

/**
 * The brightness limit. Text sits on this picture, so no pixel may be brighter (night) or darker (day) than uLimit, a relative
 * luminance. Light runs up to it along a curve that never arrives, so bright places keep their shape instead of turning into a
 * flat patch. It works in linear light and keeps the hue. Everything later only mixes capped colours, and a mix of two colours
 * is never brighter than the brighter one.
 */
export const CAP = `
const vec3 LUMA = vec3(.2126, .7152, .0722);
vec3 toLinear(vec3 c) { return mix(c / 12.92, pow((c + .055) / 1.055, vec3(2.4)), step(.04045, c)); }
vec3 toSrgb(vec3 c) { return mix(c * 12.92, 1.055 * pow(max(c, 1e-5), vec3(1. / 2.4)) - .055, step(.0031308, c)); }
vec3 cap(vec3 c) {
  c = max(mix(vec3(dot(c, LUMA)), c, SATURATION), 0.);  // light at the limit is dark, and dark colours need to be purer to look alive
#if DAY
  vec3 l = toLinear(min(c, 1.));
  float y = dot(l, LUMA), k = uLimit + (1. - uLimit) * .5;
  if (y < k) {
    float t = uLimit + (k - uLimit) * exp(-(k - y) / (k - uLimit));
    l = mix(l, vec3(1.), (t - y) / (1. - y));
  }
#else
  vec3 l = toLinear(c);
  float y = dot(l, LUMA) + 1e-5;
  l *= uLimit * (1. - exp(-y / uLimit)) / y;
#endif
  return toSrgb(l);
}
`;

/** Interleaved gradient noise: one step of an 8-bit screen, so slow gradients never show bands. */
export const DITHER = `
float grain(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))) - .5; }
`;

/** Gold light around a burst: a bloom that fades and a ring that runs outwards. */
export const BURST = `
float burstLight(vec2 p) {
  if (uBurst.w <= 0.) return 0.;
  float d = length((p - uBurst.xy) * vec2(uAspect, 1.)), a = uBurst.z, r = 1.15 * (1. - exp(-2.1 * a));
  float ring = exp(-pow((d - r) * (13. - 6. * a), 2.));
  return uBurst.w * (exp(-d * (3. + 4. * a)) * 1.1 + ring * .55);
}
`;
