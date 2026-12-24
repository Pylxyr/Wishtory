// Prototype of the live scene. Three passes: a low-resolution "field" (clouds, nebula, colour blobs), a full-size
// composite (upscale, dither, halftone, orbits) and instanced sprites (stars, warp streaks, sparks).
const VS = `#version 300 es
in vec2 p; out vec2 uv; void main(){ uv=p*.5+.5; gl_Position=vec4(p,0.,1.); }`;
const COMMON = `#version 300 es
precision highp float; in vec2 uv; out vec4 o;
uniform vec2 uRes; uniform float uTime,uDay,uHeat,uPulse; uniform vec3 uBg,uAccent,uG1,uG2; uniform vec2 uPtr;
float h21(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float vn(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*f*(f*(f*6.-15.)+10.); return mix(mix(h21(i),h21(i+vec2(1,0)),f.x),mix(h21(i+vec2(0,1)),h21(i+vec2(1,1)),f.x),f.y); }
float fbm(vec2 p){ float a=.5,s=0.; mat2 m=mat2(.8,.6,-.6,.8); for(int i=0;i<4;i++){ s+=a*vn(p); p=m*p*2.03+7.1; a*=.5; } return s; }
`;
const FIELD = {
  genshin: `void main(){ vec2 q=uv; q.x*=uRes.x/uRes.y; q+=uPtr*.03; float t=uTime*.018;
    vec2 w=vec2(fbm(q*1.6+vec2(t,-t*.6)),fbm(q*1.6+vec2(5.2-t*.7,1.3+t)));
    float n=fbm(q*2.1+w*1.9+vec2(-t*1.4,t*.5));
    float band=smoothstep(.62,.0,abs(uv.y-.60-.22*sin(q.x*1.25+w.x*2.6+t*2.)));       // aurora ribbon
    float veil=pow(n,2.2)*band*2.6;
    float hor=pow(1.-uv.y,3.2);
    vec3 c=uBg*mix(1.,.72,uv.y);
    c+=mix(uG1,uG2,smoothstep(.3,.72,w.y))*veil*mix(.62,-.22,uDay);
    c+=uAccent*hor*(.10+.30*uHeat)*(.7+.6*n);
    c+=uAccent*uPulse*.35*exp(-7.*length(vec2((uv.x-.5)*1.4,uv.y-.45)));
    o=vec4(c,1.); }`,
  star_rail: `void main(){ vec2 a=vec2(uRes.x/uRes.y,1.); vec2 q=(uv-vec2(.62,.52))*a+uPtr*.04; float r=length(q),th=atan(q.y,q.x); float t=uTime*.03;
    float sw=th+1.9*log(r+.12)-t; vec2 s=vec2(cos(sw),sin(sw))*(r*1.9+.25);
    float n=fbm(s*2.2+vec2(t*.6,0.)); float n2=fbm(s*4.1-3.1);
    float arm=pow(n,1.9)*smoothstep(1.35,.05,r);
    vec3 c=uBg*mix(1.05,.7,uv.y);
    c+=mix(uG1,uG2,smoothstep(.32,.68,n2))*arm*1.05*mix(1.,-.35,uDay);
    c+=mix(uAccent,vec3(1.),.35)*exp(-r*7.5)*(.32+.5*uHeat+1.2*uPulse);
    float d=length((uv-vec2(1.02,-.42))*a); float limb=smoothstep(.74,.715,d);
    c=mix(c,uBg*.55,limb*.92); c+=uAccent*exp(-abs(d-.722)*34.)*.42*smoothstep(-.2,.6,1.-uv.x+uv.y);
    o=vec4(c,1.); }`,
  zenless: `void main(){ vec2 a=vec2(uRes.x/uRes.y,1.); vec2 q=uv*a+uPtr*.04; float t=uTime*.12; float s=0.; float s2=0.;
    for(int i=0;i<4;i++){ float f=float(i); vec2 c=vec2(.5+.55*sin(t*(.7+.13*f)+f*2.1),.5+.5*cos(t*(.5+.17*f)+f*1.3))*a; float d=length(q-c); float b=.055/(d*d+.03); if(i%2==0) s+=b; else s2+=b; }
    float warp=vn(vec2(uv.y*5.,floor(uTime*9.)))*uPulse; 
    s=smoothstep(.25,1.35,s+warp); s2=smoothstep(.3,1.5,s2);
    vec3 c=uBg; c=mix(c,uAccent,s*(.30+.25*uHeat)); c=mix(c,uG1,s2*.34);
    c+=(h21(floor(uv*vec2(160.,90.))+floor(uTime*24.))-.3)*uPulse*.7;
    o=vec4(c,1.); }`
};
const COMP = {
  genshin: `uniform sampler2D uF; void main(){ vec3 c=texture(uF,uv).rgb; float v=smoothstep(1.25,.35,length((uv-.5)*vec2(1.15,1.))); c*=mix(mix(.72,1.,v),1.,uDay); c+=(h21(gl_FragCoord.xy+fract(uTime))-.5)/255.*1.6; o=vec4(c,1.); }`,
  star_rail: `uniform sampler2D uF;
    float ring(vec2 q,vec2 e,float w){ float d=length(q/e); return smoothstep(w,0.,abs(d-1.)*min(e.x,e.y)); }
    void main(){ vec2 a=vec2(uRes.x/uRes.y,1.); vec3 c=texture(uF,uv).rgb; vec2 q=(uv-vec2(.62,.52))*a+uPtr*.05; float co=cos(-.32),si=sin(-.32); q=mat2(co,-si,si,co)*q;
    float px=1.4/uRes.y; float th=atan(q.y*3.1,q.x);
    for(int i=0;i<4;i++){ float f=float(i); float R=.30+.21*f; vec2 e=vec2(R,R/3.1); float g=ring(q,e,px); float run=.10+.75*pow(.5+.5*cos(th-uTime*(.22-.035*f)-f*2.),7.); c+=uAccent*g*run*mix(.62,.4,uDay); }
    c+=(h21(gl_FragCoord.xy+fract(uTime))-.5)/255.*1.6; o=vec4(c,1.); }`,
  zenless: `uniform sampler2D uF; uniform float uCell; void main(){ vec3 base=texture(uF,uv).rgb; vec2 fc=gl_FragCoord.xy; mat2 m=mat2(.7071,-.7071,.7071,.7071); vec2 g=m*fc/uCell; vec2 id=floor(g)+.5; vec2 cuv=(transpose(m)*(id*uCell))/uRes; vec3 s=texture(uF,cuv).rgb;
    float l=clamp(distance(s,uBg)*1.55,0.,1.); float d=length(g-id); float dot=smoothstep(.06,-.06,d-l*.62); vec3 ink=uBg+normalize(s-uBg+1e-4)*min(1.,length(s-uBg)*1.25);
    vec3 c=mix(uBg+(base-uBg)*.22,ink,dot*mix(.55,.7,uDay)); c*=1.-.05*step(.5,fract(fc.y*.25)); c+=(h21(fc+fract(uTime))-.5)/255.*3.; o=vec4(c,1.); }`
};
const SPR_VS = `#version 300 es
in vec2 q; in vec4 s; uniform vec2 uRes,uPtr; uniform float uTime,uPulse,uKind,uTravel,uDpr,uHeat; out vec2 v; out float a; out float k;
void main(){ v=q; vec2 pos; vec2 off;
  if(uKind<.5){ // stars that twinkle
    float tw=.55+.45*sin(uTime*(.5+s.w*1.6)+s.z*40.); float big=step(.93,s.w); float sz=(mix(.8,1.9,s.z*s.z)+big*7.*tw)*uDpr; k=big; a=tw*mix(.35,1.,s.z)*smoothstep(.0,.35,s.y);
    pos=vec2(s.x,s.y)*2.-1.; pos+=uPtr*.02*(1.+s.z*2.); off=q*sz*2./uRes; gl_Position=vec4(pos+off,0.,1.);
  } else { // warp streaks: points in a tube that flow to the viewer
    float z=1.-fract(s.z+uTravel*(.6+.8*s.w)); float ang=s.x*6.2832; float rad=mix(.12,1.25,s.y); vec2 c=vec2(.24,.04)+uPtr*.05; float asp=uRes.x/uRes.y; vec2 d=vec2(cos(ang)/asp,sin(ang))*1.6;
    float len=.012+.55*uPulse; vec2 p0=c+d*rad*.35/z, p1=c+d*rad*.35/(z+len*z+.004); vec2 dir=(p0-p1)*uRes*.5; float L=max(length(dir),.001); vec2 n=vec2(-dir.y,dir.x)/L; float w=mix(.6,1.7,s.w)*(1.3-z)*uDpr;
    vec2 m=mix(p1,p0,q.x*.5+.5); gl_Position=vec4(m+(n*w*q.y+dir/L*w*q.x)*2./uRes,0.,1.); a=smoothstep(1.,.55,z)*mix(.35,1.,s.w); k=2.; } }`;
const SPR_FS = `#version 300 es
precision mediump float; in vec2 v; in float a; in float k; uniform vec3 uCol,uAccent; uniform float uStr; out vec4 o;
void main(){ float f; if(k>1.5) f=smoothstep(1.,.2,abs(v.y))*(.25+.75*smoothstep(-1.,1.,v.x)); else if(k>.5){ float c=abs(v.x*v.y); f=smoothstep(1.,0.,length(v))*(.0035/(c+.0035))+.6*exp(-22.*dot(v,v)); } else f=smoothstep(1.,.0,length(v));
  vec3 c=mix(uCol,uAccent,k>.5&&k<1.5?.55:.12); o=vec4(c*f*a*uStr,f*a*uStr); }`;

export function createScene(canvas, opt = {}) {
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power', desynchronized: true });
  if (!gl) return null;
  const sh = (t, s) => { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(x) + s); return x; };
  const prog = (v, f, attrs) => { const p = gl.createProgram(); gl.attachShader(p, sh(gl.VERTEX_SHADER, v)); gl.attachShader(p, sh(gl.FRAGMENT_SHADER, f)); attrs.forEach((n, i) => gl.bindAttribLocation(p, i, n)); gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p)); const u = {}; const n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); for (let i = 0; i < n; i++) { const a = gl.getActiveUniform(p, i).name; u[a] = gl.getUniformLocation(p, a); } return { p, u }; };
  const cache = {}; const get = (g) => (cache[g] ??= { field: prog(VS, COMMON + FIELD[g], ['p']), comp: prog(VS, COMMON + COMP[g], ['p']) });
  const spr = prog(SPR_VS, SPR_FS, ['q', 's']);
  const tri = gl.createVertexArray(); gl.bindVertexArray(tri); let b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const N = 700, inst = gl.createVertexArray(); gl.bindVertexArray(inst); b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  let seed = 7; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647); b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, Float32Array.from({ length: N * 4 }, rnd), gl.STATIC_DRAW); gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 0, 0); gl.vertexAttribDivisor(1, 1);
  const tex = gl.createTexture(), fbo = gl.createFramebuffer(); let fw = 0, fh = 0, W = 0, H = 0;
  const S = { game: 'genshin', bg: [.05, .06, .1], accent: [.85, .78, .63], g1: [.3, .45, .9], g2: [.5, .3, .8], day: 0, heat: 0, pulse: 0, ptr: [0, 0], travel: 0, dpr: 1 };
  function resize(w, h, dpr) { S.dpr = dpr; W = canvas.width = Math.round(w * dpr); H = canvas.height = Math.round(h * dpr); fw = Math.min(480, Math.ceil(w / 3)); fh = Math.max(1, Math.round((fw * h) / w)); gl.bindTexture(gl.TEXTURE_2D, tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, fw, fh, 0, gl.RGBA, gl.UNSIGNED_BYTE, null); for (const k of ['MIN', 'MAG']) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${k}_FILTER`], gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE); gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0); }
  const set = (u, t, w, h) => { gl.uniform2f(u.uRes, w, h); gl.uniform1f(u.uTime, t); u.uDay && gl.uniform1f(u.uDay, S.day); u.uHeat && gl.uniform1f(u.uHeat, S.heat); u.uPulse && gl.uniform1f(u.uPulse, S.pulse); u.uPtr && gl.uniform2fv(u.uPtr, S.ptr); for (const [k, v] of [['uBg', S.bg], ['uAccent', S.accent], ['uG1', S.g1], ['uG2', S.g2]]) u[k] && gl.uniform3fv(u[k], v); };
  function draw(t) {
    const P = get(S.game); gl.disable(gl.BLEND); gl.bindVertexArray(tri);
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.viewport(0, 0, fw, fh); gl.useProgram(P.field.p); set(P.field.u, t, fw, fh); gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, W, H); gl.useProgram(P.comp.p); set(P.comp.u, t, W, H); if (P.comp.u.uCell) gl.uniform1f(P.comp.u.uCell, 9 * S.dpr); gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (S.game !== 'zenless') { gl.enable(gl.BLEND); S.day > .5 ? gl.blendFunc(gl.ZERO, gl.ONE_MINUS_SRC_ALPHA) : gl.blendFunc(gl.ONE, gl.ONE); gl.bindVertexArray(inst); gl.useProgram(spr.p); const u = spr.u; gl.uniform2f(u.uRes, W, H); gl.uniform2fv(u.uPtr, S.ptr); gl.uniform1f(u.uTime, t); gl.uniform1f(u.uPulse, S.pulse); gl.uniform1f(u.uKind, S.game === 'genshin' ? 0 : 1); gl.uniform1f(u.uTravel, S.travel); gl.uniform1f(u.uDpr, S.dpr); gl.uniform3f(u.uCol, 1, 1, 1); gl.uniform3fv(u.uAccent, S.accent); gl.uniform1f(u.uStr, S.day > .5 ? .35 : .85); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, S.game === 'genshin' ? 340 : 420); }
  }
  return { gl, S, resize, draw };
}
