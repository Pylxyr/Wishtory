import { NOISE_SIZE, RIDGE_SIZE, chance } from './chance';
import type { Frame, Kind } from './director';
import { LADDER, type Quality } from './governor';
import type { RGB, SceneGame } from './types';
import { FULL_VS, GRID_ROWS, SOFT_FS, gridCells } from './shaders/common';
import { genshinComp, genshinField, genshinFieldVs } from './shaders/genshin';
import { ORBITS, ORBIT_FS, ORBIT_STEPS, ORBIT_VS, PLANET_FS, PLANET_VS, starRailField, starRailFieldVs } from './shaders/star_rail';
import { zenlessComp, zenlessField, zenlessFieldVs } from './shaders/zenless';
import { SPRITE_FS, SPRITE_VS, STROKE_FLOATS, STROKE_FS, STROKE_VS } from './shaders/sprites';

type GL = WebGL2RenderingContext;
export type SceneCanvas = HTMLCanvasElement | OffscreenCanvas;

interface Program {
  p: WebGLProgram;
  ready: boolean;
  u: Record<string, WebGLUniformLocation | null>;
}
interface Set {
  field: Program;
  comp: Program;
  over: Program | null;
}

/** The picture before a change of game or mode lies over the new one and leaves in the way of the world that arrives. */
const VEIL_FS = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 o;
uniform sampler2D uOld;
uniform float uGone, uAspect;
uniform int uWay;
float h1(float x) { return fract(sin(x * 91.7) * 4758.5); }
void main() {
  float at = .5, soft = 1.;
  if (uWay == 0) { at = uv.y * .85 + .15 * abs(uv.x - .5) * 2.; soft = .8; }
  else if (uWay == 1) { at = length((uv - vec2(.62, .55)) * vec2(uAspect, 1.)) / (uAspect * .75 + .2); soft = .7; }
  else if (uWay == 2) { float row = floor(uv.y * 11.); at = h1(row + 3.) * .55 + .45 * (h1(row) < .5 ? uv.x : 1. - uv.x); soft = .10; }
  float gone = uWay == 3 ? smoothstep(0., 1., uGone) : smoothstep(0., 1., (uGone * (1. + soft) - at) / soft);
  float a = 1. - gone;
  o = vec4(texture(uOld, uv).rgb * a, a);
}`;

const STARS = 0,
  MOTES = 1,
  STREAKS = 2;
/** Units per pixel of the field, per side. It only holds soft things; the galaxy's arms are the finest of them. */
const FIELD_SHARE = { genshin: 4.8, star_rail: 3.4, zenless: 4 };
const FIELD_PIXELS = 180_000;
/** More pixels than this add nothing to a picture this soft. The quality steps count from here on larger windows. */
const MOST_PIXELS = 2560 * 1600;
const STEPS = [...new Set(LADDER.map((q) => q.scale))].sort((a, b) => b - a);
/** Half the diagonal of the halftone's lattice, in units. */
const CELL = 6.2;

/**
 * The size of the canvas for a window at a quality step. A cell of the halftone is a whole number of real pixels. So that the dots
 * keep their size on the screen when the quality changes, the steps are such that the cell loses whole pixels.
 */
export function canvasFor(w: number, h: number, unit: number, scale: number) {
  const full = Math.max(2, Math.round(CELL * unit)),
    most = Math.min(1, Math.sqrt(MOST_PIXELS / (w * h)));
  let cell = full + 1;
  for (const step of STEPS) {
    cell = Math.max(2, Math.min(cell - 1, Math.round(full * step * most)));
    if (step <= scale) break;
  }
  const k = cell / full;
  return { w: Math.max(1, Math.round(w * k)), h: Math.max(1, Math.round(h * k)), k, cell };
}

/** How many stars a window gets, measured against 16 by 10. */
export const starShare = (aspect: number) => Math.min(2, Math.max(0.5, aspect / 1.6));

/** Draws frames. Knows nothing of time, of the page or of where it runs. */
export class Renderer {
  readonly gl: GL;
  private programs = new Map<string, Program>();
  private sprites!: WebGLVertexArrayObject;
  private strokes!: WebGLVertexArrayObject;
  private empty!: WebGLVertexArrayObject;
  private grid!: WebGLVertexArrayObject;
  private gridData!: WebGLBuffer;
  private columns = 0;
  private strokeData!: WebGLBuffer;
  private noise!: WebGLTexture;
  private ridge!: WebGLTexture;
  private field!: WebGLTexture;
  private fieldAt!: WebGLFramebuffer;
  private fieldKey = '';
  private fieldHolds = '';
  private fw = 1;
  private fh = 1;
  private old: WebGLTexture | null = null;
  private deep = false;
  private parallel: { COMPLETION_STATUS_KHR: number } | null = null;
  private w = 1;
  private h = 1;
  private unit = 1;
  private scale = 1;
  private cell = 2;

  constructor(private canvas: SceneCanvas) {
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'low-power'
    }) as GL | null;
    if (!gl) throw new Error('no WebGL2');
    this.gl = gl;
    this.build();
  }

  /** Everything that lives on the graphics card. Called again when the card was taken away and given back. */
  build() {
    const gl = this.gl;
    this.programs.clear();
    this.fieldKey = this.fieldHolds = '';
    this.old = null;
    this.parallel = gl.getExtension('KHR_parallel_shader_compile');
    this.deep = !!gl.getExtension('EXT_color_buffer_float') || !!gl.getExtension('EXT_color_buffer_half_float');
    gl.disable(gl.DEPTH_TEST);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    this.empty = gl.createVertexArray()!;

    this.grid = gl.createVertexArray()!;
    gl.bindVertexArray(this.grid);
    this.gridData = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.gridData);
    this.columns = 0;

    const { sprites, noise, ridge } = chance();
    this.sprites = gl.createVertexArray()!;
    gl.bindVertexArray(this.sprites);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, sprites, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);
    gl.vertexAttribDivisor(0, 1);

    this.strokes = gl.createVertexArray()!;
    this.strokeData = gl.createBuffer()!;
    gl.bindVertexArray(this.strokes);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.strokeData);
    [
      [0, 4, 0],
      [1, 4, 16],
      [2, 3, 32]
    ].forEach(([i, size, at]) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, size, gl.FLOAT, false, STROKE_FLOATS * 4, at);
      gl.vertexAttribDivisor(i, 1);
    });
    gl.bindVertexArray(this.empty);

    this.noise = this.texture(gl.LINEAR, gl.REPEAT);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, NOISE_SIZE, NOISE_SIZE, 0, gl.RGBA, gl.UNSIGNED_BYTE, noise);
    this.ridge = this.texture(gl.LINEAR, gl.REPEAT);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, RIDGE_SIZE, 1, 0, gl.RGBA, gl.FLOAT, ridge);
    this.field = this.texture(gl.LINEAR, gl.CLAMP_TO_EDGE);
    this.fieldAt = gl.createFramebuffer()!;
  }

  private texture(filter: number, wrap: number): WebGLTexture {
    const gl = this.gl,
      t = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, t);
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, filter);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, wrap);
    return t;
  }

  private program(key: string, vs: string, fs: string): Program {
    const old = this.programs.get(key);
    if (old) return old;
    const gl = this.gl,
      p = gl.createProgram()!;
    for (const [type, text] of [
      [gl.VERTEX_SHADER, vs],
      [gl.FRAGMENT_SHADER, fs]
    ] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, text);
      gl.compileShader(s);
      gl.attachShader(p, s);
      gl.deleteShader(s);
    }
    gl.linkProgram(p);
    const made: Program = { p, ready: false, u: {} };
    this.programs.set(key, made);
    return made;
  }

  /** True when the program can be used without waiting. With `wait` it is finished now, however long that takes. */
  private finish(made: Program, wait: boolean): boolean {
    if (made.ready) return true;
    const gl = this.gl;
    if (!wait && this.parallel && !gl.getProgramParameter(made.p, this.parallel.COMPLETION_STATUS_KHR)) return false;
    if (!gl.getProgramParameter(made.p, gl.LINK_STATUS)) {
      if (gl.isContextLost()) return false;
      const why = (gl.getAttachedShaders(made.p) ?? []).map((s) => gl.getShaderInfoLog(s)).join('\n');
      throw new Error(`scene shader: ${gl.getProgramInfoLog(made.p)}\n${why}`);
    }
    const n = gl.getProgramParameter(made.p, gl.ACTIVE_UNIFORMS) as number;
    for (let i = 0; i < n; i++) {
      const name = gl.getActiveUniform(made.p, i)!.name;
      made.u[name] = gl.getUniformLocation(made.p, name);
    }
    gl.useProgram(made.p);
    ['uNoise', 'uField', 'uRidge', 'uOld'].forEach((name, unit) => {
      if (made.u[name]) gl.uniform1i(made.u[name], unit);
    });
    return (made.ready = true);
  }

  /** The programs of one game and mode: the soft field, the full-size pass, and what stands in front of it. */
  private programsOf({ game, day }: Kind): Set {
    const field = (vs: string, fs: string) => this.program(`${game} ${day} field`, vs, fs);
    if (game === 'genshin')
      return {
        field: field(genshinFieldVs(day), genshinField(day)),
        comp: this.program(`genshin ${day} comp`, FULL_VS, genshinComp(day)),
        over: null
      };
    if (game === 'star_rail')
      return {
        field: field(starRailFieldVs(day), starRailField(day)),
        comp: this.program('soft', FULL_VS, SOFT_FS),
        over: this.program('planet', PLANET_VS, PLANET_FS)
      };
    return {
      field: field(zenlessFieldVs(day), zenlessField(day)),
      comp: this.program(`zenless ${day} comp`, FULL_VS, zenlessComp(day)),
      over: null
    };
  }

  private small() {
    return {
      sprite: this.program('sprite', SPRITE_VS, SPRITE_FS),
      stroke: this.program('stroke', STROKE_VS, STROKE_FS),
      orbit: this.program('orbit', ORBIT_VS, ORBIT_FS),
      veil: this.program('veil', FULL_VS, VEIL_FS)
    };
  }

  /** Starts building what a kind needs and says whether it can be drawn without a pause. */
  prepare(kind: Kind, wait = false): boolean {
    let ok = true;
    for (const p of [...Object.values(this.programsOf(kind)), ...Object.values(this.small())]) if (p) ok = this.finish(p, wait) && ok;
    return ok;
  }

  /** `unit` is the number of real pixels in one unit. Everything small, from a dot to a star, is measured in units. */
  size(w: number, h: number, unit: number) {
    this.w = Math.max(1, Math.round(w));
    this.h = Math.max(1, Math.round(h));
    this.unit = unit;
  }

  get aspect() {
    return this.w / this.h;
  }
  get heightUnits() {
    return this.h / this.unit;
  }

  private fit(scale: number, game: SceneGame) {
    const gl = this.gl,
      zenless = game === 'zenless',
      { w, h, k, cell } = canvasFor(this.w, this.h, this.unit, scale);
    this.scale = k;
    this.cell = cell;
    if (this.canvas.width !== w) this.canvas.width = w;
    if (this.canvas.height !== h) this.canvas.height = h;
    // Limited by area, not by width: a very wide window would otherwise get a field only some lines high.
    const share = Math.max(FIELD_SHARE[game], Math.sqrt((this.w * this.h) / (this.unit * this.unit * FIELD_PIXELS))),
      small = (scale < 0.6 ? 0.8 : 1) / (share * this.unit),
      fw = Math.max(16, Math.round(this.w * small)),
      fh = Math.max(9, Math.round(this.h * small));
    const key = `${fw} ${fh} ${zenless}`;
    if (key === this.fieldKey) return;
    this.fieldKey = key;
    this.fieldHolds = '';
    this.fw = fw;
    this.fh = fh;
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.field);
    // Half floats keep slow gradients smooth. Zenless reads flat inks from the field, so bytes are enough there.
    if (zenless || !this.deep) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, fw, fh, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, fw, fh, 0, gl.RGBA, gl.HALF_FLOAT, null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fieldAt);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.field, 0);
  }

  /** Keeps the picture just drawn, to fade away from. Must run in the same task as the draw. */
  hold() {
    const gl = this.gl;
    this.old ??= this.texture(gl.LINEAR, gl.CLAMP_TO_EDGE);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, this.old);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.copyTexImage2D(gl.TEXTURE_2D, 0, gl.RGB8, 0, 0, this.canvas.width, this.canvas.height, 0);
  }

  release() {
    if (this.old) this.gl.deleteTexture(this.old);
    this.old = null;
  }

  private give(u: Program['u'], f: Frame, w: number, h: number) {
    const gl = this.gl;
    const one = (k: string, v: number) => {
      if (u[k]) gl.uniform1f(u[k], v);
    };
    const two = (k: string, x: number, y: number) => {
      if (u[k]) gl.uniform2f(u[k], x, y);
    };
    const rgb = (k: string, c: RGB) => {
      if (u[k]) gl.uniform3f(u[k], c[0], c[1], c[2]);
    };
    two('uRes', w, h);
    two('uPtr', f.pointer[0], f.pointer[1]);
    one('uAspect', this.aspect);
    one('uTime', f.time);
    one('uHeat', f.heat);
    one('uDim', f.dim);
    one('uLimit', f.limit);
    one('uDay', f.kind.day ? 1 : 0);
    one('uPulse', f.pulse);
    one('uPulseAge', f.pulseAge);
    one('uUnit', this.unit * this.scale);
    rgb('uBg', f.bg);
    rgb('uAccent', f.accent);
    rgb('uA', f.a);
    rgb('uB', f.b);
    rgb('uGold', f.gold);
    rgb('uRose', f.rose);
    rgb('uRim', f.rim);
    rgb('uShade', f.shade);
    const inks = f.kind.game === 'zenless' ? f.prints : f.inks;
    ['uInkA', 'uInkB', 'uInkC'].forEach((k, i) => rgb(k, inks[i]));
    rgb('uInkD', f.prints[3]);
    rgb('uInkE', f.prints[4]);
    if (u.uClear) gl.uniform3f(u.uClear, ...f.clear);
    if (u.uBurst) gl.uniform4f(u.uBurst, ...f.burst);
  }

  /**
   * `veil` is how far the held picture has gone, 0 to 1, or null without one. `soft` false keeps the field of the picture before:
   * it moves by a fraction of a pixel per frame, so in quiet moments every second one is enough.
   */
  draw(f: Frame, quality: Quality, veil: { gone: number; way: number } | null, soft = true) {
    const gl = this.gl,
      { game, day } = f.kind,
      { field, comp, over } = this.programsOf(f.kind),
      { sprite, stroke, orbit, veil: cover } = this.small();
    this.prepare(f.kind, true);
    this.fit(quality.scale, game);
    const W = this.canvas.width,
      H = this.canvas.height;
    [this.noise, this.field, this.ridge].forEach((t, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, i === 1 ? null : t);
    });

    gl.disable(gl.BLEND);
    const holds = `${this.fieldKey} ${game} ${day}`;
    if (soft || holds !== this.fieldHolds) {
      this.fieldHolds = holds;
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.fieldAt);
      gl.viewport(0, 0, this.fw, this.fh);
      gl.useProgram(field.p);
      this.give(field.u, f, this.fw, this.fh);
      gl.bindVertexArray(this.grid);
      // As many columns as keep the cells about square, so that a wide window is worked out as finely as any other.
      const columns = Math.min(80, Math.max(12, Math.round(this.aspect * GRID_ROWS)));
      if (columns !== this.columns) {
        this.columns = columns;
        gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, gridCells(columns), gl.STATIC_DRAW);
      }
      gl.uniform1i(field.u.uColumns, columns);
      gl.drawElements(gl.TRIANGLES, columns * GRID_ROWS * 6, gl.UNSIGNED_SHORT, 0);
    }

    gl.bindVertexArray(this.empty);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.field);
    gl.viewport(0, 0, W, H);
    gl.useProgram(comp.p);
    this.give(comp.u, f, W, H);
    if (game === 'zenless') {
      // Two scan lines to every row of dots, so the two patterns never drift against each other.
      gl.uniform1f(comp.u.uCell, this.cell);
      gl.uniform2f(comp.u.uLine, 2 / this.cell, day ? 0.022 : 0.1);
      gl.uniform2f(comp.u.uBand, f.band[0], f.band[1] * this.unit * this.scale);
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // Small things are laid over with colours inside the limit, never added, so they cannot push the picture past it.
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    if (over) {
      gl.useProgram(over.p);
      this.give(over.u, f, W, H);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    if (game === 'star_rail') {
      gl.useProgram(orbit.p);
      this.give(orbit.u, f, W, H);
      gl.uniform3f(orbit.u.uInk, ...f.orbitInk);
      ORBITS.forEach((o, i) => {
        gl.uniform4f(orbit.u.uOrbit, o.r, f.orbits[i], Math.sign(o.turns), (day ? 0.8 : 0.95) * (1 - 0.6 * f.dim));
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, ORBIT_STEPS * 2 + 2);
      });
    }
    if (game !== 'zenless') {
      gl.bindVertexArray(this.sprites);
      gl.useProgram(sprite.p);
      this.give(sprite.u, f, W, H);
      gl.uniform3f(sprite.u.uLoop, ...f.loops);
      gl.uniform1f(sprite.u.uSky, game === 'genshin' ? 1 : 0);
      const lay = (kind: number, count: number, strength: number) => {
        gl.uniform1i(sprite.u.uKind, kind);
        gl.uniform1f(sprite.u.uStrength, strength);
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, Math.round(count * quality.sprites));
      };
      // As dense on a wide window as on any other.
      const wide = starShare(this.aspect);
      if (game === 'genshin') lay(day ? MOTES : STARS, (day ? 90 : 520) * wide, 1);
      else {
        lay(STARS, 260 * wide, day ? 0.55 : 0.9);
        // Entering the game is a jump: three times as many streaks as there are in quiet flight.
        lay(STREAKS, (180 + 340 * f.pulse) * wide, day ? 0.7 : 1);
      }
    }
    if (f.strokeCount) {
      gl.bindVertexArray(this.strokes);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.strokeData);
      gl.bufferData(gl.ARRAY_BUFFER, f.strokes, gl.STREAM_DRAW, 0, f.strokeCount * STROKE_FLOATS);
      gl.useProgram(stroke.p);
      this.give(stroke.u, f, W, H);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, f.strokeCount);
    }
    if (veil && this.old) {
      gl.bindVertexArray(this.empty);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, this.old);
      gl.useProgram(cover.p);
      gl.uniform1f(cover.u.uGone, veil.gone);
      gl.uniform1f(cover.u.uAspect, this.aspect);
      gl.uniform1i(cover.u.uWay, veil.way);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
  }

  /** Gives the graphics memory back at once instead of when the browser tidies up. */
  destroy() {
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}
