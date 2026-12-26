// node busy.mjs <label> [WxH] [changes] [ms of rest]   without a tracer: how long the main thread is busy from the click until the first picture after it is
// handed over, and how long in each frame after that (the dial runs, the pictures melt). Middle, 95 % and worst, in ms.
import { launch } from './lib.mjs';
const [label, size = '1920x1080', times = '60', rest = '900'] = process.argv.slice(2);
const b = await launch({ headless: false, args: [`--window-size=${size.replace('x', ',')}`, '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.addInitScript(() => {
  // The time in which scripts, styles, layout and paint run in a frame: from the first callback of the frame to a message sent in it, which is taken when it has been handed over.
  const w = window.__busy = { on: false, frames: [], change: 0 }, port = new MessageChannel(); let from = 0, clicked = 0;
  port.port1.onmessage = () => { const now = performance.now(); if (!w.on) return; if (clicked) { w.change = now - from + w.click; clicked = 0; } else w.frames.push(now - from); };
  const tick = () => { from = performance.now(); port.port2.postMessage(0); requestAnimationFrame(tick); }; requestAnimationFrame(tick);
  window.__go = (id) => { w.on = true; w.frames = []; const t = performance.now(); document.getElementById(id).click(); return Promise.resolve().then(() => new Promise((r) => { const p = new MessageChannel(); p.port1.onmessage = r; p.port2.postMessage(0); })).then(() => { w.click = performance.now() - t; clicked = 1; }); };
});
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const change = [], frames = [], by = {};
for (let i = 0; i < +times + 8; i++) { await page.evaluate((id) => window.__go(id), 'pool-stage-tab-' + ['weapon', 'standard', 'chronicled', 'character'][i % 4]); await page.waitForTimeout(+rest); const got = await page.evaluate(() => { const { change, frames } = window.__busy; window.__busy.on = false; return { change, frames: frames.slice(0, 22) }; }); if (i >= 8) { change.push(got.change); (by[['weapon', 'standard', 'chronicled', 'character'][i % 4]] ??= []).push(got.change); frames.push(...got.frames); } }
await b.close(); const at = (l, q) => [...l].sort((x, y) => x - y)[Math.min(l.length - 1, Math.floor(q * l.length))].toFixed(1);
console.log(`${label.padEnd(8)} ${size}  change: ${at(change, 0.5)} / ${at(change, 0.95)} / ${at(change, 1)}   each frame after it: ${at(frames, 0.5)} / ${at(frames, 0.95)} / ${at(frames, 1)}   over 6.9 ms: ${frames.filter((x) => x > 6.9).length} of ${frames.length}`);
if (process.env.EACH) for (const [k, l] of Object.entries(by)) console.log('   ', k.padEnd(11), l.map((x) => x.toFixed(1)).join(' '));
