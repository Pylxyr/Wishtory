// Drives the REAL built app (the Tauri window, its Rust backend and the account's own data), not the mock.
// It starts target/debug/wishtory.exe (or the path in WISHTORY_EXE) with WebView2's remote debugging on, attaches
// Playwright to it over CDP, and saves a screenshot and a layout report per game and window size to e2e/out/real/.
// The screenshots show the account's real pulls and UIDs, so e2e/out/ stays out of git: never publish them.
//
// Build first:  npx tauri build --debug --no-bundle
// Usage:        node e2e/real.mjs            (read-only: it never presses Refresh)
import { spawn, execFileSync } from 'node:child_process';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const root = fileURLToPath(new URL('..', import.meta.url));
const out = fileURLToPath(new URL('./out/real/', import.meta.url));
const exe = process.env.WISHTORY_EXE || `${root}target/debug/wishtory.exe`;
const PORT = Number(process.env.E2E_CDP_PORT || 9333);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// Every image decoded (or failed) and the page quiet for a moment, so a shot never shows art half-loaded.
const settle = async (page) => {
  await page.waitForFunction(() => [...document.images].every((i) => i.complete), null, { timeout: 15000 }).catch(() => {});
  await sleep(700);
};
const GAMES = [['genshin', 'Genshin'], ['star_rail', 'Star Rail'], ['zenless', 'Zenless Zone Zero']];
const SIZES = [[2560, 1380, '1440p'], [1920, 1000, '1080p'], [1360, 860, 'default'], [1024, 680, 'small laptop'],
  [1080, 1840, 'portrait 1080p'], [1440, 2480, 'portrait 1440p']];
await mkdir(out, { recursive: true });

// Text that does not fit: anything inside a pool card that reaches past the card's own edge, and titles by line count.
const layout = () => {
  const bad = [];
  const i2 = (c) => [...document.querySelectorAll('.pool')].indexOf(c) + 1;
  if (document.documentElement.scrollWidth > innerWidth + 1) bad.push('page scrolls sideways');
  const heights = [];
  for (const [i, card] of [...document.querySelectorAll('.pool')].entries()) {
    const c = card.getBoundingClientRect();
    heights.push(Math.round(c.height));
    for (const el of card.querySelectorAll('*')) {
      if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
      const r = el.getBoundingClientRect();
      if (r.width && (r.right > c.right - 8 || r.bottom > c.bottom + 1)) bad.push(`card ${i + 1}: "${el.textContent.trim().slice(0, 28)}" reaches the card edge`);
      if (el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).overflow !== 'visible') bad.push(`card ${i + 1}: "${el.textContent.trim().slice(0, 28)}" is cut off`);
    }
  }
  // Contrast, measured (WCAG ratio of the text colour over what is really behind it): 4.5 for text, 3 for large text.
  const cv = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const rgba = (css) => { cv.clearRect(0, 0, 1, 1); cv.fillStyle = '#000'; cv.fillStyle = css; cv.fillRect(0, 0, 1, 1); const d = cv.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const over = (top, under) => { const a = top[3] + under[3] * (1 - top[3]); return a ? [0, 1, 2].map((i) => (top[i] * top[3] + under[i] * under[3] * (1 - top[3])) / a).concat(a) : [0, 0, 0, 0]; };
  const lum = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
  const backdrop = (el) => {
    const layers = [];
    for (let n = el; n; n = n.parentElement) { for (const p of ['::before', null]) { const c = rgba(getComputedStyle(n, p).backgroundColor); if (c[3] > 0 && (p === null || getComputedStyle(n, p).content !== 'none')) layers.push(c); } }
    return layers.reduceRight((under, top) => over(top, under), [255, 255, 255, 1]);
  };
  for (const [i, card] of [...document.querySelectorAll('.pool')].entries()) {
    for (const el of card.querySelectorAll('*')) {
      if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
      const cs = getComputedStyle(el); let op = 1; for (let n = el; n && n !== card.parentElement; n = n.parentElement) op *= Number(getComputedStyle(n).opacity);
      const bg = backdrop(el); const fg0 = rgba(cs.color); const fg = over([fg0[0], fg0[1], fg0[2], fg0[3] * op], bg);
      const [L1, L2] = [lum(fg), lum(bg)].sort((x, y) => y - x); const ratio = (L1 + 0.05) / (L2 + 0.05);
      const px = parseFloat(cs.fontSize); const large = px >= 24 || (px >= 18.66 && Number(cs.fontWeight) >= 700);
      if (px < 12) bad.push(`card ${i + 1}: "${el.textContent.trim().slice(0, 24)}" is ${px}px, under the 12px floor`);
      if (ratio < (large ? 3 : 4.5)) bad.push(`card ${i + 1}: contrast ${ratio.toFixed(2)}:1 on "${el.textContent.trim().slice(0, 24)}" (${px}px, needs ${large ? 3 : 4.5})`);
    }
    // A tile squeezed into a sliver means the grid broke, even if nothing overflows; and every art tile should hold a picture.
    for (const tile of card.querySelectorAll('.tile')) { const w = tile.getBoundingClientRect().width; if (w < 96) bad.push(`card ${i2(card)}: a tile is only ${Math.round(w)}px wide`); }
  }
  const rows = [...document.querySelectorAll('.pools')].map((g) => {
    // Only cards sharing a row must match; a card on its own row is allowed its own height.
    const rows = new Map();
    for (const w of g.querySelectorAll('.poolwrap')) { const r = w.getBoundingClientRect(); rows.set(Math.round(r.top), [...(rows.get(Math.round(r.top)) ?? []), Math.round(r.height)]); }
    const odd = [...rows.values()].find((hs) => hs.length > 1 && new Set(hs).size > 1);
    return odd ? `unequal card heights in one row ${odd.join('/')}` : null;
  }).filter(Boolean);
  return { bad: [...bad, ...rows], cards: heights.length };
};

const userData = await mkdtemp(`${tmpdir()}/wishtory-e2e-`);
const child = spawn(exe, [], {
  env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`, WEBVIEW2_USER_DATA_FOLDER: userData },
  stdio: 'ignore'
});
let failed = false;
try {
  let up = false;
  for (let i = 0; i < 60 && !up; i++) {
    try { up = (await fetch(`http://127.0.0.1:${PORT}/json/version`)).ok; } catch { await sleep(500); }
  }
  if (!up) throw new Error('The app window never opened its debug port (is the exe built? is another copy using the port?)');
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
  const page = browser.contexts()[0].pages()[0];
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.waitForSelector('.pagebar', { timeout: 30000 });
  await sleep(9000); // the quiet catalog check at start and the art both come over the network
  await page.evaluate(() => document.documentElement.setAttribute('data-motion', 'off'));

  for (const [w, h, name] of SIZES) {
    await page.setViewportSize({ width: w, height: h });
    for (const scheme of ['light', 'dark']) {
      await page.emulateMedia({ colorScheme: scheme });
      for (const [id, label] of GAMES) {
        const tag = `${id}-${w}x${h}-${scheme}`;
        await page.getByRole('button', { name: new RegExp(label) }).first().click();
        await page.getByRole('tab', { name: 'Overview' }).click(); await settle(page);
        await page.screenshot({ path: `${out}${tag}-overview.png` });
        const lo = await page.evaluate(layout);
        console.log(`${lo.bad.length ? 'BAD' : 'ok '} ${tag} overview (${name}, ${lo.cards} cards)${lo.bad.length ? '\n   ' + lo.bad.join('\n   ') : ''}`);
        if (lo.bad.length) failed = true;
        if (w === 2560 || w === 1024 || w === 1080) {
          await page.getByRole('tab', { name: 'History' }).click(); await settle(page);
          await page.screenshot({ path: `${out}${tag}-history.png` });
        }
      }
    }
  }
  if (errors.length) { failed = true; console.log('Page errors:\n  ' + errors.join('\n  ')); }
  await browser.close();
} finally {
  // Only the copy this script started: its own pid and the windows it spawned.
  try { execFileSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore' }); } catch { /* already gone */ }
}
console.log(failed ? 'Problems found.' : 'All real-app layouts are clean.');
process.exit(failed ? 1 : 0);
