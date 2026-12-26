import { launch, open, settle, pool, } from './lib.mjs';
import { hardest } from './hard.mjs';
const b = await launch(), jobs = [];
for (const game of ['genshin', 'star_rail', 'zenless']) for (const p of ['character', 'weapon', 'standard']) for (const [w, h] of [[1280, 720], [1920, 1080], [1080, 1920]]) jobs.push({ game, p, w, h });
await pool(jobs, 3, async ({ game, p, w, h }) => {
  const { page, context, errors } = await open(b, { width: w, height: h, prefs: { poolOf: { [game]: p } }, store: { 'wishtory.game': game }, init: hardest(game) });
  await page.waitForTimeout(2500); await page.screenshot({ path: `h-${game}-${p}-${w}.png` }); if (errors.length) console.log(game, p, w, errors); await context.close();
});
await b.close();
