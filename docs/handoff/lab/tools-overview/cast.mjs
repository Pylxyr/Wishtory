// node cast.mjs <game> <mode> [kind] [WxH] [from] [n]  who can stand on the standard stage, one picture each, cropped to the art
import { readFileSync } from 'node:fs';
import { launch, open, settle, pool } from './lib.mjs';
const [game, mode, kind = 'character', size = '1100x760', from = 0, n = 24] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const key = { genshin: 'hk4e', star_rail: 'hkrpg', zenless: 'nap' }[game];
const items = JSON.parse(readFileSync('catalog/catalog.json', 'utf8')).items.filter((i) => i.game === key && i.rarity === 5 && i.kind === kind).slice(+from, +from + +n);
const b = await launch();
await pool(items, 6, async (item) => {
  const { page, context } = await open(b, { width, height, still: true, prefs: { mode, poolOf: { [game]: 'standard' } }, store: { 'wishtory.game': game },
    init: `window.__wishtoryMock = { get_pity: async (_a, real) => (await real()).map((p) => ({ ...p, recent_fives: p.recent_fives.map((f, i) => i ? f : { ...f, item_id: ${JSON.stringify(item.id)}, name: ${JSON.stringify(item.name)} }) })) };` });
  await settle(page, 700);
  await page.locator('.figures').first().screenshot({ path: `e2e/out/cast/${game}-${mode}-${item.name.replace(/[^A-Za-z]+/g, '_')}.png` });
  await context.close();
});
await b.close();
