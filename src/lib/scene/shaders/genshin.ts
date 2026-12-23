import { BURST, CAP, DITHER, HEAD, VALUE, WARM, fieldVs } from './common';

/** Night over Teyvat: aurora in the art's colours over a sea of cloud. By day: a clear morning above the same clouds. */
export const genshinFieldVs = (day: boolean) =>
  fieldVs(
    day,
    `
  float t = uTime * .016;
  vec2 q = vec2(uv.x * uAspect, uv.y) + uPtr * .015;
  vec4 w = fbm(q * 1.35 + vec2(t * .7, -t * .4));
  vA = vec4(w.x, w.y, smoothstep(.34, .66, w.w), smoothstep(.0, 1., uv.x + (w.z - .5) * .8));
  // The widest swell of each cloud bank, and where the first curtain of light opens.
  for (int i = 0; i < 3; i++) {
    float f = float(i);
    vB[i] = n4(vec2(q.x * (1.7 - .3 * f) - t * (1.2 + 1.1 * f) + f * 13., uv.y * (5.2 - 1.1 * f) + f * 5. + t * .3)).x;
  }
  vB.w = smoothstep(.34, .66, n4(vec2(q.x * .62 - t * 2., t)).z);
  // How far above the foot of each curtain, and the folds they hang in.
  float x = q.x + (w.x - .5) * .9;
  for (int i = 0; i < 2; i++) {
    float f = float(i);
    vC[i] = uv.y - (.52 + f * .16 + .085 * sin(x * (1.45 + f * .7) + t * (3. - f) + f * 2.4) + .04 * sin(x * 3.9 - t * 5. + f));
  }
  vC.z = x;
  vC.w = .03 * sin(q.x * 1.7 + t * 3.);
`
  );

export const genshinField = (day: boolean) =>
  HEAD(day) +
  VALUE +
  CAP +
  WARM +
  BURST +
  `
uniform sampler2D uRidge;
uniform vec3 uShade;
uniform vec3 uClear;                                 // where the sky clears for a star picture, and how much
void main() {
  float t = uTime * .016, y = uv.y;
  vec2 q = vec2(uv.x * uAspect, y) + uPtr * .015;
  vec4 w = vA;
  float side = w.w;
#if DAY
  vec3 zenith = mix(uBg, uA, .72), horizon = mix(uBg, vec3(1., .985, .955), .85);
  vec3 c = mix(horizon, zenith, smoothstep(.18, 1.1, y + (w.y - .5) * .16));
  c = mix(c, uB, .42 * w.z * smoothstep(.35, .9, y));
  // The sun stands outside the picture; its light comes in from the upper right.
  float sun = exp(-1.7 * length((uv - vec2(.88, 1.)) * vec2(uAspect * .8, 1.)));
  c = mix(c, vec3(1., .985, .94), sun * .85);
  if (y > .34) {
    // A few thin high clouds, drawn out by the wind.
    vec2 p = vec2(q.x * .9 - t * 1.6, y * 4.2 + w.x * 1.6);
    float high = vn(p) * .56 + vn(p * vec2(2.3, 1.9) + 9.) * .29 + vn(p * vec2(5.1, 3.7) + 23.) * .15;
    c = mix(c, vec3(1.), smoothstep(.48, .80, high) * .72 * smoothstep(.36, .6, y));
  }
#else
  vec3 c = mix(uBg * 1.10, uBg * .50, smoothstep(.25, 1.05, y));
  c += mix(uA, uB, side) * .13 * exp(-pow((y - .36) * 3.2, 2.));
  if (y > .34) {
    // Two curtains of aurora. The foot is the brightest part and the light fades upwards in rays, as in a real one.
    float x = vC.z;
    for (int i = 0; i < 2; i++) {
      float f = float(i);
      float up = vC[i];
      float rays = vn(vec2(x * (6. + f * 3.) + f * 40. + w.y * 2., t * 5. + f * 9.)) * .55
        + vn(vec2(x * 19. - f * 21., t * 8. + up * 1.5)) * .45;
      float body = smoothstep(-.05, .035, up) * exp(-max(up, 0.) * mix(8.5, 2.6, rays));
      float reach = i == 0 ? vB.w : w.z;
      vec3 hue = mix(uA, uB, clamp(up * 2.6 + f * .5 + (side - .5) * .6, 0., 1.));
      c += hue * body * (.22 + 1.05 * rays * rays) * reach * (.72 - f * .16) * (1. + .9 * uPulse);
    }
  }
#endif
  if (uClear.z > 0.) {
    vec2 k = (uv - uClear.xy) * vec2(uAspect, 1.);
    float open = uClear.z * exp(-dot(k, k) * 11.);
#if DAY
    c = mix(c, mix(uBg, uA, .95) * .97, open * .52);
#else
    c *= 1. - .66 * open;
#endif
  }
  // Pity brings the dawn: gold behind the far peaks, rose above it, higher and wider the closer it gets. Like a real one it stands
  // where the sun will rise, not along the whole horizon.
  float east = (uv.x - .66) * uAspect, near_ = exp(-east * east * mix(1.5, .62, uHeat));
  float dawn = min(1., uHeat * 1.25) * exp(-max(y - .33, 0.) * mix(11., 5.6, uHeat)) * (.30 + .70 * near_);
#if DAY
  c = mix(c, warmed(c, min(1., dawn * 1.3)), min(.9, dawn * 1.7));
#else
  c = mix(c, warmed(c, dawn) * (.20 + .95 * dawn * dawn), min(.96, dawn * 2.1));
#endif
  if (y < .52) {
    // The sea of cloud: three banks at their own speeds. Their tops catch the light, the depth between them is mist.
    for (int i = 0; i < 3; i++) {
      float f = float(i);
      vec2 p = vec2(q.x * (1.7 - .3 * f) - t * (1.2 + 1.1 * f) + f * 13., y * (5.2 - 1.1 * f) + f * 5. + t * .3);
      float detail = vn(vec2(p.x * 2. + p.y * 1.1, p.y * 2. - p.x * 1.1) + 17.),       // turned, or its cells show as upright edges
         m = vB[i] * .56 + detail * .29 + vn(p * 5.1 + 31.) * .15;
      float e = m * 2. - 1., puff = 1. - e * e / (abs(e) + .14) * 1.5;                 // round heads, narrow gaps
      float top = .30 - .115 * f + (puff - .5) * (.20 + .02 * f) + vC.w * (1. - f);
      float in_ = top - y, d = smoothstep(.0, .035 + .02 * f, in_), rim = d * exp(-max(in_, 0.) * (15. - 3.5 * f));
      float glint = .25 + 1.1 * smoothstep(.30, .72, detail * .5 + w.y * .5);
#if DAY
      vec3 shade = mix(mix(uBg, uA, .70), uB, clamp(side * .9 + f * .1 - .1, 0., 1.) * .8);
      vec3 top_ = mix(vec3(1.), mix(uGold, vec3(1., .97, .88), .35), dawn * (1. - .3 * f));
      c = mix(c, mix(mix(shade, horizon, .20 + .16 * f), top_, clamp(rim * glint * 1.35, 0., 1.)), d * (.70 + .08 * f));
#else
      vec3 lit = mix(uA, uB, clamp(side + (w.y - .5) * .7, 0., 1.));
      lit = warmed(lit, dawn * (.84 - .34 * f));                                         // the near banks still lie in the night
      vec3 deep = mix(uBg * (.80 - .15 * f), lit, .13 - .03 * f);
      c = mix(c, deep, d * (.84 + .05 * f)) + lit * rim * glint * (.44 - .08 * f);
#endif
    }
  }
  // Entering the game: light blooms along the horizon and runs up into the sky in the art's colours.
  float rise = uPulse > 0. ? uPulse * exp(-pow((uv.x - .55) * uAspect * .62, 2.)) * exp(-abs(y - .36) * (y > .36 ? 5.5 : 9.)) : 0.;
  float b = burstLight(uv);
#if DAY
  c = mix(c, mix(vec3(1., .955, .85), uGold, .40), clamp(rise * .95, 0., .95));
  c = mix(c, mix(uGold, vec3(1., .95, .80), .5), clamp(b, 0., .9));
#else
  c = mix(c, warmed(c, b) * (.25 + .6 * b), b * .9);
  c += mix(uGold * .8, mix(uA, uB, side), smoothstep(.34, .60, y)) * rise * .95;
#endif
  c = cap(mix(c, uBg, uDim * .62));
  // Far peaks above the cloud. The first line stands in the haze and is drawn here; the second only leaves its distance, which
  // stays exact when the field is enlarged, so the composite can cut a clean edge from it.
  float near = -1.;
  if (y < .50) {
    float x = uv.x * uAspect;
    float far = .31 + textureLod(uRidge, vec2((x + uPtr.x * .005) * .13 + .11, .5), 0.).x * .145 - y, fall = max(0., 1. - far / .19);
    near = .21 + textureLod(uRidge, vec2((x + uPtr.x * .013) * .16 + .48, .5), 0.).y * .115 + uPtr.y * .006 - y;
    c = mix(c, uShade * FAR, clamp(far * uRes.y * .8, 0., 1.) * fall * fall * .6 * (1. - .5 * uDim));
  }
  o = vec4(c, clamp(.5 + near * 3., 0., 1.));
}`.replace('FAR', day ? '1.' : '1.5');

/** At full size: the near ridge, cut cleanly from the distance the field carries, its foot melting into the cloud. */
export const genshinComp = (day: boolean) =>
  HEAD(day, false) +
  DITHER +
  `
uniform sampler2D uField;
uniform vec3 uShade;
void main() {
  vec4 f = texture(uField, uv);
  float in_ = (f.a - .5) / 3., fall = max(0., 1. - in_ / .17);
  vec3 c = mix(f.rgb, uShade, clamp(in_ * uRes.y * .7, 0., 1.) * fall * fall * NEAR * (1. - .5 * uDim));
  o = vec4(c + grain(gl_FragCoord.xy) / 255., 1.);
}`.replace('NEAR', day ? '.80' : '.86');
