import { launch, open, settle, pool } from './lib.mjs'; import { SIZES } from '../harness.mjs';
const b = await launch(), out = [];
const jobs = [...SIZES, [490, 800], [320, 240], [700, 480], [1440, 2560]].flatMap((s) => [['genshin', ''], ['star_rail', ''], ['zenless', ''], ['genshin', '?accounts=0'], ['star_rail', '?accounts=0'], ['aether', '']].map((g) => [s, ...g]));
await pool(jobs, 6, async ([[width, height], game, query]) => {
  const a = game === 'aether', { page, context } = await open(b, { width, height, still: true, query, art: false, prefs: a ? { accountOf: { genshin: '700246813' }, poolOf: { genshin: 'weapon' } } : {}, store: { 'wishtory.game': a ? 'genshin' : game } });
  await page.waitForTimeout(500);
  const r = await page.evaluate(() => { const px = parseFloat(getComputedStyle(document.documentElement).fontSize); return [...document.querySelectorAll('#pool-stage .art')].map((e) => { const q = e.getBoundingClientRect(); return `${(q.width / px).toFixed(0)}x${(q.height / px).toFixed(0)}`; }).join(' ') + ' tops ' + new Set([...document.querySelectorAll('#page [role=tab]')].map((t) => Math.round(t.getBoundingClientRect().top))).size; });
  out.push([width * 10000 + height, `${width}x${height} ${game}${query}: ${r}`]); await context.close();
});
await b.close(); for (const [, l] of out.sort((x, y) => x[0] - y[0])) console.log(l);
