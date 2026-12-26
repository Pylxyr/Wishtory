// node keep.mjs [starts] [query]   the same visit in one kept profile, start after start: late frames and shaders built in each step
import { EDGE } from './lib.mjs'; import { chromium } from 'playwright'; import { rmSync } from 'node:fs';
const [starts = '3', query = '?pulls=50000', fix = 'fix'] = process.argv.slice(2), dir = 'e2e/out/profile-keep'; rmSync(dir, { recursive: true, force: true });
for (let s = 1; s <= +starts; s++) {
  const c = await chromium.launchPersistentContext(dir, { executablePath: EDGE, headless: false, viewport: null, args: ['--window-size=1920,1080', '--window-position=0,0'] }), b = c.browser(), page = c.pages()[0] ?? await c.newPage();
  await page.addInitScript(() => { localStorage['wishtory.game'] = 'genshin'; const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(last - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
  await c.route(/assets\/mock-/, async (route) => { const r = await route.fetch(), body = await r.text(), name = body.match(/export ?\{ ?([\w$]+)( as invoke)?/)[1]; await route.fulfill({ response: r, body: body + '\n;window.__invoke = ' + name + ';' }); });
  await page.goto('http://127.0.0.1:1483/' + query); await page.locator('#page[aria-busy=false]').waitFor();
  await page.evaluate(async () => { for (const { game, uid } of await window.__invoke('list_accounts', {})) await window.__invoke('get_pity', { game, uid }); });
  if (fix === 'fix') await page.addStyleTag({ content: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; }' });
  await page.waitForTimeout(4000);
  const out = [], step = async (name, act, ms) => { await page.evaluate(() => { window.__m.frames = []; window.__m.on = performance.now(); }); await act(); await page.waitForTimeout(ms); const f = await page.evaluate(() => { window.__m.on = 0; return window.__m.frames; }); out.push(f.length ? `${name} ${f.map(([a, d]) => `${a}:${d}`).join(' ')}` : ''); };
  for (const n of [1, 2, 3, 0]) await step(`pool${n + 1}`, () => page.locator('#page [role=tab]').nth(n).click(), 1300);
  for (let r = 1; r < 4; r++) for (const k of [2, 3, 1]) await step(`game${k}/${r}`, () => page.keyboard.press(`Control+${k}`), 1800);
  console.log(`start ${s}: ${out.length} changes, late in ${out.filter(Boolean).length}: ${out.filter(Boolean).join(' | ')}`);
  await c.close(); await new Promise((r) => setTimeout(r, 1500));
}
