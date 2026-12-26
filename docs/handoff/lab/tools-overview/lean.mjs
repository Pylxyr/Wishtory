// node lean.mjs [WxH] [game] [pool]   what a move of the pointer over the stage costs: styles worked out, and how long that and the scripts take
import { launch, open, settle } from './lib.mjs';
const [size = '2560x1080', game = 'genshin', pool = 'character'] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch({ args: ['--ignore-gpu-blocklist'] }), { page, context } = await open(b, { width, height, store: { 'wishtory.game': game }, prefs: { poolOf: { [game]: pool } } });
await settle(page, 3000);
const s = await context.newCDPSession(page), events = [];
s.on('Tracing.dataCollected', ({ value }) => events.push(...value));
const quiet = async (name, act) => {
  events.length = 0;
  await s.send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['devtools.timeline', 'disabled-by-default-devtools.timeline'] } });
  const frames = await page.evaluate(() => { window.__n = 0; const f = () => { window.__n++; window.__on && requestAnimationFrame(f); }; window.__on = true; f(); return performance.now(); });
  const moves = await act();
  const [n, ms] = await page.evaluate((from) => { window.__on = false; return [window.__n, performance.now() - from]; }, frames);
  const done = new Promise((r) => s.once('Tracing.tracingComplete', r)); await s.send('Tracing.end'); await done;
  const of = (...names) => events.filter((e) => names.includes(e.name) && e.dur !== undefined), sum = (all) => all.reduce((t, e) => t + e.dur, 0) / 1000;
  const styles = of('UpdateLayoutTree'), counts = styles.map((e) => e.args.elementCount ?? 0);
  console.log(name.padEnd(8), `${n} frames in ${ms | 0} ms, ${moves} moves |`, `styles: ${styles.length} times, ${(counts.reduce((a, c) => a + c, 0) / Math.max(1, moves || n)).toFixed(1)} elements and ${(sum(styles) / Math.max(1, moves || n)).toFixed(3)} ms per ${moves ? 'move' : 'frame'}, slowest ${(Math.max(0, ...styles.map((e) => e.dur)) / 1000).toFixed(2)} ms |`,
    `layout ${(sum(of('Layout')) / Math.max(1, moves || n)).toFixed(3)}, paint ${(sum(of('Paint', 'PrePaint')) / Math.max(1, moves || n)).toFixed(3)}, script ${(sum(of('FunctionCall', 'FireAnimationFrame')) / Math.max(1, moves || n)).toFixed(3)} ms`);
};
await quiet('still', async () => { await page.waitForTimeout(2000); return 0; });
await quiet('moving', async () => { for (let i = 0; i < 120; i++) { await page.mouse.move(width * (0.2 + 0.6 * Math.abs(Math.sin(i / 19))), height * (0.35 + 0.4 * Math.abs(Math.cos(i / 13)))); await page.waitForTimeout(8); } return 120; });
await page.waitForTimeout(2500);
await quiet('after', async () => { await page.waitForTimeout(1500); return 0; });
await b.close();
