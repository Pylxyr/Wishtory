import { launch } from './lib.mjs'; import { writeFileSync } from 'node:fs';
const css = process.argv[2] ?? '', args = process.argv.slice(3);
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
const c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.addInitScript(() => { const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(last - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); if (css) await page.addStyleTag({ content: css }); await page.waitForTimeout(5000);
const out = [];
for (const [i, k] of [2, 3, 1, 2, 3, 1, 2].entries()) {
  if (!args.length) await b.startTracing(page, { categories: ['cc', 'benchmark', 'gpu', 'viz', 'blink', 'devtools.timeline', 'disabled-by-default-devtools.timeline', 'toplevel'] });
  await page.evaluate(() => { window.__m.frames = []; window.__m.on = performance.now(); }); await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(2000);
  if (!args.length) writeFileSync(`e2e/out/trace-sr-${i}.json`, await b.stopTracing());
  out.push(`${k}:${JSON.stringify(await page.evaluate(() => window.__m.frames))}`);
}
console.log(out.join('  ')); await b.close();
