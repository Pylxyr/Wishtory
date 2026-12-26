// Scratch: opens windows with real pictures. Not in the repository.
import { chromium } from 'playwright';
export const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
export const URL0 = 'http://127.0.0.1:1483';
const cache = new Map();
/** Pictures come from the two hosts the app uses, once per run. */
export async function realArt(context) {
  await context.route(/enka\.network|githubusercontent/, async (route) => {
    const url = route.request().url();
    if (!cache.has(url)) cache.set(url, (async () => { const r = await fetch(url); return { status: r.status, type: r.headers.get('content-type'), body: Buffer.from(await r.arrayBuffer()) }; })().catch(() => null));
    const got = await cache.get(url);
    if (!got) return route.abort().catch(() => {});
    await route.fulfill({ status: got.status, contentType: got.type ?? 'image/png', body: got.body, headers: { 'access-control-allow-origin': '*' } }).catch(() => {});
  });
}
export const launch = (o = {}) => chromium.launch({ executablePath: EDGE, ...o });
export async function open(browser, { width = 1920, height = 1080, query = '', prefs = {}, store = {}, scheme = 'dark', still = false, art = true, dpr = 1, init, viewport } = {}) {
  const context = await browser.newContext({ viewport: viewport === null ? null : { width, height }, ...(viewport === null ? {} : { deviceScaleFactor: dpr }), colorScheme: scheme, reducedMotion: still ? 'reduce' : 'no-preference' });
  if (art) await realArt(context); else await context.route(/enka\.network|githubusercontent/, (r) => r.abort());
  const page = await context.newPage(), errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && !/Failed to load resource|ERR_/.test(m.text()) && errors.push(m.text()));
  await page.addInitScript((entries) => { if (sessionStorage.seeded) return; sessionStorage.seeded = 1; for (const [k, v] of entries) localStorage.setItem(k, v); }, Object.entries({ 'wishtory.prefs.v1': JSON.stringify(prefs), ...store }));
  if (init) await page.addInitScript(init);
  await page.goto(`${URL0}/${query}`, { timeout: 90000 });
  await page.locator('#page[aria-busy=false]').waitFor({ timeout: 90000 });
  return { context, page, errors };
}
export const settle = async (page, ms = 1200) => {
  await page.waitForFunction(() => [...document.images].every((i) => i.complete), null, { timeout: 20000 }).catch(() => {});
  await page.waitForTimeout(ms);
};
export const pool = async (items, n, run) => { const q = [...items]; await Promise.all(Array.from({ length: n }, async () => { while (q.length) await run(q.shift()); })); };
