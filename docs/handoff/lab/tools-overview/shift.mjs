// node shift.mjs <label> [only]   every layout shift of the Overview with slow answers (?slow=1) and slow pictures, at the two widths; the report in e2e/out/shift/<label>
import { mkdirSync, writeFileSync } from 'node:fs';
import { launch, realArt, URL0 } from './lib.mjs';
const [label = 'before', only = ''] = process.argv.slice(2), out = `e2e/out/shift/${label}`; mkdirSync(out, { recursive: true });
const watch = () => {
  window.__shifts = []; window.__moves = []; window.__phase = 'load';
  const path = (n) => { const e = n?.nodeType === 1 ? n : n?.parentElement; const one = (x) => x && x.tagName.toLowerCase() + (x.id ? '#' + x.id : '') + [...x.classList].filter((c) => !c.startsWith('svelte-')).slice(0, 2).map((c) => '.' + c).join(''); return [e?.parentElement?.parentElement, e?.parentElement, e].filter(Boolean).map(one).join(' > '); };
  const r = (x) => [x.x, x.y, x.width, x.height].map(Math.round).join(',');
  new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__shifts.push({ phase: window.__phase, t: Math.round(e.startTime), value: +e.value.toFixed(4), input: e.hadRecentInput, sources: e.sources.map((s) => `${path(s.node)} ${r(s.previousRect)} -> ${r(s.currentRect)}`) }); }).observe({ type: 'layout-shift', buffered: true });
  // Where the parts of the page are, in every frame: also what only grows. Not what moves by a transform.
  const parts = '#page [role=tab], #page .strip, #pool-stage .who, #pool-stage .art, #pool-stage .dial[role=img], #pool-stage .headline, #pool-stage .soft, #pool-stage .saved, #pool-stage .last, #pool-stage .fours, #pool-stage .until, #pool-stage .time, #pool-stage .begin > *, #page section h2, #page section h3, header [role=tab], header button';
  let was = new Map();
  const place = (e) => { let x = 0, y = 0; for (let o = e; o; o = o.offsetParent) { x += o.offsetLeft; y += o.offsetTop; } return [x, y, e.offsetWidth, e.offsetHeight]; };
  const look = () => {
    const now = new Map();
    for (const e of document.querySelectorAll(parts)) { const key = path(e) + '|' + ((e.innerText || e.getAttribute('aria-label') || '').split('\n')[0].slice(0, 24)); if (!now.has(key)) now.set(key, place(e)); }
    for (const [key, p] of now) { const old = was.get(key); if (old && old.some((v, i) => Math.abs(v - p[i]) > 0.5)) window.__moves.push({ phase: window.__phase, t: Math.round(performance.now()), what: key, from: old.join(','), to: p.join(',') }); }
    was = now; requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
};
const ends = () => { const second = (ms) => new Date(Date.now() + ms).toISOString();
  window.__wishtoryMock = { get_banners: async (args, real) => { const list = await real(), now = Date.now(), [next] = list.banners.filter((b) => b.pool === 'character' && Date.parse(b.start) > now), last = list.banners.filter((b) => b.pool === 'character' && b !== next).at(-1);
    list.banners = list.banners.filter((b) => b.pool !== 'character' || (Date.parse(b.start) <= now && now < Date.parse(b.end))); for (const b of list.banners) if (b.pool === 'character') b.end = second(6000);
    list.banners.push({ ...last, id: 'follows', name: 'Follows', featured_5: last.featured_5.slice(0, 1), start: second(7000), end: second(10000) }); return list; } }; };
const flows = {
  genshin: { store: 'genshin' }, star_rail: { store: 'star_rail' }, zenless: { store: 'zenless' },
  nobody: { store: 'genshin', query: '&accounts=0' }, empty: { store: 'star_rail', query: '&pulls=0' },
  pools: { store: 'genshin', act: async (page, step) => { for (const p of ['weapon', 'standard', 'chronicled', 'character']) { await step(`pool ${p}`); await page.locator(`#pool-stage-tab-${p}`).click(); await page.waitForTimeout(1800); } } },
  games: { store: 'genshin', act: async (page, step) => { for (const g of ['Honkai: Star Rail', 'Zenless Zone Zero', 'Genshin Impact', 'Honkai: Star Rail']) { await step(`game ${g}`); await page.getByRole('button', { name: g }).click(); await page.waitForTimeout(3500); } } },
  refresh: { store: 'genshin', act: async (page, step) => { await step('refresh'); await page.getByRole('button', { name: 'Refresh', exact: true }).click(); await page.waitForTimeout(7000); } },
  ends: { store: 'genshin', init: ends, act: async (page, step) => { await step('ends'); await page.waitForTimeout(9000); } }
};
const b = await launch(); const report = [];
for (const [width, height] of [[1440, 900], [960, 1008]]) for (const [name, { store, query = '', act, init }] of Object.entries(flows)) {
  if (only && !name.includes(only)) continue;
  const context = await b.newContext({ viewport: { width, height } });
  await realArt(context); const page = await context.newPage();
  await context.route(/enka\.network|githubusercontent/, async (r) => { await new Promise((d) => setTimeout(d, 600)); await r.fallback(); });
  await page.addInitScript((s) => { if (!sessionStorage.seeded) { sessionStorage.seeded = 1; localStorage.setItem('wishtory.game', s); } }, store);
  if (init) await page.addInitScript(init);
  await page.addInitScript(watch);
  await page.goto(`${URL0}/?slow=1${query}`); await page.waitForTimeout(name === 'ends' ? 5000 : 6000);
  if (act) await act(page, (phase) => page.evaluate((p) => { window.__phase = p; }, phase));
  const { shifts, moves } = await page.evaluate(() => ({ shifts: window.__shifts, moves: window.__moves }));
  await context.close();
  report.push({ name, width, shifts, moves });
  const own = shifts.filter((s) => !s.input);
  console.log(`\n== ${name} ${width}: ${shifts.length} shifts, without input ${own.reduce((a, s) => a + s.value, 0).toFixed(4)}`);
  for (const s of shifts) console.log(`  ${s.phase} ${s.t} ms ${s.value}${s.input ? ' (after input)' : ''}\n     ${s.sources.slice(0, 5).join('\n     ')}`);
  const seen = new Set(); for (const m of moves) { const line = `  moved: ${m.phase} ${m.what} ${m.from} -> ${m.to}`; if (seen.has(line)) continue; seen.add(line); if (seen.size <= 14) console.log(line + ` @${m.t}`); } if (seen.size > 14) console.log(`  … ${seen.size} in all`);
}
writeFileSync(`${out}/report.json`, JSON.stringify(report, null, 1)); await b.close();
