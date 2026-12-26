// node sweep.mjs <tag> [game,game] [mode,mode] [sizes "WxH,.."] [query] [pool]
import { launch, open, settle, pool } from './lib.mjs';
import { SIZES, misfits } from '../harness.mjs';
const [tag, games = 'genshin,star_rail,zenless', modes = 'dark', sizes = 'all', query = '', which = ''] = process.argv.slice(2);
const list = sizes === 'all' ? [...SIZES, [1440, 2560], [2160, 3840]] : sizes.split(',').map((s) => s.split('x').map(Number));
const b = await launch(), jobs = [];
for (const game of games.split(',')) for (const mode of modes.split(',')) for (const size of list) jobs.push({ game, mode, size });
await pool(jobs, 6, async ({ game, mode, size: [width, height] }) => {
  const { context, page, errors } = await open(b, { width, height, still: true, query, prefs: { mode, ...(which ? { poolOf: { [game]: which } } : {}), pullsToSpend: { 'genshin|812345678': 62, 'zenless|1300975312': 140 } }, store: { 'wishtory.game': game, 'wishtory.page': 'overview' } });
  await settle(page, 900);
  await page.screenshot({ path: `e2e/out/${tag}-${game}-${mode}-${width}x${height}.png` });
  const wrong = [...await misfits(page, { oneScreen: width >= 960 && height >= 504 }), ...errors];
  if (wrong.length) console.log(`${game} ${mode} ${width}x${height}: ${wrong.join(' | ')}`);
  await context.close();
});
await b.close();
