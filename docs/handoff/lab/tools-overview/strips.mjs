// the strip alone, one under the other: node strips.mjs <tag> <game> <query> sizes…
import { launch, open, settle } from './lib.mjs';
const [tag, game, query, ...sizes] = process.argv.slice(2), b = await launch(), shots = [];
for (const size of sizes) { const [width, height] = size.split('x').map(Number), { page, context } = await open(b, { width, height, still: true, query: query === '-' ? '' : query, store: { 'wishtory.game': game } });
  await settle(page, 500); shots.push([size, (await page.locator('.strip').screenshot()).toString('base64')]); await context.close(); }
const p = await b.newPage({ viewport: { width: 1900, height: 400 } });
await p.setContent(`<body style="margin:0;background:#444;color:#fff;font:12px sans-serif">${shots.map(([s, d]) => `<div>${s}</div><img src="data:image/png;base64,${d}" style="max-width:1900px;display:block;margin-bottom:6px">`).join('')}`);
await p.screenshot({ path: `e2e/out/strips-${tag}.png`, fullPage: true }); await b.close();
