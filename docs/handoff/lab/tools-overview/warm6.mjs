// node warm6.mjs   what the page itself makes the graphics process build, with the shell hidden: every game and pool once, fresh profile
import { launch } from './lib.mjs';
const css = process.argv[2] ?? '';
for (let run = 0; run < 3; run++) {
  const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
  const page = await (await b.newContext({ viewport: null })).newPage(), out = [];
  await page.addInitScript(() => { const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(last - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
  await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); await page.addStyleTag({ content: 'header, nav, .rail { visibility: hidden !important; } header *, nav *, .rail * { visibility: hidden !important; } .app { grid-template-columns: 5rem minmax(0, 1fr) !important; }' + css }); await page.waitForTimeout(4000);
  const say = async (name, act) => { await page.evaluate(() => { window.__m.frames = []; window.__m.on = performance.now(); }); await act(); await page.waitForTimeout(1500); const f = await page.evaluate(() => window.__m.frames); if (f.length) out.push(`${name}${JSON.stringify(f)}`); };
  for (const g of [1, 2, 3]) { if (g > 1) await say(`game ${g}`, () => page.keyboard.press(`Control+${g}`)); for (let i = 1; i < 4; i++) if (await page.locator('#page [role=tab]').count() > i) await say(`g${g} pool ${i + 1}`, () => page.locator('#page [role=tab]').nth(i).click()); }
  for (const g of [1, 2, 3]) await say(`again ${g}`, () => page.keyboard.press(`Control+${g}`));
  console.log(out.join('  ') || 'none'); await b.close();
}
