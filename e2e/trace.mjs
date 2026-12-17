// Records 5 seconds of each game's Overview after it has loaded and reports every long task (50 ms or more) and the
// frame rate. Usage: node e2e/trace.mjs [label]   -> prints a table and writes e2e/out/trace-<label>.json
// Run it before and after a change to the look of the window, with the same label scheme (before / after).
import { mkdirSync, writeFileSync } from 'node:fs';
import { openBrowser, sleep, startApp } from './harness.mjs';

const label = process.argv[2] ?? 'run';
const GAMES = [['genshin', 'Genshin'], ['star_rail', 'Star Rail'], ['zenless', 'Zenless Zone Zero']];
const app = await startApp();
const out = {};
try {
  const { browser, page } = await openBrowser({ width: 1360, height: 900 });
  await page.addInitScript(() => {
    window.__long = [];
    new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__long.push({ at: Math.round(e.startTime), ms: Math.round(e.duration) }); }).observe({ type: 'longtask', buffered: true });
  });
  await page.goto(app.url); await page.waitForSelector('.shell'); await sleep(2500);
  for (const [id, name] of GAMES) {
    await page.getByRole('button', { name: new RegExp(name) }).first().click();
    await page.getByRole('tab', { name: 'Overview' }).click();
    await sleep(2500); // the enter animation and the first count-up are over
    const r = await page.evaluate(() => new Promise((done) => {
      window.__long.length = 0;
      const t0 = performance.now(); let frames = 0; let worst = 0; let last = t0;
      const tick = (t) => { frames++; worst = Math.max(worst, t - last); last = t; if (t - t0 < 5000) requestAnimationFrame(tick); else done({ fps: Math.round((frames * 1000) / (t - t0)), worstFrameMs: Math.round(worst), long: window.__long.slice() }); };
      requestAnimationFrame(tick);
    }));
    out[id] = r;
  }
  await browser.close();
} finally {
  app.stop();
}
mkdirSync('e2e/out', { recursive: true });
writeFileSync(`e2e/out/trace-${label}.json`, JSON.stringify(out, null, 2));
let bad = 0;
for (const [id, r] of Object.entries(out)) {
  const over = r.long.filter((l) => l.ms > 50).length;
  bad += over;
  console.log(`${id.padEnd(10)} ${String(r.fps).padStart(3)} fps  worst frame ${String(r.worstFrameMs).padStart(3)} ms  long tasks over 50 ms: ${over}${r.long.length ? ` (${r.long.map((l) => l.ms + 'ms').join(', ')})` : ''}`);
}
console.log(bad ? `\n${bad} long task(s) over 50 ms in the 5 s windows` : '\nNo long task over 50 ms in any 5 s window');
process.exit(bad ? 1 : 0);
