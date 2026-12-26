// node first.mjs <variants, comma> [starts] [click|key]   only the first change to each other game after a cold start, in a kept profile: the longest wait
// between two frames within 350 ms, and how long until the new page is drawn. Variants are done to the page while it rests, before the change.
import { EDGE } from './lib.mjs'; import { chromium } from 'playwright'; import { rmSync } from 'node:fs';
const [variants = 'plain,fonts', starts = '6', how = 'click', size = '1920,1080'] = process.argv.slice(2), dir = 'e2e/out/profile-first'; rmSync(dir, { recursive: true, force: true });
const NAMES = { star_rail: 'Honkai: Star Rail', zenless: 'Zenless Zone Zero' }, KEYS = { star_rail: 2, zenless: 3 }, all = {};
for (let s = 0; s <= +starts; s++) for (const v of variants.split(',')) {
  const c = await chromium.launchPersistentContext(dir, { executablePath: EDGE, headless: false, viewport: null, args: [`--window-size=${size}`, '--window-position=0,0'] }), page = c.pages()[0] ?? await c.newPage();
  await page.addInitScript(() => { localStorage['wishtory.game'] = 'genshin'; const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on) w.frames.push([last - w.on, now - last]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
  await c.route(/assets\/mock-/, async (route) => { const r = await route.fetch(), body = await r.text(), name = body.match(/export ?\{ ?([\w$]+)( as invoke)?/)[1]; await route.fulfill({ response: r, body: body + '\n;window.__invoke = ' + name + ';' }); });
  await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor();
  await page.evaluate(async () => { for (const { game, uid } of await window.__invoke('list_accounts', {})) await window.__invoke('get_pity', { game, uid }); });
  await page.addStyleTag({ content: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; }' });
  if (v.includes('fonts')) await page.evaluate(async () => { await Promise.all([...document.fonts].map((f) => f.load().catch(() => {}))); });
  if (v.includes('shaped')) await page.evaluate(async () => { const box = document.createElement('div'); box.style.cssText = 'position:fixed;left:0;top:0;width:900px;opacity:0;pointer-events:none;contain:strict;height:900px'; box.innerHTML = [['Philosopher', 700], ['Josefin Sans Variable', 500], ['Dela Gothic One', 400]].flatMap(([f, w]) => [14, 16, 20, 24, 32, 48, 90].map((px) => `<p style="margin:0;font:${w} ${px}px '${f}'">The quick brown fox 0123456789 ÄÖÜ, It’s Mz & Ruan Mei</p>`)).join(''); document.body.append(box); box.offsetHeight; await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 50))); box.remove(); });
  await page.waitForTimeout(4000);
  if (v.includes('pools')) for (const n of [1, 2, 3, 0]) { await page.locator('#page [role=tab]').nth(n).click(); await page.waitForTimeout(1300); }
  for (const g of ['star_rail', 'zenless']) {
    await page.evaluate(() => { window.__m.frames = []; window.__m.on = performance.now(); });
    if (v.includes('blur')) await page.evaluate(() => { document.activeElement?.blur(); document.body.offsetHeight; });
    if (v.includes('mouse')) await page.getByRole('button', { name: NAMES[g], exact: true }).first().click(); else if (how === 'key' || v.includes('key')) await page.keyboard.press(`Control+${KEYS[g]}`); else await page.evaluate((name) => [...document.querySelectorAll('button')].find((e) => (e.ariaLabel ?? e.textContent).trim() === name || e.title === name).click(), NAMES[g]);
    await page.waitForTimeout(1800);
    const f = await page.evaluate(() => { window.__m.on = 0; return window.__m.frames; });
    if (s > 0) (all[`${v} ${g}`] ??= []).push(Math.max(...f.filter(([at]) => at < 350).map(([, ms]) => ms)));
  }
  await c.close(); await new Promise((r) => setTimeout(r, 800));
}
for (const [k, l] of Object.entries(all).sort()) console.log(k.padEnd(28), 'longest wait of each start:', l.map((x) => x.toFixed(0).padStart(3)).join(' '), '  middle', l.sort((a, b) => a - b)[l.length >> 1].toFixed(0));
