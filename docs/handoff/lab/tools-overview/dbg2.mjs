import { launch, open } from './lib.mjs';
const b = await launch();
for (const [width, height, pool] of [[320, 240, 'character'], [2160, 3840, 'weapon']]) {
  const { page } = await open(b, { width, height, still: true, store: { 'wishtory.game': 'star_rail' }, prefs: { poolOf: { star_rail: pool } } });
  await page.locator('#page h2').first().waitFor(); await page.waitForTimeout(2500);
  console.log(width, JSON.stringify(await page.evaluate(() => [...document.querySelectorAll('#pool-stage .face')].map((f) => { const r = document.createRange(), w = f.querySelector('.who'), img = f.querySelector('.visible img'), a = f.querySelector('.art'); r.selectNodeContents(w); const p = f.querySelector('.place').getBoundingClientRect(); return [w.textContent, r.getBoundingClientRect().width | 0, p.width | 0, a.clientHeight, img?.clientHeight, img?.style.cssText, img?.parentElement.className]; }))));
}
await b.close();
