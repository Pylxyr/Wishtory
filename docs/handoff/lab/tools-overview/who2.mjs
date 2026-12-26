// who calls for a forced layout during a game change: stacks of UpdateLayoutTree/Layout with a JS stack
import { readFileSync } from 'node:fs';
import { launch } from './lib.mjs';
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
const c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(3000);
for (const k of [2, 3, 1]) { await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(1500); }
await b.startTracing(page, { categories: ['devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-devtools.timeline.stack'] });
await page.keyboard.press('Control+2'); await page.waitForTimeout(1000);
const t = JSON.parse(await b.stopTracing()).traceEvents;
for (const e of t.filter((e) => /^(UpdateLayoutTree|Layout)$/.test(e.name) && e.dur > 300)) { const s = e.args?.beginData?.stackTrace ?? e.args?.data?.stackTrace; console.log(e.name, (e.dur / 1000).toFixed(1), (s ?? []).slice(0, 5).map((f) => `${f.functionName}:${f.lineNumber}`).join(' < ')); }
await b.close();
