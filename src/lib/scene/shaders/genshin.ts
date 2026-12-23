import { BURST, CAP, DITHER, HEAD, NOISE } from './common';

/** Night over Teyvat: aurora in the art's colours over a sea of cloud. By day: a clear morning above the same clouds. */
export const genshinField = (day: boolean) => HEAD(day) + NOISE + CAP + BURST + `
void main() {
  float t = uTime * .016, y = uv.y, low = 1. - y;
  vec2 q = vec2(uv.x * uAspect, y) + uPtr * .015;
  vec4 w = fbm(q * 1.35 + vec2(t * .7, -t * .4));
  float side = smoothstep(.0, 1., uv.x + (w.z - .5) * .8);
#if DAY
  vec3 zenith = mix(uBg, uA, .72), horizon = mix(uBg, vec3(1., .985, .955), .85);
  vec3 c = mix(horizon, zenith, smoothstep(.18, 1.1, y + (w.y - .5) * .16));
  c = mix(c, uB, .42 * smoothstep(.44, .72, w.w) * smoothstep(.35, .9, y));
  // The sun stands outside the picture; its light comes in from the upper right.
  float sun = exp(-1.7 * length((uv - vec2(.88, 1.)) * vec2(uAspect * .8, 1.)));
  c = mix(c, vec3(1., .985, .94), sun * .85);
  // A few thin high clouds, drawn out by the wind.
  float high = fbm(vec2(q.x * .9 - t * 1.6, q.y * 4.2 + w.x * 1.3)).x;
  c = mix(c, vec3(1.), smoothstep(.52, .80, high) * .62 * smoothstep(.36, .6, y));
#else
  vec3 c = mix(uBg * 1.10, uBg * .50, smoothstep(.25, 1.05, y));
  c += mix(uA, uB, side) * .13 * exp(-pow((y - .36) * 3.2, 2.));
  // Two curtains of aurora. The foot is the brightest part and the light fades upwards in rays, as in a real one.
  float x = q.x + (w.x - .5) * .9;
  for (int i = 0; i < 2; i++) {
    float f = float(i);
    float foot = .52 + f * .16 + .085 * sin(x * (1.45 + f * .7) + t * (3. - f) + f * 2.4) + .04 * sin(x * 3.9 - t * 5. + f);
    float up = y - foot;
    vec4 r = n4(vec2(x * (6. + f * 3.) + f * 40. + w.y * 2., t * 5. + f * 9.));
    float rays = r.x * .55 + n4(vec2(x * 19. - f * 21., t * 8. + up * 1.5)).y * .45;
    float body = smoothstep(-.05, .035, up) * exp(-max(up, 0.) * mix(8.5, 2.6, rays));
    float reach = smoothstep(.34, .66, n4(vec2(q.x * .62 - t * 2. + f * 7., f * 5. + t)).z);
    vec3 hue = mix(uA, uB, clamp(up * 2.6 + f * .5 + (side - .5) * .6, 0., 1.));
    c += hue * body * (.22 + 1.05 * rays * rays) * reach * (.72 - f * .16);
  }
#endif
  // The sea of cloud: three banks at their own speeds. Their tops catch the light, the depth between them is mist.
  for (int i = 0; i < 3; i++) {
    float f = float(i);
    vec4 m = fbm(vec2(q.x * (1.7 - .3 * f) - t * (1.2 + 1.1 * f) + f * 13., y * (5.2 - 1.1 * f) + f * 5. + t * .3));
    float puff = 1. - abs(m.x * 2. - 1.) * 1.35;                                    // round heads, narrow gaps
    float top = .30 - .115 * f + (puff - .5) * (.20 + .02 * f) + .03 * sin(q.x * 1.7 + f * 2. + t * 3.);
    float in_ = top - y, d = smoothstep(.0, .035 + .02 * f, in_), rim = d * exp(-max(in_, 0.) * (15. - 3.5 * f));
    float glint = .25 + 1.1 * smoothstep(.36, .66, m.y);
#if DAY
    vec3 shade = mix(mix(uBg, uA, .70), uB, clamp(side * .9 + f * .1 - .1, 0., 1.) * .8);
    c = mix(c, mix(mix(shade, horizon, .20 + .16 * f), vec3(1.), clamp(rim * glint * 1.35, 0., 1.)), d * (.70 + .08 * f));
#else
    vec3 lit = mix(uA, uB, clamp(side + (m.z - .5) * .9, 0., 1.));
    vec3 deep = mix(uBg * (.80 - .15 * f), lit, .13 - .03 * f);
    c = mix(c, deep, d * (.84 + .05 * f)) + lit * rim * glint * (.44 - .08 * f);
#endif
  }
  // Pity warms the horizon: gold comes up from below, through the cloud.
  float dawn = uHeat * uHeat * smoothstep(.42, -.08, y + (w.y - .5) * .34);
  float rise = uPulse * exp(-pow(length((uv - vec2(.55, -.05)) * vec2(uAspect * .50, 1.)) * 1.35, 2.));
  float b = burstLight(uv);
#if DAY
  c = mix(c, mix(vec3(1., .955, .85), uGold, .40), clamp(dawn * .80 + rise * .55, 0., .9));
  c = mix(c, mix(uGold, vec3(1., .95, .80), .5), clamp(b, 0., .9));
#else
  c = mix(c, uGold * (.22 + .42 * w.x), dawn * .85) + mix(uGold, uB, .35) * rise * .50 + uGold * b * .55;
#endif
  o = vec4(cap(mix(c, uBg, uDim * .62)), 1.);
}`;

/** Far peaks above the cloud, at full size so their edges stay clean; their feet melt into the field below. */
export const genshinComp = (day: boolean) => HEAD(day) + DITHER + `
uniform sampler2D uField, uRidge;
uniform vec3 uShade;
void main() {
  vec3 c = texture(uField, uv).rgb;
  if (uv.y < .47) {
    float px = 1.6 / uRes.y;
    for (int i = 0; i < 2; i++) {
      float f = float(i);
      float h = texture(uRidge, vec2((uv.x * uAspect + uPtr.x * (.005 + .008 * f)) * (.13 + .03 * f) + .37 * f + .11, .5))[i];
      h = (.31 - .10 * f) + h * (.145 - .03 * f) + uPtr.y * .003 * (1. + f);
      float in_ = h - uv.y;
#if DAY
      c = mix(c, uShade, smoothstep(0., px, in_) * exp(-max(in_, 0.) * (17. - 3. * f)) * (.50 + .28 * f) * (1. - .5 * uDim));
#else
      c = mix(c, uShade * (1. - .45 * f), smoothstep(0., px, in_) * exp(-max(in_, 0.) * (12. - 2. * f)) * (.72 + .15 * f) * (1. - .5 * uDim));
#endif
    }
  }
  o = vec4(c + grain(gl_FragCoord.xy) / 255., 1.);
}`;
