import { launch, realArt, URL0 } from './lib.mjs';
const b = await launch();
for (const [width, height] of [[960, 1008], [1366, 768]]) {
  const context = await b.newContext({ viewport: { width, height } }); await realArt(context); const page = await context.newPage();
  await page.addInitScript(() => { localStorage.setItem('wishtory.game', 'star_rail'); });
  const s = await context.newCDPSession(page), events = []; s.on('Tracing.dataCollected', ({ value }) => events.push(...value));
  await s.send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['devtools.timeline', 'disabled-by-default-devtools.timeline', 'loading', 'v8.execute'] } });
  await page.goto(`${URL0}/?slow=1`); await page.waitForTimeout(3000);
  const done = new Promise((r) => s.once('Tracing.tracingComplete', r)); await s.send('Tracing.end'); await done;
  const shifts = events.filter((e) => e.name === 'LayoutShift').sort((a, c) => a.ts - c.ts);
  console.log(`== ${width}: ${shifts.length} shifts`);
  const last = shifts.at(-1); if (!last) continue;
  const near = events.filter((e) => e.tid === last.tid && e.pid === last.pid && e.ts > last.ts - 25000 && e.ts < last.ts + 6000 && ['UpdateLayoutTree', 'Layout', 'PrePaint', 'Paint', 'Commit', 'LayoutShift', 'FireAnimationFrame', 'RunMicrotasks', 'TimerFire', 'Layerize', 'BeginMainThreadFrame', 'FunctionCall', 'EventDispatch'].includes(e.name)).sort((a, c) => a.ts - c.ts);
  let line = ''; for (const e of near) line += `${((e.ts - last.ts) / 1000).toFixed(1)} ${e.name}${e.name === 'FunctionCall' ? `(${e.args.data?.functionName || '?'})` : ''}${e.name === 'LayoutShift' ? `[${e.args.data?.score?.toFixed(5)}]` : ''}; `;
  console.log(line); await context.close();
}
await b.close();
