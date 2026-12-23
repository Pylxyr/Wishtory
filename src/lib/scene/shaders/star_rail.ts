import { BURST, CAP, DITHER, HEAD, VALUE, WARM, fieldVs } from './common';

/** The galaxy's heart, its tilt and how flat its disc looks. Orbits lie in the same plane. */
export const HEART = { x: 0.62, y: 0.55, tilt: -0.3, flat: 2.7 };
/** The planet: centre in window shares, radius in window heights. */
export const PLANET = { x: 1.0, y: -0.46, r: 0.78 };
/** Half the long side of each orbit in window heights, how fast its light runs (turns per loop) and where it starts. */
export const ORBITS = [
  { r: 0.36, turns: 13, from: 0 },
  { r: 0.62, turns: -8, from: 2 },
  { r: 0.93, turns: 5, from: 4 },
  { r: 1.3, turns: -3, from: 1 },
  { r: 1.95, turns: 2, from: 3 }
];
const f = (n: number) => n.toFixed(4);

export const PLACE = `
const vec2 HEART = vec2(${f(HEART.x)}, ${f(HEART.y)});
const vec3 PLANET = vec3(${f(PLANET.x)}, ${f(PLANET.y)}, ${f(PLANET.r)});
const float FLAT = ${f(HEART.flat)};
const vec2 TILT = vec2(${f(Math.cos(HEART.tilt))}, ${f(Math.sin(HEART.tilt))});
`;

/** Where a point lies in the galaxy: its distance from the heart and its angle along the winding arms. */
const DISC = `
  float t = uTime * .02;
  vec2 q = (uv - HEART) * vec2(uAspect, 1.) + uPtr * .02;
  vec2 p = vec2(TILT.x * q.x + TILT.y * q.y, -TILT.y * q.x + TILT.x * q.y);
  p.y *= FLAT * .62;                                  // the disc is thick, so it looks less flat than the orbits
  float r = length(p), turn = atan(p.y, p.x) + 1.9 * log(r + .16) - t * 1.7;
  vec2 s = vec2(cos(turn), sin(turn));
  float g = r - .62 * max(0., r - .75) * smoothstep(.75, 1.5, r);   // far out, detail stretches along the arms or they fall apart
`;
export const starRailFieldVs = (day: boolean) =>
  fieldVs(
    day,
    DISC +
      `
  vA = fbm(s * (g * 1.5 + .45) * 1.4 + vec2(t * .5, 3.));
  vB = n4(s * (g * 1.7 + .3) * 2.6 + 11. - t * .4);
`
  ).replace('void main', PLACE + 'void main');

export const starRailField = (day: boolean) =>
  HEAD(day) +
  VALUE +
  CAP +
  WARM +
  BURST +
  PLACE +
  `
void main() {
${DISC}
  vec4 a = vA;
  vec2 k = s * (g * 1.7 + .3) * 5.3 + 28. - t * .4;
  float grit = vB.x * .50 + vn(k) * .32 + vn(k * 2.1 + 7.) * .18;
  float wave = .5 + .5 * cos(2. * turn + (a.x - .5) * 4.2);
  // On a very wide window the arms reach further, thinner and in both colours.
  float end = max(1.35, uAspect * .78), wide = smoothstep(.9, 1.7, r);
  float arm = wave * wave * (.35 + 1.3 * smoothstep(.28, .75, a.y)) * smoothstep(end, .1, r) * smoothstep(.0, .26, r) * (1. - .45 * wide);
  arm *= .30 + .95 * smoothstep(.34, .66, grit) - .30 * wide;
  float core = exp(-r * r * 70.), halo = exp(-r * 5.2);
  // One colour lives near the heart, the other in the outer arms. They meet once instead of alternating.
  float outer = smoothstep(.16, .74, r + (a.w - .5) * .5);
  vec3 tint = mix(uA, uB, outer * (1. - wide * smoothstep(.62, .40, a.z)));
  // Pity turns the arms to gold from the heart outwards, with rose where gold ends.
  float gold = min(1., uHeat * 1.15) * smoothstep(.08 + .78 * uHeat, .34 * uHeat - .06, r + (a.x - .5) * .25);
#if DAY
  tint = warmed(tint, gold);
  vec3 pearl = mix(uBg, vec3(1.), .62);
  vec3 c = mix(uBg, pearl, smoothstep(.0, .95, uv.y * .55 + (1. - uv.x) * .55));
  c = mix(c, tint, clamp(arm * 1.15 + halo * .12, 0., .82));
  c = mix(c, vec3(1.), clamp(halo * .30 + uPulse * halo * .5, 0., 1.));
  c = mix(c, mix(uGold, vec3(1., .96, .85), .45), clamp(uHeat * halo * .95, 0., .85));
  c = mix(c, vec3(1., 1. - .015 * uHeat, 1. - .10 * uHeat), core * .9);             // the brightest point stays the middle, gold or not
  c = mix(c, mix(uGold, vec3(1., .95, .80), .5), clamp(burstLight(uv), 0., .9));
#else
  // At night the arms only get as far as embers, in fine threads with dark between them. Gold everywhere at one strength is brown;
  // it shines when it is the brightest thing in the middle of its own glow.
  tint = warmed(tint, gold * mix(.80, .97, exp(-r * 6.)));
  arm *= mix(1., .16 + 1.15 * smoothstep(.40, .68, grit), gold);
  vec3 c = uBg * mix(1.15, .62, smoothstep(0., 1., uv.y * .6 + uv.x * .4));
  c += mix(uA, uB, smoothstep(.35, .65, a.w)) * .10 * smoothstep(.42, .75, vB.z) * smoothstep(.2, .9, r);   // faint gas between the arms
  // Quieter on the left, which holds most of the text, and a little of the night mixed into every arm.
  c += mix(tint, uBg * 3., .16) * arm * mix(.26, .56, smoothstep(.08, .66, uv.x));
  c += warmed(uA, gold * .84) * halo * (.10 + .34 * wave * a.y) * (1. + 1.3 * uPulse - .2 * gold);
  // The heart is the cleanest light of the picture: a paler tint of the colour around it, small and with one bright point. It covers
  // what lies below, since added to red it would turn brown. It stays as it is until soft pity is close.
  float heart = exp(-r * 12.5) * (1. + .5 * uPulse);
  vec3 pale = mix(uA / max(max(uA.r, uA.g), uA.b), vec3(1., .92, .84), .28);
  pale = mix(warmed(pale, smoothstep(.55, .92, uHeat)), vec3(1., .64, .16), smoothstep(.8, 1., uHeat));
  c = mix(c, pale * (.24 + .36 * heart), clamp(heart * 1.7, 0., 1.));
  float b = burstLight(uv);
  c = mix(c, warmed(c, b) * (.25 + .6 * b), b * .9);
#endif
  o = vec4(cap(mix(c, uBg, uDim * .62)), 1.);
}`;

/** The planet's edge at full size, drawn over the field inside the box it fills. */
export const PLANET_VS = `#version 300 es
precision highp float;
uniform float uAspect;
out vec2 v;
${PLACE}
void main() {
  vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  vec2 top = PLANET.xy + (PLANET.z + .24) * vec2(1. / uAspect, 1.), from = vec2(PLANET.x - (PLANET.z + .24) / uAspect, 0.);
  vec2 at = mix(max(from, 0.), min(top, 1.), q);
  v = (at - PLANET.xy) * vec2(uAspect, 1.);
  gl_Position = vec4(at * 2. - 1., 0., 1.);
}`;
export const PLANET_FS = `#version 300 es
precision highp float;
in vec2 v;
out vec4 o;
uniform vec2 uRes, uPtr;
uniform float uDim, uDay, uHeat;
uniform vec3 uBg, uRim, uShade, uInkD, uInkE;
${PLACE}
${DITHER}
void main() {
  vec2 p = v + uPtr * .008;
  float R = length(p), d = R - PLANET.z;
  if (d > .23) discard;
  float px = 1.5 / uRes.y, calm = 1. - .55 * uDim;
  // Light comes from the galaxy's heart, so the edge is bright on that side and dies away along the limb.
  float face = smoothstep(-.15, 1., dot(p, vec2(-.52, .854)) / R), in_ = smoothstep(px, -px, d), out_ = max(d, 0.);
  float haze = 1. - out_ / .23, line = smoothstep(px * 1.25, 0., abs(d));
  // Pity is a sunrise here: gold comes over the edge where it faces the heart and spreads along it.
  float risen = min(1., uHeat * 5.) * smoothstep(.9 - .9 * uHeat, 1.25 - .6 * uHeat, face);
  vec3 rim = risen < .5 ? mix(uRim, uInkE, risen * 2.) : mix(uInkE, uInkD, risen * 2. - 1.);
  vec4 c;
  if (uDay > .5) {
    // A day moon: paler than the sky, its far side melting into it.
    float glow = haze * haze * haze * .60 * face * calm * (1. - in_), body = in_ * (.45 + .5 * face) * calm;
    c = vec4(vec3(1.), 1.) * glow;
    c = mix(c, vec4(mix(vec3(1.), uShade, smoothstep(.0, .62, -d + (1. - face) * .30)), 1.), body);
    c = mix(c, vec4(rim, 1.), line * .55 * face * calm);
  } else {
    c = vec4(uBg * (.42 + .25 * face), 1.) * in_ * .96;
    float air = d > 0. ? haze * haze * haze * haze * .62 : .80 * exp(d * 26.);
    c = mix(c, vec4(rim, 1.), air * face * face * calm);
    c = mix(c, vec4(rim, 1.), line * face * calm);
  }
  o = c + vec4(vec3(grain(gl_FragCoord.xy) / 255.), 0.) * step(.004, c.a);
}`;

/** Orbits as thin ribbons: one strip per orbit, bent into an ellipse here. Costs only the pixels it covers. */
export const ORBIT_STEPS = 160;
export const ORBIT_VS = `#version 300 es
precision highp float;
uniform vec2 uRes, uPtr;
uniform float uAspect, uUnit;
uniform vec4 uOrbit;                                  // half length, light's angle, light's direction, strength
out float side, light;
out vec2 at;
${PLACE}
void main() {
  float a = float(gl_VertexID >> 1) / ${ORBIT_STEPS}. * 6.2831853, s = float(gl_VertexID & 1) * 2. - 1.;
  vec2 e = vec2(uOrbit.x, uOrbit.x / FLAT), p = vec2(cos(a), sin(a)) * e;
  vec2 n = normalize(vec2(cos(a) * e.y, sin(a) * e.x));
  float w = (.55 * uUnit + 1.) / uRes.y;
  p += n * s * w;
  p = vec2(TILT.x * p.x - TILT.y * p.y, TILT.y * p.x + TILT.x * p.y);
  at = HEART + (p - uPtr * .028) / vec2(uAspect, 1.);
  side = s * (.55 * uUnit + 1.);
  float behind = mod(uOrbit.z * (uOrbit.y - a), 6.2831853) / 6.2831853;
  light = uOrbit.w * (.16 + .84 * exp(-behind * 5.5) * smoothstep(1., .985, behind));
  gl_Position = vec4(at * 2. - 1., 0., 1.);
}`;
export const ORBIT_FS = `#version 300 es
precision highp float;
in float side, light;
in vec2 at;
uniform float uUnit, uAspect;
uniform vec2 uPtr;
uniform vec3 uInk;
out vec4 o;
${PLACE}
void main() {
  float a = clamp(.55 * uUnit + .5 - abs(side), 0., 1.) * light;
  float d = length((at - PLANET.xy) * vec2(uAspect, 1.) + uPtr * .008) - PLANET.z;
  a *= smoothstep(-.012, .006, d);
  o = vec4(uInk * a, a);
}`;
