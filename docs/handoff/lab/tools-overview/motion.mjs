// node motion.mjs [query] [game]   the running page in a real window at full speed: frame times, long tasks, shifts, slow events
import { launch } from './lib.mjs';
const [query = '', first = 'genshin'] = process.argv.slice(2);
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
const c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.addInitScript((g) => { if (!localStorage['wishtory.game']) localStorage['wishtory.game'] = g; }, first);
await page.addInitScript(() => {
  const w = window.__m = { frames: [], long: [], shift: [], events: [], on: false };
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (w.on) w.long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask' });
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (w.on) w.shift.push([Math.round(e.startTime), +e.value.toFixed(4), e.hadRecentInput, e.sources.slice(0, 3).map((s) => (s.node?.className || s.node?.nodeName || '?').toString().slice(0, 30)).join('/')]); }).observe({ type: 'layout-shift' });
  new PerformanceObserver((l) => { for (const e of l.getEntries()) if (w.on && e.duration > 60 && !/pointer|mouse/.test(e.name)) w.events.push([e.name, Math.round(e.duration)]); }).observe({ type: 'event', durationThreshold: 40 });
  let last = 0; const tick = (t) => { if (w.on && last) w.frames.push(t - last); last = t; requestAnimationFrame(tick); }; requestAnimationFrame(tick);
});
await page.goto('http://127.0.0.1:1483/' + query); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(6000);
const size = await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio]);
const say = async (name, run, ms) => {
  await page.evaluate(() => Object.assign(window.__m, { frames: [], long: [], shift: [], events: [], on: true }));
  await run(); await page.waitForTimeout(ms);
  const m = await page.evaluate(() => { window.__m.on = false; return window.__m; }), f = m.frames.sort((a, b) => a - b), q = (p) => f[Math.min(f.length - 1, Math.floor(p * f.length))]?.toFixed(1);
  const mid = +q(0.5);
  console.log(`${name.padEnd(26)} n ${String(f.length).padStart(4)}  median ${q(0.5)}  95% ${q(0.95)}  99% ${q(0.99)}  worst ${q(1)}  late ${f.filter((x) => x > mid * 1.7).length}  long ${JSON.stringify(m.long)}  shifts ${m.shift.filter((s) => s[1] > 0.02).length}  slow ${JSON.stringify(m.events)}`);
};
console.log(size.join('x'), query);
await say('at rest', async () => {}, 4000);
const tab = (n) => page.locator('#page [role=tab]').nth(n);
for (let round = 0; round < 3; round++) for (const n of [1, 2, 3, 0]) await say(`pool ${n + 1} round ${round + 1}`, () => tab(n).click(), 1300);
for (let round = 0; round < 3; round++) for (const k of [2, 3, 1]) await say(`game ${k} round ${round + 1}`, () => page.keyboard.press(`Control+${k}`), 2000);
await say('pointer moves', async () => { for (let i = 0; i < 120; i++) await page.mouse.move(300 + i * 12, 300 + (i % 40) * 10); }, 300);
const cdp = await c.newCDPSession(page), { windowId } = await cdp.send('Browser.getWindowForTarget');
await cdp.send('Browser.setWindowBounds', { windowId, bounds: { windowState: 'normal' } }).catch(() => {});
await say('window dragged smaller', async () => { for (let i = 0; i <= 60; i++) { await cdp.send('Browser.setWindowBounds', { windowId, bounds: { width: 1900 - i * 15, height: 1040 - i * 7 } }); await page.waitForTimeout(12); } }, 500);
await say('window dragged larger', async () => { for (let i = 60; i >= 0; i--) { await cdp.send('Browser.setWindowBounds', { windowId, bounds: { width: 1900 - i * 15, height: 1040 - i * 7 } }); await page.waitForTimeout(12); } }, 500);
await b.close();
