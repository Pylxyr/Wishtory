// node copy.mjs   the text of the page in the order of the screen, and every word that comes three times or more within four lines
import { launch, open, settle } from './lib.mjs';
const STOP = new Set('with your yours this that from into have more what here then than they them until only took before after'.split(' '));
const b = await launch();
for (const [game, query] of [['genshin', ''], ['star_rail', ''], ['zenless', ''], ['genshin', '?accounts=0'], ['genshin', '?pulls=0']]) for (const [width, height] of [[1366, 768], [2560, 1080]]) {
  const { page, context } = await open(b, { width, height, query, store: { 'wishtory.game': game } });
  await settle(page, 1500);
  const lines = (await page.locator('.overview').innerText()).split('\n').map((l) => l.trim()).filter(Boolean), at = {};
  lines.forEach((line, i) => { for (const w of new Set(line.toLowerCase().match(/[a-z]{4,}/g) ?? [])) { const k = w.replace(/s$/, ''); if (!STOP.has(w)) (at[k] ??= []).push(i); } });
  const stutter = Object.entries(at).filter(([, all]) => all.some((_, i) => i + 2 < all.length && all[i + 1] - all[i] < 4 && all[i + 2] - all[i + 1] < 4));
  console.log(game, query, `${width}x${height}`, lines.length, 'lines', stutter.length ? stutter.map(([w, all]) => `"${w}": ${all.map((i) => lines[i]).join(' / ')}`).join('\n   ') : 'no stutter');
  await context.close();
}
await b.close();
