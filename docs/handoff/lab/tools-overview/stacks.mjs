// who makes the browser work out styles or layout inside a script, during one change of pool (dist-names)
import { launch } from './lib.mjs';
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const go = (p) => page.evaluate((id) => { performance.mark('change'); document.getElementById(id).click(); }, 'pool-stage-tab-' + p);
for (const p of ['weapon', 'character', 'weapon', 'character']) { await go(p); await page.waitForTimeout(900); }
await b.startTracing(page, { categories: ['blink.user_timing', 'devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-devtools.timeline.stack'] }); await go('weapon'); await page.waitForTimeout(700);
const { traceEvents: ev } = JSON.parse((await b.stopTracing()).toString()), mark = ev.find((e) => e.name === 'change'), by = {};
for (const e of ev.filter((e) => ['UpdateLayoutTree', 'Layout'].includes(e.name) && e.ph === 'X' && e.ts >= mark.ts && e.ts < mark.ts + 400e3)) { const at = (e.ts - mark.ts) / 1000, st = (e.args?.beginData?.stackTrace ?? []).slice(0, 4).map((f) => `${f.functionName || '?'}:${f.lineNumber}`).join(' < ') || 'by the frame', k = `${at < 12 ? 'change' : 'later '} ${e.name} ${st}`; (by[k] ??= { n: 0, ms: 0, el: 0 }).n++; by[k].ms += e.dur / 1000; by[k].el += e.args?.elementCount ?? 0; }
for (const [k, v] of Object.entries(by).sort((x, y) => y[1].ms - x[1].ms)) console.log(`${v.ms.toFixed(2).padStart(6)} ms in ${String(v.n).padStart(3)}, ${v.el} elements  ${k}`);
await b.close();
