// node warm4.mjs   what makes the graphics process build shaders when Star Rail is entered for the first time (fresh profile each)
import { launch } from './lib.mjs';
const V = {
  base: '', nopage: '#page { display: none !important; }', norail: 'nav, .rail { visibility: hidden !important; }', nobar: 'header { visibility: hidden !important; }',
  noclip: '* { clip-path: none !important; }', nomask: '* { mask-image: none !important; }', nograd: '* { background-image: none !important; }',
  nosvg: '#page svg { visibility: hidden !important; }', noart: '#page .art { display: none !important; }', noicon: '#page .icon { display: none !important; }',
  novt: '::view-transition-group(*), ::view-transition-old(*), ::view-transition-new(*) { animation: none !important; }', notext: '#page { color: transparent !important; } #page * { color: transparent !important; }'
};
const [game = '2', ...only] = process.argv.slice(2);
for (const [name, css] of Object.entries(V)) {
  if (only.length && !only.includes(name)) continue;
  const all = [];
  for (let run = 0; run < 2; run++) {
    const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
    const page = await (await b.newContext({ viewport: null })).newPage();
    await page.addInitScript(() => { const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(last - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
    await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); if (css) await page.addStyleTag({ content: css }); await page.waitForTimeout(4000);
    await page.evaluate(() => { window.__m.on = performance.now(); }); await page.keyboard.press(`Control+${game}`); await page.waitForTimeout(1800);
    all.push(JSON.stringify(await page.evaluate(() => window.__m.frames))); await b.close();
  }
  console.log(name.padEnd(8), all.join('   '));
}
