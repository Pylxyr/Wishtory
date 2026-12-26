// where the dial, the field and the last ones stand in every pool, per window
import { launch, open, settle } from './lib.mjs';
const b = await launch();
for (const [width, height] of [[1366, 768], [1440, 900], [1920, 1080], [2560, 1440], [960, 1008], [1080, 1920]]) for (const game of ['genshin', 'star_rail', 'zenless']) {
  const { page, context } = await open(b, { width, height, still: true, art: false, store: { 'wishtory.game': game } });
  await settle(page, 500);
  const at = [];
  for (const id of await page.locator('#page [role=tab][id^=pool-stage-tab]').evaluateAll((all) => all.map((t) => t.id))) {
    await page.locator(`#${id}`).click(); await page.waitForTimeout(250);
    at.push(id.replace('pool-stage-tab-', '') + ' ' + await page.evaluate(() => ['.dial[role=img]', '.saved', '.last .row'].map((s) => { const r = document.querySelector(`#pool-stage ${s}`)?.getBoundingClientRect(); return r ? `${Math.round(r.left)},${Math.round(r.top)}${s.startsWith('.dial') ? `,${Math.round(r.width)}` : ''}` : '-'; }).join(' ')));
  }
  console.log(`${width}x${height} ${game}\n   ${at.join('\n   ')}`); await context.close();
}
await b.close();
