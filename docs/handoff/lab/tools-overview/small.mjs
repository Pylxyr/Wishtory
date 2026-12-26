// node small.mjs <tag>: whole pages (everything one can scroll to) of the narrow windows
import { launch, open, settle, pool } from './lib.mjs';
const [tag] = process.argv.slice(2), b = await launch();
const jobs = [[640, 480], [490, 800], [320, 700], [700, 1000], [720, 1400]].flatMap((s) => [['genshin', ''], ['star_rail', ''], ['star_rail', '?accounts=0'], ['zenless', '']].map((g) => [s, ...g]));
await pool(jobs, 6, async ([[width, height], game, query]) => {
  const { page, context } = await open(b, { width, height, still: true, query, store: { 'wishtory.game': game } });
  await settle(page, 900);
  const more = await page.evaluate(() => { const p = document.getElementById('page') ?? document.querySelector('.page'); return p.scrollHeight - p.clientHeight; });
  await page.screenshot({ path: `e2e/out/${tag}-${width}x${height}-${game}${query ? '-new' : ''}.png` });
  if (more > 4) { await page.evaluate(() => { const p = document.getElementById('page') ?? document.querySelector('.page'); p.scrollTop = 1e6; }); await page.waitForTimeout(200); await page.screenshot({ path: `e2e/out/${tag}-${width}x${height}-${game}${query ? '-new' : ''}-end.png` }); }
  console.log(width, height, game, query, 'more', more); await context.close();
});
await b.close();
