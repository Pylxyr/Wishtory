// node warm.mjs   which rule makes the graphics card build a new shader when the weapon pool is seen for the first time
import { launch } from './lib.mjs';
const V = {
  base: '',
  noclip: '.thing { overflow: visible !important; }',
  layer: '.picture { will-change: opacity; }',
  instant: '.picture { transition: none !important; }',
  nothing: '.thing { display: none !important; }',
  noicons: '#page .last, #page .fours { display: none !important; }',
  nodial: '#pool-stage .dial { visibility: hidden !important; }',
  nomask: '.painting, .painting img { mask-image: none !important; }',
  notext: '#pool-stage .words, #pool-stage p, #pool-stage h2 { visibility: hidden !important; }'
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
