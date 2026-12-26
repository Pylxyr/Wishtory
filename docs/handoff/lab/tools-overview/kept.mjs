// node kept.mjs [query]   first visits with a profile that is kept between two starts, as the installed app has
import { chromium } from 'playwright';
import { rmSync } from 'node:fs';
import { EDGE } from './lib.mjs';
const [query = ''] = process.argv.slice(2), dir = 'e2e/out/profile';
rmSync(dir, { recursive: true, force: true });
for (const start of [1, 2, 3]) {
  const c = await chromium.launchPersistentContext(dir, { executablePath: EDGE, headless: false, viewport: null, args: ['--window-size=1920,1080', '--window-position=0,0'] }), page = c.pages()[0] ?? await c.newPage();
  await page.addInitScript(() => { localStorage['wishtory.game'] = 'genshin'; localStorage.removeItem('wishtory.prefs.v1');
    window.__f = []; window.__l = []; let last = 0; const t = (x) => { if (last) window.__f.push([x, x - last]); last = x; requestAnimationFrame(t); }; requestAnimationFrame(t);
    new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__l.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask', buffered: true }); });
  await page.goto('http://127.0.0.1:1483/' + query); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
  const out = [];
  const step = async (name, run) => { const from = await page.evaluate(() => performance.now()); await run(); await page.waitForTimeout(1500);
    out.push(`${name}: ` + await page.evaluate((from) => { const f = window.__f.filter(([t]) => t > from).map(([, d]) => d), l = window.__l.filter(([t]) => t > from); return `worst ${Math.max(...f).toFixed(0)}, late ${f.filter((d) => d > 25).length} of ${f.length}, long ${JSON.stringify(l.map(([, d]) => d))}`; }, from)); };
  for (const n of [1, 2, 3, 0]) await step(`pool ${n + 1}`, () => page.locator('#page [role=tab]').nth(n).click());
  for (const k of [2, 3, 1]) await step(`game ${k}`, () => page.keyboard.press(`Control+${k}`));
  console.log(`start ${start}\n  ${out.join('\n  ')}`);
  await page.waitForTimeout(1500); await c.close();
}
