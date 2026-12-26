// node contrast.mjs [WxH] [shots]   The contrast of every text on the Overview with what is really behind it: real pictures,
// the pool one pull before the end (full heat), several moments of the moving backdrop. Lowest first.
import { launch, open, settle, pool } from './lib.mjs';
const [W, H] = (process.argv[2] ?? '1920x1080').split('x').map(Number), shots = Number(process.argv[3] ?? 8);
const POOLS = { genshin: ['character', 'weapon', 'standard', 'chronicled'], star_rail: ['character', 'weapon', 'standard'], zenless: ['character', 'weapon', 'standard', 'bangboo'] };
const b = await launch({ args: ['--ignore-gpu-blocklist'] }), judge = await (await b.newContext()).newPage();
const jobs = Object.entries(POOLS).flatMap(([game, all]) => ['dark', 'light'].flatMap((mode) => all.map((p) => ({ game, mode, p }))));
const out = [];
await pool(jobs, 3, async ({ game, mode, p }) => {
  const { page, context } = await open(b, { width: W, height: H, prefs: { mode, poolOf: { [game]: p } }, scheme: mode, store: { 'wishtory.game': game },
    init: () => { window.__wishtoryMock = { get_pity: async (_a, real) => (await real()).map((x) => ({ ...x, pity: (x.hard ?? x.hard_pity ?? 90) - 1 })) }; } });
  await settle(page, 3500);
  const gpu = await page.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'); return g?.getParameter(g.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? 7937); });
  const texts = await page.evaluate(() => {
    const got = [], paint = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
    const rgba = (c) => { paint.clearRect(0, 0, 1, 1); paint.fillStyle = c; paint.fillRect(0, 0, 1, 1); return [...paint.getImageData(0, 0, 1, 1).data]; };
    const walk = document.createTreeWalker(document.querySelector('#app') ?? document.body, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      const e = n.parentElement;
      if (!n.data.trim() || e.closest('.visually-hidden, script, style, option') || !e.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
      const s = getComputedStyle(e), r = document.createRange(); r.selectNodeContents(n);
      let alpha = 1; for (let up = e; up; up = up.parentElement) alpha *= Number(getComputedStyle(up).opacity);
      const [red, green, blue, a] = rgba(s.color);
      const cut = (q) => { for (let up = e; up && up !== document.body; up = up.parentElement) { const { overflowX, overflowY } = getComputedStyle(up), b = up.getBoundingClientRect(); if (overflowX + overflowY !== 'visiblevisible' && (q.top >= b.bottom - 1 || q.bottom <= b.top + 1 || q.left >= b.right - 1 || q.right <= b.left + 1)) return true; } return false; };
      for (const q of r.getClientRects()) if (!cut(q) && q.width > 1 && q.bottom < innerHeight && q.right < innerWidth) got.push({ text: n.data.trim().slice(0, 40), x: q.left, y: q.top, w: q.width, h: q.height, ink: [red, green, blue], alpha: alpha * a / 255, size: parseFloat(s.fontSize), weight: Number(s.fontWeight), where: e.closest('.strip') ? 'strip' : e.closest('#page') ? 'stage' : 'frame', cls: `${e.tagName.toLowerCase()}.${e.className}`.replace(/ ?svelte-\w+/g, '') });
    }
    return got;
  });
  await page.addStyleTag({ content: '*, *::before, *::after { color: transparent !important; -webkit-text-fill-color: transparent !important; } text { fill: transparent !important; } *, *::before, *::after { text-shadow: none !important; transition: none !important; caret-color: transparent !important }' });
  const worst = texts.map(() => ({ ratio: 99 }));
  for (let i = 0; i < shots; i++) {
    await page.waitForTimeout(1300);
    const png = (await page.screenshot()).toString('base64');
    const ratios = await judge.evaluate(async ({ png, texts }) => {
      const bmp = await createImageBitmap(await (await fetch('data:image/png;base64,' + png)).blob()), c = new OffscreenCanvas(bmp.width, bmp.height), g = c.getContext('2d', { willReadFrequently: true });
      g.drawImage(bmp, 0, 0);
      const lin = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }, lum = ([r, g, b]) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
      return texts.map((t) => {
        const x = Math.max(0, Math.floor(t.x)), y = Math.max(0, Math.floor(t.y)), w = Math.ceil(t.w), h = Math.ceil(t.h), d = g.getImageData(x, y, w, h).data;
        let low = 99, behind = null; // blocks of 3 by 3, about the thickness of a stroke
        for (let v = 0; v + 3 <= h; v += 3) for (let u = 0; u + 3 <= w; u += 3) {
          const s = [0, 0, 0]; for (let j = 0; j < 9; j++) { const k = ((v + (j / 3 | 0)) * w + u + j % 3) * 4; for (let q = 0; q < 3; q++) s[q] += d[k + q] / 9; }
          const ink = t.ink.map((c, q) => c * t.alpha + s[q] * (1 - t.alpha)), a = lum(ink), z = lum(s), r = (Math.max(a, z) + 0.05) / (Math.min(a, z) + 0.05);
          if (r < low) { low = r; behind = s.map(Math.round); }
        }
        return { ratio: low, behind };
      });
    }, { png, texts });
    ratios.forEach((r, k) => { if (r.ratio < worst[k].ratio) worst[k] = r; });
  }
  worst.forEach((r, k) => out.push({ game, mode, p, gpu, ...texts[k], ...r }));
  await context.close();
});
await b.close();
console.log('renderer:', [...new Set(out.map((o) => o.gpu))].join(' | '), ` ${W}x${H}, ${shots} moments each`);
const large = (o) => o.size >= 24 || (o.size >= 18.66 && o.weight >= 700), need = (o) => (large(o) ? 3 : 4.5);
for (const game of Object.keys(POOLS)) for (const mode of ['dark', 'light']) {
  const mine = out.filter((o) => o.game === game && o.mode === mode && o.where !== 'frame'), low = (f) => Math.min(...mine.filter(f).map((o) => o.ratio)).toFixed(1);
  console.log(`${game} ${mode}: small ${low((o) => !large(o))}, large ${low(large)}, frame ${Math.min(...out.filter((o) => o.game === game && o.mode === mode && o.where === 'frame').map((o) => o.ratio)).toFixed(1)}`);
}
const bad = out.filter((o) => o.ratio < need(o)).sort((a, b) => a.ratio - b.ratio);
console.log(`${out.length} texts, ${bad.length} under their limit`);
for (const o of bad.slice(0, 40)) console.log(o.ratio.toFixed(2), 'needs', need(o), o.game, o.mode, o.p, `"${o.text}"`, o.cls, `${o.size.toFixed(0)}px`, 'ink', o.ink.join(), 'alpha', o.alpha.toFixed(2), 'behind', o.behind?.join());
