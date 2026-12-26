// node inside.mjs [times]   the main thread on a change of game, step by step, median of many changes
import { launch } from './lib.mjs'; import { writeFileSync } from 'node:fs';
const times = +(process.argv[2] ?? 12);
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
const c = await b.newContext({ viewport: null }), page = await c.newPage(), cdp = await c.newCDPSession(page);
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor();
await page.addStyleTag({ content: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; }' });
await page.waitForTimeout(3000);
for (const k of [2, 3, 1, 2, 3, 1]) { await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(900); }
await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 100 });
const all = { 2: [], 3: [], 1: [] }, selfs = {};
for (let i = 0; i < times; i++) {
  const k = [2, 3, 1][i % 3];
  await b.startTracing(page, { categories: ['blink', 'cc', 'devtools.timeline', 'disabled-by-default-devtools.timeline', 'v8'] }); await cdp.send('Profiler.start');
  await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(700);
  const { profile } = await cdp.send('Profiler.stop'), raw = await b.stopTracing(), t = JSON.parse(raw).traceEvents;
  if (i === times - 1) writeFileSync('e2e/out/inside.json', raw);
  const key = t.find((e) => e.name === 'EventDispatch' && e.args?.data?.type === 'keydown').ts, main = t.find((e) => e.name === 'ViewTransition::ProcessCurrentState' && e.args.state === 'CaptureCommitted'), after = t.filter((e) => e.name === 'ProxyMain::BeginMainFrame' && e.ph === 'X' && e.ts > main.ts && e.dur > 100)[0], sum = (re, from, to) => t.filter((e) => re.test(e.name) && e.ph === 'X' && e.tid === main.tid && e.ts >= from && e.ts < to).reduce((s, e) => s + e.dur, 0) / 1000;
  all[k].push({ callback: main.dur / 1000, styleIn: sum(/^UpdateLayoutTree$/, main.ts, main.ts + main.dur), layoutIn: sum(/^Layout$/, main.ts, main.ts + main.dur), frame: after.dur / 1000, styleFrame: sum(/^UpdateLayoutTree$/, after.ts, after.ts + after.dur), layoutFrame: sum(/^Layout$/, after.ts, after.ts + after.dur), prepaint: sum(/^(PrePaint)$/, after.ts, after.ts + after.dur), paint: sum(/^Paint$/, after.ts, after.ts + after.dur), firstFrameAfterKey: (after.ts + after.dur - key) / 1000 });
  const by = new Map(profile.nodes.map((n) => [n.id, n])); profile.samples.forEach((id, s) => { const n = by.get(id).callFrame, nm = `${n.functionName || '(anon)'}:${n.lineNumber}`; if (!/^\((idle|program|root)/.test(nm)) selfs[nm] = (selfs[nm] ?? 0) + profile.timeDeltas[s] / 1000 / times; });
}
const med = (x) => x.sort((p, q) => p - q)[Math.floor(x.length / 2)];
for (const [k, rows] of Object.entries(all)) console.log(`game ${k}  ` + Object.keys(rows[0]).map((f) => `${f} ${med(rows.map((r) => r[f])).toFixed(1)}`).join('  '));
console.log(Object.entries(selfs).sort((x, y) => y[1] - x[1]).slice(0, 25).map(([n, v]) => `${v.toFixed(2)} ${n}`).join(' | '));
await b.close();
