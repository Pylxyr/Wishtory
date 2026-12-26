// opacity of every picture of the first place, and the lit ticks, in every frame, while pools are changed before they have come to rest
import { launch, open, settle } from './lib.mjs';
const b = await launch({ args: ['--ignore-gpu-blocklist'] }), { page } = await open(b, { width: 1366, height: 768 });
await settle(page, 2500);
for (const p of ['weapon', 'standard', 'character']) { await page.locator(`#pool-stage-tab-${p}`).click(); await page.waitForTimeout(900); }
const run = (steps) => page.evaluate(async (steps) => {
  const out = [], from = performance.now(); let on = true;
  const look = () => {
    const art = document.querySelector('#pool-stage .art'), all = [...art.querySelectorAll('.picture')].map((p) => [p.querySelector('img').src.split('/').at(-1).slice(0, 26), +getComputedStyle(p).opacity * (getComputedStyle(p).visibility === 'hidden' ? 0 : 1)]);
    const lit = [...document.querySelectorAll('#pool-stage .dial[role=img] path.lit')].reduce((n, p) => n + (p.getAttribute('d')?.match(/M/g)?.length ?? 0), 0);
    out.push([Math.round(performance.now() - from), Object.fromEntries(all), lit]); if (on) requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
  for (const [at, pool] of steps) { await new Promise((r) => setTimeout(r, Math.max(0, at - (performance.now() - from)))); document.getElementById(`pool-stage-tab-${pool}`).click(); }
  await new Promise((r) => setTimeout(r, 900)); on = false; return out;
}, steps);
const say = (name, frames) => {
  let jump = 0, where = '', hole = 1, dial = 0;
  for (let i = 1; i < frames.length; i++) { const [t, now, lit] = frames[i], was = frames[i - 1][1];
    for (const k of new Set([...Object.keys(now), ...Object.keys(was)])) { const d = Math.abs((now[k] ?? 0) - (was[k] ?? 0)); if (d > jump) { jump = d; where = `${k} ${(was[k] ?? 0).toFixed(2)} -> ${(now[k] ?? 0).toFixed(2)} at ${t}`; } }
    hole = Math.min(hole, 1 - Object.values(now).reduce((o, a) => o * (1 - a), 1)); dial = Math.max(dial, Math.abs(lit - frames[i - 1][2])); }
  console.log(`${name.padEnd(28)} largest step of a picture ${jump.toFixed(2)} (${where}), least of the place covered ${hole.toFixed(2)}, largest step of the dial ${dial}`);
};
for (const [name, steps] of Object.entries({ 'one change': [[100, 'weapon']], 'back': [[100, 'character']], 'back at 60 ms': [[100, 'weapon'], [160, 'character']], 'again': [[100, 'weapon']], 'back at 140 ms': [[100, 'character'], [240, 'weapon']], 'a third at 100 ms': [[100, 'character'], [200, 'standard']], 'five in a second': [[100, 'weapon'], [300, 'character'], [500, 'weapon'], [700, 'character'], [900, 'weapon']] })) { const f = await run(steps); say(name, f); if (process.argv[2] === name) for (const [t, o, l] of f.slice(0, 60)) console.log('   ', t, JSON.stringify(o), l); await page.waitForTimeout(400); }
await b.close();
