import { launch, open, settle } from './lib.mjs';
const b = await launch();
for (const [width, height] of [[1366, 768], [1440, 900], [2560, 1440], [960, 1008]]) for (const game of ['genshin', 'star_rail', 'zenless']) {
  const { page, context } = await open(b, { width, height, still: true, art: false, store: { 'wishtory.game': game } }); await settle(page, 400); const at = [];
  for (const id of await page.locator('#page [role=tab][id^=pool-stage-tab]').evaluateAll((all) => all.map((t) => t.id))) { await page.locator(`#${id}`).click(); await page.waitForTimeout(200);
    at.push(id.replace('pool-stage-tab-', '').padEnd(12) + await page.evaluate(() => ['.dial[role=img]', '.words', '.says', '.saved', '.last', '.last .row', '.key', '.fours'].map((s) => { const e = document.querySelector(`#pool-stage .numbers ${s}`), r = e?.getBoundingClientRect(); return `${s} ${r ? `${r.width.toFixed(0)}x${r.height.toFixed(1)}` : '-'}`; }).join('  '))); }
  console.log(`${width}x${height} ${game}\n   ${at.join('\n   ')}`); await context.close();
}
await b.close();
