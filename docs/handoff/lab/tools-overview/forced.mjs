// node forced.mjs WxH  the page in the contrast themes of Windows
import { launch, open, settle, pool } from './lib.mjs';
const [size = '1366x768'] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch(), jobs = [];
for (const game of ['genshin', 'star_rail', 'zenless']) for (const scheme of ['dark', 'light']) jobs.push([game, scheme]);
await pool(jobs, 3, async ([game, scheme]) => {
  const { context, page } = await open(b, { width, height, still: true, scheme, prefs: { mode: 'system', pullsToSpend: { 'genshin|812345678': 62 } }, store: { 'wishtory.game': game } });
  await page.emulateMedia({ forcedColors: 'active', colorScheme: scheme, reducedMotion: 'reduce' });
  await settle(page, 900); await page.screenshot({ path: `e2e/out/forced-${game}-${scheme}.png` }); await context.close();
});
await b.close();
