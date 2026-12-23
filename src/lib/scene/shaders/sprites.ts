import { PLANET } from './star_rail';

/** Small things that move on their own: stars, motes and warp streaks. All motion is made of whole turns, so it loops for ever. */
export const SPRITE_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec4 s;
uniform vec2 uRes, uPtr;
uniform float uAspect, uUnit, uPulse, uDim;
uniform int uKind;                                    // 0 stars, 1 motes, 2 streaks
uniform vec3 uLoop;                                   // three slow clocks from 0 to 1
uniform vec3 uInkA, uInkB, uInkC;
uniform float uStrength, uSky;                        // uSky 1 leaves the ground without stars
out vec2 v;
out vec4 ink;
flat out int shape;
const float TAU = 6.2831853;
void main() {
  vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.;
  v = q;
  float a = 1.;
  if (uKind == 0) {
    float beat = .5 + .5 * sin(TAU * (uLoop.x * floor(6. + s.w * 22.) + s.z * 7.));
    bool big = s.w > .955;
    float r = big ? mix(7., 13., fract(s.z * 13.)) * (.72 + .28 * beat) : mix(1., 2.3, s.z * s.z * s.z);
    shape = big ? 1 : 0;
    a = mix(.28, 1., s.z) * (big ? .45 + .55 * beat : .42 + .58 * beat);
    // No star shines through a mountain or a planet.
    if (uSky > .5) a *= smoothstep(.40, .56, s.y);
    else a *= step(${PLANET.r.toFixed(3)}, length((s.xy - vec2(${PLANET.x.toFixed(3)}, ${PLANET.y.toFixed(3)})) * vec2(uAspect, 1.)));
    vec2 at = s.xy * 2. - 1. - uPtr * .012 * (.4 + s.z * 1.6);
    gl_Position = vec4(at + q * (r * uUnit + .5) * 2. / uRes, 0., 1.);
    ink.rgb = s.z > .8 ? uInkC : mix(uInkA, uInkB, step(.5, fract(s.w * 7.)));
  } else if (uKind == 1) {
    float deep = s.z, k = floor(1. + s.w * 3.);
    vec2 at = vec2(
      fract(s.x + uLoop.y * k + .02 * sin(TAU * (uLoop.x * 3. + s.w))),
      fract(s.y + uLoop.y * floor(1. + s.z * 2.) + .015 * sin(TAU * (uLoop.x * 5. + s.x))));
    a = smoothstep(0., .12, at.y) * smoothstep(1., .82, at.y) * (.25 + .6 * deep)
      * (.7 + .3 * sin(TAU * (uLoop.x * floor(4. + s.w * 9.) + s.z)));
    at = at * 1.12 - .06;
    float r = mix(1.4, 5.2, deep * deep * deep);
    shape = 2;
    gl_Position = vec4(at * 2. - 1. - uPtr * .03 * deep + q * (r * uUnit + .5) * 2. / uRes, 0., 1.);
    ink.rgb = s.w > .72 ? uInkB : uInkA;
  } else {
    float z = 1. - fract(s.z + uLoop.z * floor(2. + 3. * s.w)), turn = s.x * TAU;
    vec2 heart = vec2(.24, .10) + uPtr * -.02, dir = vec2(cos(turn) / uAspect, sin(turn)) * 1.6 * mix(.14, 1.25, s.y) * .35;
    float len = .010 + .95 * uPulse;
    vec2 p0 = heart + dir / z, p1 = heart + dir / (z + len * z + .004), along = (p0 - p1) * uRes * .5;
    float L = max(length(along), .001);
    vec2 u = along / L, n = vec2(-u.y, u.x);
    float w = mix(.65, 1.5, s.w) * (1.25 - z) * uUnit * (1. + 1.5 * uPulse) + .5;
    vec2 m = mix(p1, p0, q.x * .5 + .5);
    a = smoothstep(1., .5, z) * mix(.3, 1., max(s.w, uPulse));
    shape = 3;
    gl_Position = vec4(m + (n * w * q.y + u * w * q.x) * 2. / uRes, 0., 1.);
    ink.rgb = s.w > .7 ? uInkC : mix(uInkA, uInkB, step(.5, fract(s.y * 9.)));
  }
  ink.a = a * uStrength * (1. - .6 * uDim);
}`;
export const SPRITE_FS = `#version 300 es
precision mediump float;
in vec2 v;
in vec4 ink;
flat in int shape;
out vec4 o;
void main() {
  float r = dot(v, v), f;
  if (shape == 0) f = smoothstep(1., .15, r);
  else if (shape == 1) { float c = abs(v.x * v.y); f = min(1., max(0., 1. - sqrt(r)) * (.0075 / (c + .0075)) + exp(-34. * r)); }
  else if (shape == 2) f = smoothstep(1., .0, r);
  else f = smoothstep(1., .1, abs(v.y)) * (.2 + .8 * smoothstep(-1., 1., v.x));
  float a = f * ink.a;
  o = vec4(ink.rgb * a, a);
}`;

/**
 * Strokes the director places by hand for each picture: constellation lines, meteors, a passing train, burst sparks.
 * a: start and end in window shares. b: width in units, strength at the start and at the end, shape (0 line, 1 star, 2 disc).
 */
export const STROKE_FLOATS = 11;
export const STROKE_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec4 a;
layout(location = 1) in vec4 b;
layout(location = 2) in vec3 c;
uniform vec2 uRes;
uniform float uUnit;
out vec2 v;
out float along;
flat out vec3 rgb;
flat out vec4 k;                                      // strength at start and end, shape, half width in pixels
void main() {
  vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1., p0 = a.xy * uRes, p1 = a.zw * uRes, d = p1 - p0;
  float L = length(d), w = b.x * uUnit * .5 + 1.;
  vec2 u = L > .01 ? d / L : vec2(1., 0.), n = vec2(-u.y, u.x);
  vec2 at = (p0 + p1) * .5 + u * q.x * (L * .5 + w) + n * q.y * w;
  v = vec2(q.x * (L * .5 + w), q.y * w);
  along = L * .5;
  rgb = c;
  k = vec4(b.yzw, w - 1.);
  gl_Position = vec4(at / uRes * 2. - 1., 0., 1.);
}`;
export const STROKE_FS = `#version 300 es
precision highp float;
in vec2 v;
in float along;
flat in vec3 rgb;
flat in vec4 k;
out vec4 o;
void main() {
  float a;
  if (k.z < .5) {
    float x = clamp(v.x, -along, along), d = length(v - vec2(x, 0.));
    a = mix(k.x, k.y, along > 0. ? x / along * .5 + .5 : 1.);
    a *= clamp(k.w + .5 - d, 0., 1.);
  } else {
    vec2 q = v / (k.w + 1.);
    float r = dot(q, q), c = abs(q.x * q.y);
    a = k.y * (k.z < 1.5 ? min(1., max(0., 1. - sqrt(r)) * (.0075 / (c + .0075)) + exp(-34. * r)) : smoothstep(1., .0, r));
  }
  o = vec4(rgb * a, a);
}`;
