// node compose.mjs   for each rule that nothing noticed: which windows change without it, and what of the composition
import { existsSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
const NOTE = 'e2e/out/taken-out.json';
if (existsSync(NOTE)) { const { file, was } = JSON.parse(readFileSync(NOTE, 'utf8')); writeFileSync(file, was); unlinkSync(NOTE); console.log('put back', file); }
if (process.argv[2] === 'restore') process.exit();
import { launch, open, settle } from './lib.mjs';
const O = 'src/features/overview/', U = 'src/lib/ui/';
const RULES = {
  oneline: [O + 'fit.ts', 'for (const most of [1, 2, 3]) {', "for (const most of [1]) { return { size: 'h2', lines: names.map((n) => [n]) };"],
  fours: [O + 'Numbers.svelte', '@container stage (height < 48rem) { .fours { display: none; } }', ''],
  captions: [O + 'Figures.svelte', '@container stage (height < 27rem) { .name, .next { display: none; } }', ''],
  least: [O + 'Overview.svelte', 'height: 100%; min-height: 21rem;', 'height: 100%;'],
  lines: [O + 'PoolStage.svelte', '@container stage (aspect-ratio < 0.8) { .shape { --lines: 1; } }', ''],
  under: [O + 'PoolStage.svelte', '@container stage (aspect-ratio < 1.2) { .shape { --under: 1; } }', ''],
  art: [O + 'PoolStage.svelte', '--art: clamp(13rem, 45cqw, 20rem);', '--art: 0px;'],
  roomy: [O + 'PoolStage.svelte', '@container page (width < 46rem) { .roomy { --under: 1; } }', '']
};
const SIZES = [[640, 480], [960, 504], [960, 1008], [1280, 640], [1366, 768], [1920, 1080], [2560, 1080], [1080, 1920], [1440, 2560], [490, 800], [320, 240], [1200, 1300]];
const b = await launch();
async function all(query) {
  const out = {};
  for (const game of ['genshin', 'star_rail', 'zenless']) await Promise.all(SIZES.map(async ([width, height]) => {
    const { page, context } = await open(b, { width, height, query, still: true, store: { 'wishtory.game': game } });
    await settle(page, 900);
    out[`${game} ${width}x${height}`] = await page.evaluate(() => {
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize), s = document.querySelector('#pool-stage'), q = (e) => e?.getBoundingClientRect() ?? { width: 0, height: 0 };
      const faces = [...s.querySelectorAll('.place')].map(q), dial = q(s.querySelector('.dial .dial, .dial svg')), whos = [...s.querySelectorAll('.who')];
      const wides = whos.map((w) => { const r = document.createRange(); r.selectNodeContents(w); return r.getBoundingClientRect().width / q(w.parentElement).width; });
      return { faceW: +(Math.min(...faces.map((f) => f.width)) / rem).toFixed(1), faceH: +(Math.min(...faces.map((f) => f.height)) / rem).toFixed(1), dial: +(dial.width / rem).toFixed(1),
        name: +Math.max(0, ...wides).toFixed(2), share: +(faces.reduce((a, f) => a + f.width * f.height, 0) / (q(s).width * q(s).height)).toFixed(2), scroll: document.querySelector('#page').scrollHeight - document.querySelector('#page').clientHeight };
    });
    await context.close();
  }));
  return out;
}
const only = process.argv[2], base = { '': await all(''), '?accounts=0': await all('?accounts=0') };
console.log('least now', JSON.stringify(Object.entries(base['']).map(([k, v]) => [k, v.faceW, v.faceH, v.dial, v.share, v.name, v.scroll].join(' '))));
for (const [name, [file, from, to]] of Object.entries(RULES)) {
  if (only && !only.split(',').includes(name)) continue;
  const was = readFileSync(file, 'utf8'); if (!was.includes(from)) { console.log('NOT FOUND', name); continue; }
  writeFileSync(NOTE, JSON.stringify({ file, was })); writeFileSync(file, was.replace(from, () => to));
  try {
    await new Promise((r) => setTimeout(r, 600));
    for (const query of ['', '?accounts=0']) { const now = await all(query);
      for (const [k, v] of Object.entries(now)) if (JSON.stringify(v) !== JSON.stringify(base[query][k])) console.log(name, query, k, '|', Object.keys(v).filter((x) => v[x] !== base[query][k][x]).map((x) => `${x} ${base[query][k][x]} > ${v[x]}`).join(', ')); }
  } finally { writeFileSync(file, was); unlinkSync(NOTE); await new Promise((r) => setTimeout(r, 600)); }
}
await b.close();
