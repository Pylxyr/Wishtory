// every pool of every game at some sizes: node pools.mjs tag "1920x1080,1080x1920" [mode] [query]
import { launch, open, settle, pool } from './lib.mjs';
import { misfits } from '../harness.mjs';
const [tag, sizes = '1920x1080', mode = 'dark', query = '', games = 'genshin,star_rail,zenless'] = process.argv.slice(2);
const b = await launch(), jobs = [];
for (const game of games.split(',')) for (const size of sizes.split(',')) jobs.push({ game, size });
await pool(jobs, 6, async ({ game, size }) => {
  const [width, height] = size.split('x').map(Number);
  const { context, page, errors } = await open(b, { width, height, still: true, query, prefs: { mode }, store: { 'wishtory.game': game, 'wishtory.page': 'overview' } });
  const tabs = page.getByRole('tablist').nth(1).getByRole('tab');
  await tabs.first().waitFor();
  for (let i = 0; i < await tabs.count(); i++) {
    await tabs.nth(i).click(); await page.mouse.move(5, height - 5); await settle(page, 700);
    await page.screenshot({ path: `e2e/out/${tag}-${game}-${size}-${i}.png` });
    const wrong = [...await misfits(page, { oneScreen: width >= 960 && height >= 504 }), ...errors];
    if (wrong.length) console.log(`${game} ${size} pool ${i}: ${wrong.join(' | ')}`);
  }
  await context.close();
});
await b.close();
