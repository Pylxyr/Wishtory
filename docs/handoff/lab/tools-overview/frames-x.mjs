// node frames.mjs [query] [game] [free] [WxH]   A real window on the real screen. Counts what the compositor says of every frame
// (presented, partly presented, dropped) from a trace, and the times between frames on the page. "free" lifts the limit of the
// screen, so that the time between two frames is what a frame costs.
import { readFileSync } from 'node:fs';
import { launch } from './lib.mjs';
const [query = '', first = 'genshin', free = '', size = '1920x1080'] = process.argv.slice(2), unlimited = free === 'free';
const b = await launch({ headless: false, args: [`--window-size=${size.replace('x', ',')}`, '--window-position=0,0', ...(unlimited ? ['--disable-gpu-vsync', '--disable-frame-rate-limit'] : [])] });
const c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.addInitScript((g) => { if (!localStorage['wishtory.game']) localStorage['wishtory.game'] = g; }, first);
await page.addInitScript(() => {
  const w = window.__m = { frames: [], long: [], on: false }; let last = 0;
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (w.on) w.long.push(Math.round(e.duration)); }).observe({ type: 'longtask' });
  if (location.search.includes('nocount')) return; const tick = (t) => { const now = performance.now(); if (w.on && last) w.frames.push(now - last); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick);
});
// The pulls of every account are made in the page by the stand-in for the core, on the first question. The core has them saved, so
// they are all made on the very first one, before anything is measured.
await c.route(/assets\/mock-/, async (route) => {
  const r = await route.fetch(), body = await r.text(), name = body.match(/export ?\{ ?([\w$]+)( as invoke)?/)[1];
  await route.fulfill({ response: r, body: body + '\n;window.__invoke = ' + name + ';' });
});
await page.goto('http://127.0.0.1:1483/' + query); await page.locator('#page[aria-busy=false]').waitFor();
await page.evaluate(async () => { if (!location.search.includes('noall')) for (const { game, uid } of await window.__invoke('list_accounts', {})) await window.__invoke('get_pity', { game, uid }); });
if (process.env.SHELL_FIX) await page.addStyleTag({ content: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; }' });
await page.waitForTimeout(5000);
console.log((await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio])).join('x'), query, unlimited ? 'without the limit of the screen' : '');
const total = { dropped: 0, late: 0 };
const say = async (name, run, ms) => {
  if (!process.env.NOTRACE) await b.startTracing(page, { categories: ['cc', 'benchmark', 'disabled-by-default-devtools.timeline.frame'] });
  await page.evaluate(() => Object.assign(window.__m, { frames: [], long: [], on: true }));
  await run(); await page.waitForTimeout(ms);
  const m = await page.evaluate(() => { window.__m.on = false; return window.__m; });
  const trace = process.env.NOTRACE ? { traceEvents: [] } : JSON.parse((await b.stopTracing()).toString()), states = {};
  for (const e of trace.traceEvents) if (e.name === 'PipelineReporter' && e.ph === 'b') { const r = e.args?.frame_reporter ?? e.args?.chrome_frame_reporter ?? {}; const k = `${(r.state ?? '?').replace('STATE_', '')}${r.state === 'STATE_DROPPED' ? (r.affects_smoothness ? '!' : '') : ''}`; states[k] = (states[k] ?? 0) + 1; }
  const f = m.frames.sort((x, y) => x - y), q = (p) => f[Math.min(f.length - 1, Math.floor(p * f.length))] ?? 0, late = f.filter((x) => x > (unlimited ? 5.4 : 25)).length;
  total.dropped += states['DROPPED!'] ?? 0; total.late += late;
  console.log(`${name.padEnd(24)} n ${String(f.length).padStart(4)}  median ${q(0.5).toFixed(1)}  99% ${q(0.99).toFixed(1)}  worst ${q(1).toFixed(1)}  late ${late}  long ${JSON.stringify(m.long)}  ${JSON.stringify(states)}`);
};
await say('at rest', async () => {}, 3000);
const tab = (n) => page.locator('#page [role=tab]').nth(n);
for (let round = 0; round < 3; round++) for (const n of [1, 2, 3, 0]) await say(`pool ${n + 1} round ${round + 1}`, () => tab(n).click(), 1300);
for (let round = 0; round < 3; round++) for (const k of [2, 3, 1]) await say(`game ${k} round ${round + 1}`, () => page.keyboard.press(`Control+${k}`), 2000);
await say('pointer moves', async () => { for (let i = 0; i < 120; i++) await page.mouse.move(300 + i * 12, 300 + (i % 40) * 10); }, 300);
const cdp = await c.newCDPSession(page), { windowId } = await cdp.send('Browser.getWindowForTarget');
await cdp.send('Browser.setWindowBounds', { windowId, bounds: { windowState: 'normal' } }).catch(() => {});
await say('window smaller', async () => { for (let i = 0; i <= 60; i++) { await cdp.send('Browser.setWindowBounds', { windowId, bounds: { width: 1900 - i * 15, height: 1040 - i * 7 } }); await page.waitForTimeout(12); } }, 500);
await say('window larger', async () => { for (let i = 60; i >= 0; i--) { await cdp.send('Browser.setWindowBounds', { windowId, bounds: { width: 1900 - i * 15, height: 1040 - i * 7 } }); await page.waitForTimeout(12); } }, 500);
console.log('dropped', total.dropped, 'late', total.late);
await b.close();
