// node late.mjs   the scenario of frames.mjs, and for every late frame what the threads did in it
import { EDGE } from './lib.mjs'; import { chromium } from 'playwright'; import { writeFileSync } from 'node:fs';
const c = await chromium.launchPersistentContext('e2e/out/profile-keep', { executablePath: EDGE, headless: false, viewport: null, args: ['--window-size=1920,1080', '--window-position=0,0'] }), b = c.browser(), page = c.pages()[0];
await page.addInitScript(() => { const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(last - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
await c.route(/assets\/mock-/, async (route) => { const r = await route.fetch(), body = await r.text(), name = body.match(/export ?\{ ?([\w$]+)( as invoke)?/)[1]; await route.fulfill({ response: r, body: body + '\n;window.__invoke = ' + name + ';' }); });
await page.goto('http://127.0.0.1:1483/' + (process.argv[2] ?? '')); await page.locator('#page[aria-busy=false]').waitFor();
await page.evaluate(async () => { for (const { game, uid } of await window.__invoke('list_accounts', {})) await window.__invoke('get_pity', { game, uid }); });
await page.addStyleTag({ content: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; }' });
await page.waitForTimeout(4000);
const step = async (name, act, ms) => {
  await b.startTracing(page, { categories: ['blink.user_timing', 'cc', 'gpu', 'viz', 'blink', 'v8', 'devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-v8.gc', 'toplevel', 'gpu.dawn', 'disabled-by-default-gpu.dawn'] });
  await page.evaluate(() => { performance.mark('begin-step'); window.__m.frames = []; window.__m.on = performance.now(); }); await act(); await page.waitForTimeout(ms);
  const f = await page.evaluate(() => { window.__m.on = 0; return window.__m.frames; }), raw = await b.stopTracing();
  if (!f.length) return;
  const file = `e2e/out/late-${name.replace(/ /g, '-')}.json`; writeFileSync(file, raw);
  const t = JSON.parse(raw).traceEvents, names = {}; for (const e of t) if (e.name === 'thread_name') names[`${e.pid}|${e.tid}`] = e.args.name;
  const zero = t.find((e) => e.name === 'begin-step')?.ts;
  console.log(`== ${name}: ${JSON.stringify(f)}`);
  for (const [at, long] of f) {
    const from = zero + at * 1000, to = from + long * 1000, by = {};
    for (const e of t) if (e.ph === 'X' && e.dur > 1500 && e.ts < to && e.ts + e.dur > from && !/VSync|RunTask|Receive mojo|ThreadControllerImpl|RunWorkerTask/.test(e.name + (names[`${e.pid}|${e.tid}`] ?? ''))) { const k = `${(names[`${e.pid}|${e.tid}`] ?? '').slice(0, 20)} ${e.name.slice(0, 60)}`; const d = (Math.min(to, e.ts + e.dur) - Math.max(from, e.ts)) / 1000; (by[k] ??= [0, 0]); by[k][0] += d; by[k][1]++; }
    for (const [k, [d, n]] of Object.entries(by).sort((x, y) => y[1][0] - x[1][0]).slice(0, 12)) console.log(`     ${d.toFixed(0).padStart(4)} ms in ${n}  ${k}`);
  }
};
const tab = (n) => page.locator('#page [role=tab]').nth(n);
for (const n of [1, 2, 3, 0, 1, 0]) await step(`pool ${n + 1}`, () => tab(n).click(), 1300);
for (let r = 1; r < 13; r++) for (const k of [2, 3, 1]) await step(`game ${k} round ${r}`, () => page.keyboard.press(`Control+${k}`), 1800);
await c.close();
