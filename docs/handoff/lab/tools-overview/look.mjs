// node look.mjs <tag> <WxH> <game> <pool> [query] [pictures: on|off] [account]
import { launch, open, settle } from './lib.mjs';
const [tag, size, game, pool, query = '', pics = 'on', account] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch(), { page } = await open(b, { width, height, query, still: true, store: { 'wishtory.game': game }, prefs: { poolOf: { [game]: pool }, ...(account ? { accountOf: { [game]: account }, pullsToSpend: { [`${game}|${account}`]: 9999 } } : {}) } });
if (pics === 'off') { await page.route(/enka|githubusercontent/, (r) => r.abort()); await page.reload(); }
await settle(page, 1500); await page.screenshot({ path: `e2e/out/look-${tag}.png` }); await b.close();
