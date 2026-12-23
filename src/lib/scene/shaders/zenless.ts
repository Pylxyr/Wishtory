import { BURST, DITHER, HEAD, NOISE } from './common';

/**
 * A broadcast printed in dots. The field holds the ink colour, and how much of it, for every point; the composite turns that into
 * a halftone. Slanted ramps with one hard edge slide across, so the dots always run from fine to bold and never pool into a
 * flat patch.
 */
export const zenlessField = (day: boolean) => HEAD(day) + NOISE + BURST + `
// A ramp that grows along its width and ends in a hard edge.
float ramp(float x, float width) { float k = x / width; return k > 0. && k < 1. ? k * k * (1. - smoothstep(.985, 1., k)) : 0.; }
uniform vec3 uInkA, uInkB, uInkC, uInkD;              // accent, the art's two colours and gold, as strong as the limit allows
void main() {
  float t = uTime * .05;
  vec2 q = vec2(uv.x * uAspect, uv.y) + uPtr * .015;
  vec4 w = n4(q * 1.1 + vec2(t * .5, -t * .35)), v = n4(q * 2.3 + vec2(-t * .4, t * .6) + 9.);
  float slant = q.x + q.y * .42;
  // Two layers of ramps at their own speeds. The noise only opens and closes them.
  float a = fract(slant * .46 - t * .30), b = fract(-slant * .31 - q.y * .10 - t * .17 + .35);
  float one = ramp(a, .74) * smoothstep(.36, .74, w.x * .7 + v.x * .3);
  float two = ramp(b, .62) * smoothstep(.40, .76, w.y * .7 + v.y * .3);
  // Sound rings from a speaker that wanders outside the picture.
  vec2 speaker = vec2(uAspect * (1.02 + .06 * sin(t * .7)), -.10 + .08 * cos(t * .9));
  float r = length(q - speaker);
  float ring = pow(.5 + .5 * sin(r * 21. - uTime * .55), 3.) * smoothstep(1.35, .15, r) * (.35 + .65 * w.z);
  float edge = smoothstep(.25, 1., length((uv - vec2(.44, .52)) * vec2(1.55, 1.75)));     // quieter where the page has most to say
  one *= .30 + .70 * edge;
  two *= .30 + .70 * edge;
  float gold = uHeat * smoothstep(.75, .0, uv.y + (w.w - .5) * .5) * (.25 + .35 * v.z);
  float sum = one + two * .9 + ring * .55 + gold * .6 + 1e-4;
  vec3 ink = (uInkA * one + uInkB * two * .9 + uInkC * ring * .55 + uInkD * gold * .6) / sum;
  float burst = burstLight(uv);
  ink = mix(ink, uInkD, clamp(burst * 1.4, 0., 1.));
  float much = min(sum, 1.) * .56 + burst * .4;             // dots touch at most; they never close into a flat area
  // Changing the channel: the ink breaks into wide cells for a moment.
  float cell = n4(floor(uv * vec2(26., 15.)) + floor(uPulseAge * 9.)).x;
  much = mix(much, .10 + .42 * cell, uPulse * .75);
  much *= 1. - uDim * .62;
  o = vec4(ink, clamp(much, 0., .56));
}`;

/**
 * The dots stand on a lattice of whole screen pixels turned by 45 degrees: every dot meets the pixel grid in the same way, so
 * none shimmers, whatever the display's scale.
 */
export const zenlessComp = (day: boolean) => HEAD(day) + DITHER + `
uniform sampler2D uField;
uniform float uCell;                                  // half the lattice's diagonal, a whole number of pixels
uniform vec2 uLine;                                   // scan lines: angle per pixel, strength
uniform vec2 uBand;                                   // tracking band: height, sideways shift in pixels
void main() {
  vec2 px = gl_FragCoord.xy;
  float band = uBand.y * exp(-pow((uv.y - uBand.x) * 16., 2.));
  px.x += floor(band + .5);
  vec2 g = vec2(px.x + px.y, px.x - px.y) / (2. * uCell), id = floor(g) + .5, off = g - id;
  vec2 mid = vec2(id.x + id.y, id.x - id.y) * uCell;
  vec4 ink = texture(uField, mid / uRes);
  float soft = .75 / uCell, size = sqrt(ink.a * .5);
  float dot_ = smoothstep(soft, -soft, length(off) - size) * min(1., ink.a * 60.);
#if DAY
  vec3 paper = mix(uBg, vec3(1.), .16 + .30 * uv.y);
  vec3 c = mix(paper, ink.rgb, dot_ + (1. - dot_) * ink.a * .20);
  c *= 1. - uLine.y * .5 * (.5 + .5 * cos(px.y * uLine.x));
#else
  vec3 c = mix(uBg, ink.rgb, dot_ + (1. - dot_) * ink.a * .16);
  c *= 1. - uLine.y * (.5 + .5 * cos(px.y * uLine.x));
#endif
  o = vec4(c + grain(gl_FragCoord.xy) / 255., 1.);
}`;
