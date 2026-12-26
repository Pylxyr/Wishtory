// node crop.mjs <tag> <selector> <WxH> <game> <pool> [query] [scale]   a part of the page, enlarged
import { launch, open, settle } from './lib.mjs';
const [tag, selector, size, game, pool, query = '', scale = '2'] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch(), { page } = await open(b, { width, height, query, still: true, deviceScaleFactor: Number(scale), store: { 'wishtory.game': game }, prefs: { poolOf: { [game]: pool } } });
await settle(page, 1200); await page.locator(selector).first().screenshot({ path: `e2e/out/crop-${tag}.png` });
console.log(tag, await page.evaluate(() => { const n = document.querySelector('#pool-stage .last .note'), w = n?.parentElement.parentElement; return n && [n.innerText, Math.round(n.scrollWidth), Math.round(w.clientWidth), n.getClientRects().length, n.offsetHeight].join(' | '); }));
await b.close();
