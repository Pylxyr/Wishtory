// How smooth History is with 50,000 pulls: every interval between two frames while nothing happens, while the list scrolls in
// three ways and while somebody types, and how long a letter takes to its frame. First build the browser mock:
//   VITE_MOCK=1 npm run build -- --outDir e2e/out/history/mock
// Run it alone: it opens a visible window for about half a minute, because a hidden one has a clock of its own. Move nothing.
// Frames that are missed while nothing happens are the PC's, so compare. `all` as a word lists every rank in place of the usual choice.
import { chromium } from 'playwright';
import { preview } from 'vite';
import { openWindow, sleep } from './harness.mjs';

const port = Number(process.env.E2E_PORT || 1484), ranks = process.argv.includes('all') ? 'all' : 'four';
const server = await preview({ build: { outDir: 'e2e/out/history/mock' }, preview: { port, strictPort: true, host: '127.0.0.1' }, logLevel: 'error' });
const browser = await chromium.launch({ executablePath: process.env.PW_CHROMIUM, headless: false });
try {
  const { page, errors } = await openWindow(browser, { width: 1440, height: 900, pictures: true, prefs: { historyRank: ranks }, store: { 'wishtory.page': 'history' } });
  await page.goto(`http://127.0.0.1:${port}/?pulls=50000`);
  await page.bringToFront();
  const list = page.getByRole('list', { name: 'Pulls' });
  await list.waitFor();
  await page.evaluate(() => {
    const box = document.querySelector('.list [role=list]'), rows = box.querySelector('.window'), status = document.querySelector('.history [role=status]');
    /** While it runs, one entry for every frame: when it began and was read, whether rows filled the whole list then, and what the count said. */
    window.frames = null;
    const each = (now) => {
      if (window.frames) {
        const here = box.getBoundingClientRect(), there = rows.getBoundingClientRect();
        window.frames.push({ now, read: performance.now(), bare: there.top > here.top + 40 || (there.bottom < here.bottom - 2 && box.scrollTop + box.clientHeight < box.scrollHeight - 2), count: status.textContent });
        if (window.step) box.scrollTop += window.step;
      }
      requestAnimationFrame(each);
    };
    requestAnimationFrame(each);
    window.keys = [];
    addEventListener('keydown', (e) => { window.keys.push(e.timeStamp); }, true);
    window.tasks = [];
    new PerformanceObserver((all) => window.tasks.push(...all.getEntries().map((e) => Math.round(e.duration)))).observe({ type: 'longtask' });
  });
  await page.evaluate(() => document.fonts.ready);
  await sleep(2500);

  const record = async (act) => {
    await page.evaluate(() => { window.frames = []; });
    await act();
    return page.evaluate(() => { const frames = window.frames; window.frames = null; return frames; });
  };
  const told = (name, frames, rate) => {
    const between = frames.slice(1).map((f, i) => f.now - frames[i].now).sort((a, b) => a - b), frame = rate ?? between[between.length >> 1];
    const missed = between.reduce((sum, ms) => sum + Math.max(0, Math.round(ms / frame) - 1), 0);
    console.log(`${name.padEnd(34)} ${String(between.length).padStart(5)} frames, ${missed} missed, slowest ${between.slice(-3).reverse().map((ms) => ms.toFixed(1)).join(', ')} ms, without rows ${frames.filter((f) => f.bare).length}`);
    return frame;
  };

  const still = () => sleep(3000);
  const frame = told('nothing happens', await record(still));
  console.log(`one frame: ${frame.toFixed(2)} ms, ${(1000 / frame).toFixed(0)} Hz`);
  const at = await list.boundingBox(), x = at.x + at.width / 2, y = at.y + at.height / 2;
  const top = () => list.evaluate((box) => { box.scrollTop = 0; });
  told('12 px a frame', await record(async () => {
    await page.evaluate(() => { window.step = 12; });
    await sleep(3000);
    await page.evaluate(() => { window.step = 0; });
  }), frame);
  // A browser that is new to this PC makes its drawing programs the first time something new is drawn, on the graphics card and
  // once for good. So each is done twice: the first time says what a new installation shows, the second what every other day does.
  const wheel = async () => {
    await page.mouse.move(x, y);
    for (let i = 0; i < 90; i++) { await page.mouse.wheel(0, i % 30 < 20 ? 300 : -300); await sleep(25); }
    await sleep(300);
  };
  const bar = async () => {
    const right = at.x + at.width - 6, first = at.y + 26, far = at.height - 60;
    await page.mouse.move(right, first);
    await page.mouse.down();
    for (let i = 0; i <= 240; i++) { await page.mouse.move(right, first + far * Math.sin((i / 240) * Math.PI)); await sleep(6); }
    await page.mouse.up();
  };
  for (const time of ['first time', 'again']) for (const [name, act] of [['the wheel, fast', wheel], ['the bar, down and up', bar]]) {
    await top();
    await sleep(300);
    told(`${name}, ${time}`, await record(act), frame);
  }
  console.log(`the bar went to ${await page.evaluate(() => Math.round(document.querySelector('.list [role=list]').scrollTop))} px`);
  await top();
  await sleep(300);
  told('nothing happens', await record(still), frame);

  await page.keyboard.press('Control+f');
  await sleep(300);
  await page.evaluate(() => { window.keys = []; });
  const typed = ['a', 'r', 't', 'Backspace', 'Backspace', 'Backspace', 'm', 'o', 'n', 'a', ' ', 'q'];
  const frames = await record(async () => { await sleep(100); for (const key of typed) { await page.keyboard.press(key); await sleep(130); } });
  told('typing', frames, frame);
  const keys = await page.evaluate(() => window.keys);
  for (const [i, pressed] of keys.entries()) {
    const after = frames.filter((f) => f.read >= pressed && f.read < (keys[i + 1] ?? Infinity)), before = frames[frames.indexOf(after[0]) - 1];
    const at = after.findIndex((f) => f.count !== before.count), slowest = Math.max(...after.slice(0, 12).map((f, k) => f.now - (after[k - 1] ?? before).now));
    console.log(`  ${typed[i].padEnd(9)} ${at < 0 ? 'changes nothing' : `${(after[at].read - pressed).toFixed(1).padStart(5)} ms to its frame, number ${at + 1}`}, slowest interval ${slowest.toFixed(1)} ms   ${after.at(-1).count}`);
  }
  console.log('tasks over 50 ms', JSON.stringify(await page.evaluate(() => window.tasks)), 'errors', JSON.stringify(errors));
  await page.screenshot({ path: 'e2e/out/history/visible.png' });
} finally {
  await browser.close();
  await server.close();
}
