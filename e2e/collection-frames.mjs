// How smooth Collection is with 50,000 pulls: every interval between two frames while nothing happens, while an arrow key is held
// down through the whole wall and while somebody steps along it, and how long the wrong picture or none stands on the stage. First:
//   VITE_MOCK=1 npm run build -- --outDir e2e/out/collection/mock
// Run it alone: it opens a visible window for about a minute, because a hidden one has a clock of its own. Move nothing.
// Frames that are missed while nothing happens are the PC's, so compare. A game as a word (genshin, star_rail, zenless) opens that one.
import { chromium } from 'playwright';
import { preview } from 'vite';
import { openWindow, sleep } from './harness.mjs';

const port = Number(process.env.E2E_PORT || 1484), game = process.argv[2] ?? 'genshin';
const server = await preview({ build: { outDir: 'e2e/out/collection/mock' }, preview: { port, strictPort: true, host: '127.0.0.1' }, logLevel: 'error' });
const browser = await chromium.launch({ executablePath: process.env.PW_CHROMIUM, headless: false });
try {
  const { page, errors } = await openWindow(browser, { width: 1440, height: 900, pictures: true, store: { 'wishtory.page': 'collection', 'wishtory.game': game } });
  // Before the page, so that its first build is seen as well.
  await page.addInitScript(() => {
    window.tasks = [];
    new PerformanceObserver((all) => window.tasks.push(...all.getEntries().map((e) => Math.round(e.duration)))).observe({ type: 'longtask', buffered: true });
  });
  await page.goto(`http://127.0.0.1:${port}/?pulls=50000`);
  await page.bringToFront();
  await page.locator('[role=option]').first().waitFor();
  await page.evaluate(() => {
    /** While it runs, one entry for every frame: when it began, who is chosen, and which picture stands on the stage. */
    window.frames = null;
    const each = (now) => {
      if (window.frames) {
        const img = document.querySelector('.figure .visible img'), who = document.querySelector('.words h2').textContent;
        const copy = document.querySelector('.figure .visible canvas') && `a copy for ${who}`; // drawn together with the name
        window.frames.push({ now, who, picture: copy || (img?.complete && img.naturalWidth ? img.src : null) });
      }
      requestAnimationFrame(each);
    };
    requestAnimationFrame(each);
  });
  await page.evaluate(() => document.fonts.ready);
  await sleep(2500);
  console.log(`${game}: ${await page.locator('[role=option]').count()} faces; tasks over 50 ms while it opened`, JSON.stringify(await page.evaluate(() => window.tasks.splice(0))));

  const record = async (act) => {
    await page.evaluate(() => { window.frames = []; });
    await act();
    return page.evaluate(() => { const frames = window.frames; window.frames = null; return frames; });
  };
  const told = (name, frames, rate) => {
    const between = frames.slice(1).map((f, i) => f.now - frames[i].now).sort((a, b) => a - b), frame = rate ?? between[between.length >> 1];
    const missed = between.reduce((sum, ms) => sum + Math.max(0, Math.round(ms / frame) - 1), 0);
    // From the frame that says another name to the one that shows another picture.
    let steps = 0, since = null, before = frames[0].picture;
    const waits = [];
    for (const [i, f] of frames.entries()) {
      if (i && f.who !== frames[i - 1].who) { steps++; before = since === null ? frames[i - 1].picture : before; since ??= f.now; }
      if (since !== null && f.picture && f.picture !== before) { waits.push(f.now - since); since = null; }
    }
    waits.sort((a, b) => b - a);
    console.log(`${name.padEnd(30)} ${String(between.length).padStart(4)} frames, ${missed} missed, slowest ${between.slice(-3).reverse().map((ms) => ms.toFixed(1)).join(', ')} ms`
      + (steps ? `; ${steps} steps, the last one's picture longest for ${waits.slice(0, 3).map((ms) => ms.toFixed(0)).join(', ')} ms, no picture in ${frames.filter((f) => !f.picture).length} frames` : ''));
    return frame;
  };

  const frame = told('nothing happens', await record(() => sleep(3000)));
  console.log(`one frame: ${frame.toFixed(2)} ms, ${(1000 / frame).toFixed(0)} Hz`);
  /** As Windows repeats a key that is held down. */
  const hold = (key, times) => async () => {
    for (let i = 0; i < times; i++) { await page.keyboard.down(key); await sleep(i ? 30 : 250); }
    await page.keyboard.up(key);
    await sleep(600);
  };
  const step = (key, times) => async () => { for (let i = 0; i < times; i++) { await page.keyboard.press(key); await sleep(260); } };
  const faces = await page.locator('[role=option]').count();
  await page.locator('[role=option][aria-selected=true]').focus();
  for (const time of ['first time', 'again']) {
    told(`right, held, ${time}`, await record(hold('ArrowRight', faces)), frame);
    told(`up, held, ${time}`, await record(hold('ArrowUp', 40)), frame);
    await page.keyboard.press('Home');
    await sleep(600);
    told(`step by step, ${time}`, await record(step('ArrowRight', 12)), frame);
    await page.keyboard.press('Home');
    await sleep(600);
  }
  told('nothing happens', await record(() => sleep(2000)), frame);
  console.log('tasks over 50 ms', JSON.stringify(await page.evaluate(() => window.tasks)), 'errors', JSON.stringify(errors));
} finally {
  await browser.close();
  await server.close();
}
