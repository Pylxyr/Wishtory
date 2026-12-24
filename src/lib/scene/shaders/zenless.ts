import { BURST, DITHER, HEAD, VALUE, fieldVs } from './common';

/**
 * A broadcast printed in dots. The field holds the ink colour, and how much of it, for every point; the composite turns that into
 * a halftone. Slanted ramps with one hard edge slide across, so the dots always run from fine to bold and never pool into a
 * flat patch.
 */
export const zenlessFieldVs = (day: boolean) =>
  fieldVs(
    day,
    `
  float t = uTime * .05;
  vec2 q = vec2(uv.x * uAspect, uv.y) + uPtr * .015;
  vA = n4(q * 1.1 + vec2(t * .5, -t * .35));
  vB = n4(q * 2.3 + vec2(-t * .4, t * .6) + 9.);
`
  );

export const zenlessField = (day: boolean) =>
  HEAD(day) +
  VALUE +
  BURST +
  `
// A ramp that grows along its width and ends in a hard edge.
// By day ink is the loud part and paper the quiet one, so there the ramp stays away for longer and rises late.
float ramp(float x, float width) {
  float k = x / width;
  return k > 0. && k < 1. ? ${day ? 'k * k * k * k' : 'k * k'} * (1. - smoothstep(.985, 1., k)) : 0.;
}
uniform vec3 uInkA, uInkB, uInkC, uInkD;              // accent, the art's two colours and gold, as strong as the limit allows
void main() {
  float t = uTime * .05;
  vec2 q = vec2(uv.x * uAspect, uv.y) + uPtr * .015;
  vec4 w = vA, v = vB;
  float slant = q.x + q.y * .42;
  // Two layers of ramps at their own speeds. The noise opens and closes them, never quite, so that no moment is an empty page.
  float a = fract(slant * .46 - t * .30), b = fract(-slant * .31 - q.y * .10 - t * .17 + .35);
  float one = ramp(a, .74) * (.26 + .74 * smoothstep(.30, .66, w.x * .7 + v.x * .3));
  float two = ramp(b, .62) * (.26 + .74 * smoothstep(.32, .68, w.y * .7 + v.y * .3));
  // Sound from a speaker that wanders outside the picture: bent ramps that widen as they run outwards, each with one hard edge like
  // the straight ones, and cut off by them. Even rings would be a Wi-Fi sign.
  vec2 speaker = vec2(uAspect * (1.02 + .06 * sin(t * .7)), -.16 + .08 * cos(t * .9));
  float r = length(q - speaker), n = sqrt(r) * 3.9 - uTime * .05, wave = fract(n);
  // Pity is the volume, and gold its colour: the loud rings are gold, from the speaker outwards. Each ring is one ink or the other.
  float edge_ = pow((n - wave + uTime * .05) / 3.9, 2.), loud = smoothstep(.12, -.12, edge_ - uHeat * 1.55);
  float far = mix(.95, 1.9, uHeat);
  float ring = wave * wave * (1. - smoothstep(.985, 1., wave)) * smoothstep(far, .1, r) * abs(loud * 2. - 1.) * (.55 + .45 * w.z);
  float gold = loud > .5 ? ring * 1.7 : 0.;
  ring = loud > .5 ? 0. : ring;
  float edge = smoothstep(.25, 1., length((uv - vec2(.44, .52)) * vec2(1.55, 1.75)));     // quieter where the page has most to say
  one *= .30 + .70 * edge;
  two *= .30 + .70 * edge;
  float cut = 1. - smoothstep(.20, .46, one + two);
  gold *= cut;
  ring *= cut;
  // Where gold is loud the quiet ink gives way. Printed over each other the two would be brown.
  float room = 1. - min(1., gold * 1.8);
  one *= room;
  two *= room;
  float sum = one + two * .9 + ring + gold;
  // Inks mix as light (squares, then the root). Mixed as screen colours, two pastels give a darker one than either of them.
  vec3 ink = (uInkA * uInkA * (one + .001) + uInkB * uInkB * (two * .9 + .001)
    + uInkC * uInkC * ring + uInkD * uInkD * gold) / (sum + .002);
  float burst = burstLight(uv);
  ink = sqrt(mix(ink, uInkD * uInkD, clamp(burst * 1.4, 0., 1.)));
  // Dots touch at most; they never close into a flat area.
  float much = min(max(0., sum - ${day ? '.07' : '.045'}) * 1.2, 1.) * .56 + burst * .4;
  // Changing the channel: the ink breaks into wide cells for a moment. Each cell changes only once, at its own time, since cells
  // that flicker together would be a flash.
  if (uPulse > 0.) {
    vec2 cell = floor(uv * vec2(26., 15.));
    much = mix(much, .10 + .42 * vn(cell + 40. * step(.18 + .4 * vn(cell + 7.), uPulseAge)), uPulse * .75);
  }
  much *= 1. - uDim * .62;
  o = vec4(ink, sqrt(clamp(much, 0., .56)));               // as the dots' radius, so that no pixel needs a root
}`;

/**
 * The dots stand on a lattice of whole screen pixels turned by 45 degrees: every dot meets the pixel grid in the same way, so
 * none shimmers, whatever the display's scale.
 */
export const zenlessComp = (day: boolean) =>
  HEAD(day, false) +
  DITHER +
  `
#define WASH ${day ? '.20' : '.16'}
uniform sampler2D uField;
uniform float uCell;                                  // half the lattice's diagonal, a whole number of pixels
uniform vec2 uLine;                                   // scan lines: turns per pixel, strength
uniform vec2 uBand;                                   // tracking band: height, sideways shift in pixels
void main() {
  vec2 px = gl_FragCoord.xy;
  px.x += floor(uBand.y * max(0., 1. - abs(uv.y - uBand.x) * 11.) + .5);
  vec2 g = vec2(px.x + px.y, px.x - px.y) * (.5 / uCell), id = floor(g) + .5, off = g - id;
  vec4 ink = texture(uField, vec2(id.x + id.y, id.x - id.y) * uCell / uRes);
  float size = ink.a * .7071, wash = ink.a * ink.a * WASH;
  float dot_ = clamp((size - length(off)) * uCell * .8 + .5, 0., 1.) * min(1., ink.a * 9.);
#if DAY
  vec3 paper = mix(uBg, vec3(1.), .16 + .30 * uv.y);
#else
  vec3 paper = uBg;
#endif
  float line = abs(fract(px.y * uLine.x) - .5) * 2.;
  o = vec4(mix(paper, ink.rgb, wash + dot_ * (1. - wash)) * (1. - uLine.y * line) + grain(gl_FragCoord.xy) / 255., 1.);
}`;
