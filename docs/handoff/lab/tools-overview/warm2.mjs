// node warm.mjs   which rule makes the graphics card build a new shader when the weapon pool is seen for the first time
import { launch } from './lib.mjs';
const L='.picture { will-change: opacity; } ';const V = {
  layer: L,
  icontrans: L+'#page .last * { transition: none !important; }',
  iconlayer: L+'#page .last img { will-change: opacity; }',
  iconround: L+'#page .last * { border-radius: 0 !important; }',
  iconbg: L+'#page .last * { background: none !important; border-color: transparent !important; box-shadow: none !important }',
  iconimg: L+'#page .last img { display: none !important; }',
  onlylast: L+'#page .last { display: none !important; }',
  onlyfours: L+'#page .fours { display: none !important; }',
};
const only = process.argv.slice(2);
for (const [name, css] of Object.entries(V)) {
  if (only.length && !only.includes(name)) continue;
  const all = [];
  for (let run = 0; run < 2; run++) {
    const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
    const page = await (await b.newContext({ viewport: null })).newPage();
    await page.addInitScript(() => { const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(now - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
    await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor();
    if (css) await page.addStyleTag({ content: css });
    await page.waitForTimeout(4000);
    await page.evaluate(() => { window.__m.on = performance.now(); }); await page.locator('#page [role=tab]').nth(1).click(); await page.waitForTimeout(1500);
    all.push(JSON.stringify(await page.evaluate(() => window.__m.frames))); await b.close();
  }
  console.log(name.padEnd(10), all.join('   '));
}
