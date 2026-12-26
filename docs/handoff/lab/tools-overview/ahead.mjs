// node ahead.mjs [game]  what the first visit to each pool looks like: ms from the click until the right pictures are seen
import { launch, open } from './lib.mjs';
const [game = 'genshin'] = process.argv.slice(2);
const b = await launch(), { page } = await open(b, { width: 1920, height: 1080, store: { 'wishtory.game': game } });
let n = 0, bytes = 0; page.on('response', async (r) => { if (/enka|github/.test(r.url())) { n++; bytes += Number(r.headers()['content-length'] ?? 0); } });
await page.locator('#page h2').first().waitFor();
for (let i = 0, last = -1; i < 40 && last !== n; i++) { last = n; await page.waitForTimeout(1000); }
console.log(game, n, 'pictures,', (bytes / 1e6).toFixed(1), 'MB');
for (const i of [1, 2, 3, 0]) {
  if (await page.locator('#page [role=tab]').count() <= i) continue;
  const ms = await page.evaluate((i) => new Promise((done) => {
    const at = performance.now(), before = [...document.querySelectorAll('#pool-stage .visible img')].map((x) => x.src).join();
    document.querySelectorAll('#page [role=tab]')[i].click();
    const look = () => { const now = [...document.querySelectorAll('#pool-stage .visible img')].map((x) => x.src).join(); if (now && now !== before) done(Math.round(performance.now() - at)); else if (performance.now() - at > 5000) done('never'); else requestAnimationFrame(look); };
    look(); }), i);
  console.log('  pool', i, ms, 'ms'); await page.waitForTimeout(700);
}
await b.close();
