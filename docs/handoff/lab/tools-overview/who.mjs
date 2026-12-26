// node who.mjs   whose code runs in the long task of a first visit with 50,000 pulls
import { launch, open } from './lib.mjs';
const b = await launch(); const { page, context } = await open(b, { query: '?pulls=50000', store: { 'wishtory.game': 'genshin' } }); await page.waitForTimeout(3000);
const s = await context.newCDPSession(page); await s.send('Profiler.enable'); await s.send('Profiler.setSamplingInterval', { interval: 200 });
for (const [name, run] of [['game 2', () => page.keyboard.press('Control+2')], ['pool 2', () => page.locator('#page [role=tab]').nth(1).click()], ['game 1 again', () => page.keyboard.press('Control+1')]]) {
  await s.send('Profiler.start'); await run(); await page.waitForTimeout(1500);
  const { profile } = await s.send('Profiler.stop'), self = new Map(), at = new Map(profile.nodes.map((n) => [n.id, n]));
  profile.samples.forEach((id, i) => { const f = at.get(id).callFrame, dir = f.url ? new URL(f.url).pathname.replace(/^\/(src\/lib\/backend\/mock|src|node_modules).*/, '$1') : `(${f.functionName})`; self.set(dir, (self.get(dir) ?? 0) + profile.timeDeltas[i] / 1000); });
  console.log(name, [...self].filter(([k, v]) => v > 1 && !/idle/.test(k)).sort((x, y) => y[1] - x[1]).map(([k, v]) => `${k} ${v.toFixed(0)} ms`).join(', '));
}
await b.close();
