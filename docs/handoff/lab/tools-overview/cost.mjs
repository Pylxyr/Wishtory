// node cost.mjs <label> <pools|games> [rounds] [WxH] [query]   what a change costs, from a trace: per change the work on the main thread by kind,
// the longest single task, raster and decode, the graphics card, and the frames that came late. A real window on the real graphics card.
import { launch } from './lib.mjs'; import { writeFileSync } from 'node:fs';
const [label, what = 'pools', rounds = '4', size = '1920x1080', query = '?pulls=50000'] = process.argv.slice(2);
const cold = process.env.COLD === '1';
const b = await launch({ headless: false, args: [`--window-size=${size.replace('x', ',')}`, '--window-position=0,0'] });
const c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.addInitScript(() => { if (!localStorage['wishtory.game']) localStorage['wishtory.game'] = 'genshin'; });
await c.route(/assets\/mock-/, async (route) => { const r = await route.fetch(), body = await r.text(), name = body.match(/export ?\{ ?([\w$]+)( as invoke)?/)[1]; await route.fulfill({ response: r, body: body + '\n;window.__invoke = ' + name + ';' }); });
await page.goto('http://127.0.0.1:1483/' + query); await page.locator('#page[aria-busy=false]').waitFor();
await page.evaluate(async () => { for (const { game, uid } of await window.__invoke('list_accounts', {})) await window.__invoke('get_pity', { game, uid }); });
if (process.env.FIX) await page.addStyleTag({ content: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; }' });
await page.waitForTimeout(5000);
const steps = what === 'pools' ? ['weapon', 'standard', 'chronicled', 'character'].map((p) => [p, () => page.evaluate((id) => { performance.mark('change'); document.getElementById(id).click(); }, `pool-stage-tab-${p}`)])
  : ['Honkai: Star Rail', 'Zenless Zone Zero', 'Genshin Impact'].map((g) => [g.split(/\W/)[0], () => page.evaluate((name) => { performance.mark('change'); [...document.querySelectorAll('button')].find((e) => (e.ariaLabel ?? e.textContent).trim() === name || e.title === name).click(); }, g)]);
if (process.env.POOLS) for (const n of [1, 2, 3, 0]) { await page.locator('#page [role=tab]').nth(n).click(); await page.waitForTimeout(1300); }
if (!cold) for (const [, go] of steps) { await go(); await page.waitForTimeout(1500); }
const all = [];
for (let r = 0; r < +rounds; r++) for (const [name, go] of steps) {
  await b.startTracing(page, { categories: ['v8', 'blink_gc', 'disabled-by-default-v8.gc', 'disabled-by-default-blink_gc', 'toplevel', 'cc', 'gpu', 'viz', 'blink.user_timing', 'devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-devtools.timeline.frame', 'benchmark'] });
  await go(); await page.waitForTimeout(700);
  const { traceEvents: ev } = JSON.parse((await b.stopTracing()).toString());
  const mark = ev.find((e) => e.name === 'change' && /user_timing/.test(e.cat)); if (!mark) { console.log('no mark'); continue; }
  const t0 = mark.ts, end = t0 + 350e3, main = `${mark.pid}|${mark.tid}`, near = ev.filter((e) => e.ts >= t0 - 1e3 && e.ts < end && e.ph === 'X');
  const onMain = near.filter((e) => `${e.pid}|${e.tid}` === main), sum = (list) => list.reduce((a, e) => a + (e.dur ?? 0) / 1000, 0), of = (...names) => sum(onMain.filter((e) => names.includes(e.name)));
  const tasks = onMain.filter((e) => e.name === 'RunTask' || e.name === 'ThreadControllerImpl::RunTask').map((e) => ({ at: (e.ts - t0) / 1000, ms: e.dur / 1000 })).sort((x, y) => y.ms - x.ms);
  const reports = ev.filter((e) => e.name === 'PipelineReporter' && e.ph === 'b' && e.ts >= t0 - 1e3 && e.ts < end).map((e) => e.args?.frame_reporter ?? e.args?.chrome_frame_reporter ?? {});
  const row = { name, r, script: of('FunctionCall', 'EvaluateScript', 'RunMicrotasks'), style: of('UpdateLayoutTree'), layout: of('Layout'), prepaint: of('PrePaint'), paint: of('Paint'), layers: of('Layerize', 'Commit', 'UpdateLayer'), longest: tasks[0]?.ms ?? 0, longestAt: tasks[0]?.at ?? 0,
    decode: sum(near.filter((e) => /^(Decode Image|ImageDecodeTask|Decode LazyPixelRef)$/.test(e.name))), raster: sum(near.filter((e) => e.name === 'RasterTask')), gpu: sum(near.filter((e) => e.name === 'GPUTask')), gpuLongest: Math.max(0, ...near.filter((e) => e.name === 'GPUTask').map((e) => e.dur / 1000)),
    dropped: reports.filter((x) => x.state === 'STATE_DROPPED' && x.affects_smoothness).length };
  all.push(row); if (process.env.KEEP) writeFileSync(`e2e/out/trace-${label}-${name}-${r}.json`, JSON.stringify({ traceEvents: ev }));
}
await b.close();
const mid = (list) => list.sort((x, y) => x - y)[Math.floor(list.length / 2)], f = (n) => n.toFixed(1).padStart(5);
const table = {}; for (const name of new Set(all.map((x) => x.name))) { const one = all.filter((x) => x.name === name); table[name] = Object.fromEntries(['script', 'style', 'layout', 'paint', 'layers', 'longest', 'decode', 'raster', 'gpu', 'gpuLongest', 'dropped'].map((k) => [k, k === 'dropped' ? one.reduce((a, x) => a + x.dropped, 0) + '/' + one.length : `${f(mid(one.map((x) => x[k])))} (${f(Math.max(...one.map((x) => x[k])))})`])); }
console.log(label, size, 'middle (worst) in ms, dropped frames / changes'); console.table(table); writeFileSync(`e2e/out/cost-${label}-${what}.json`, JSON.stringify(all));
