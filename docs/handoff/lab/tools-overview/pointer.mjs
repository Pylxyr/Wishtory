// node pointer.mjs [WxH] [game]   a real mouse changes its mind: every frame the strength of each picture and emblem where it stands (with those that leave),
// how much of each place is covered, and the ticks of the dial. Says the largest step down and up of a picture in one frame, and what is there at the end.
import { launch, open, settle } from './lib.mjs';
const [size = '1440x900', game = 'genshin', still = ''] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch({ args: ['--ignore-gpu-blocklist'] }), { page } = await open(b, { width, height, game, ...(still ? { still: true } : {}) }); await settle(page, 3000);
const NAMES = { genshin: 'Genshin Impact', star_rail: 'Honkai: Star Rail', zenless: 'Zenless Zone Zero' };
const at = async (what) => { const it = what.startsWith('@') ? page.getByRole('button', { name: NAMES[what.slice(1)], exact: true }).first() : what === 'beside' ? page.locator('.stages section').getByRole('button').first() : page.locator(`#pool-stage-tab-${what}`); const { x, y, width: w, height: h } = await it.boundingBox(); return [x + w / 2, y + h / 2]; };
const pools = await page.locator('#page [role=tab]').evaluateAll((all) => all.map((t) => t.id.replace('pool-stage-tab-', '')));
for (const p of pools.slice(0, 4)) { await page.mouse.click(...await at(p)); await page.waitForTimeout(900); }
await page.evaluate(() => {
  addEventListener('pointerdown', () => window.rec?.clicks.push(Math.round(performance.now() - window.rec.from)), true);
  window.start = () => { const rec = window.rec = { frames: [], clicks: [], from: performance.now(), on: true }; const look = () => {
    const f = { t: performance.now() - rec.from, pics: [], places: [], dial: 0 };
    for (const one of document.querySelectorAll('.stages :is(.picture, .emblem)')) { const s = getComputedStyle(one); let o = s.visibility === 'hidden' ? 0 : +s.opacity; for (let e = one.parentElement; e && !e.matches('.stages'); e = e.parentElement) o *= +getComputedStyle(e).opacity; if (o < 0.005) continue; const r = one.closest('.art').getBoundingClientRect(); f.pics.push([one.querySelector('img')?.src.split('/').at(-1) ?? 'emblem', r.x + r.width / 2, r.y + r.height / 2, o]); }
    for (const art of document.querySelectorAll('#pool-stage .art')) { const r = art.getBoundingClientRect(); f.places.push([r.x, r.right]); }
    f.dial = [...document.querySelectorAll('#pool-stage .dial[role=img] path.lit')].reduce((n, p) => n + (p.getAttribute('d')?.match(/M/g)?.length ?? 0), 0);
    rec.frames.push(f); if (rec.on) requestAnimationFrame(look); }; requestAnimationFrame(look); };
});
const run = async (name, steps) => {
  const spots = []; for (const [, what] of steps) spots.push(await at(what).catch(() => null)); if (spots.includes(null)) return console.log(name, 'has no such place here');
  await page.mouse.move(...spots[0]); await page.waitForTimeout(700); await page.evaluate(() => window.start()); const t0 = Date.now();
  for (const [i, [ms]] of steps.entries()) { await new Promise((r) => setTimeout(r, Math.max(0, ms - (Date.now() - t0)))); await page.mouse.click(...spots[i]); }
  await page.waitForTimeout(900); const { frames, clicks } = await page.evaluate(() => { window.rec.on = false; return window.rec; });
  let down = [0, ''], up = [0, ''], hole = 1, dial = 0, gap = 0;
  const near = (list, [url, x, y]) => list.filter(([u, a, c]) => u === url && Math.hypot(a - x, c - y) < 40), sum = (list) => 1 - list.reduce((n, p) => n * (1 - p[3]), 1);
  for (let i = 1; i < frames.length; i++) { const now = frames[i], was = frames[i - 1]; gap = Math.max(gap, now.t - was.t);
    for (const p of [...was.pics, ...now.pics]) { const d = sum(near(now.pics, p)) - sum(near(was.pics, p)), say = `${p[0].slice(0, 30)} ${sum(near(was.pics, p)).toFixed(2)} to ${sum(near(now.pics, p)).toFixed(2)} at ${now.t.toFixed(0)}`; if (-d > down[0]) down = [-d, say]; if (d > up[0]) up = [d, say]; }
    for (const [l, r] of now.places) hole = Math.min(hole, sum(now.pics.filter(([, x]) => x > l && x < r))); dial = Math.max(dial, Math.abs(now.dial - was.dial)); }
  const chosen = await page.locator('#page [role=tab][aria-selected=true]').getAttribute('id'), left = await page.locator('[data-leaves]').count();
  console.log(`${name.padEnd(34)} clicks at ${clicks.join(' ').padEnd(24)} down ${down[0].toFixed(2)} up ${up[0].toFixed(2)} covered ${hole.toFixed(2)} dial ${String(dial).padStart(2)} wait ${gap.toFixed(0).padStart(2)} ms, ends on ${chosen.slice(15)}, ${left} left behind${down[0] > 0.35 ? '  DOWN ' + down[1] : ''}`);
};
const [a, c, d] = ['character', 'weapon', 'standard'];
await page.mouse.click(...await at(a)); await page.waitForTimeout(900);
await run('one change', [[100, c]]); await run('and back', [[100, a]]);
await run('back at 30 %', [[100, c], [160, a]]); await run('back at 70 %', [[100, c], [240, a]]);
await run('a third before the second settled', [[100, c], [200, d]]); await run('and back', [[100, a]]);
await run('five times in a second', [[100, c], [300, a], [500, c], [700, a], [900, c]]); await run('five more, faster', [[100, a], [200, c], [300, a], [400, c], [500, a]]);
if (await page.locator('.stages section').count()) { await run('the stage beside, and back at 30 %', [[100, 'beside'], [160, a]]); await run('the stage beside, back at 70 %', [[100, 'beside'], [240, a]]); }
const [g, h] = Object.keys(NAMES).filter((x) => x !== game);
await run('another game, back at 30 %', [[100, '@' + g], [160, '@' + game]]); await run('another game, back at 70 %', [[100, '@' + g], [240, '@' + game]]); await run('three games in half a second', [[100, '@' + g], [300, '@' + h], [500, '@' + game]]);
await b.close();
