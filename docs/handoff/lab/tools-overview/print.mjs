// what leaves in Zenless, from the weapon pool to each other one: which places stood where, before and after
import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1360, height: 900, store: { 'wishtory.game': 'zenless' }, prefs: { poolOf: { zenless: 'weapon' } } }); await settle(page, 2500);
const places = () => page.evaluate(() => [...document.querySelectorAll('.stages .art')].map((a) => { const r = a.getBoundingClientRect(); return `${a.matches('[data-leaves]') ? 'LEAVES ' : ''}${[r.x, r.y, r.width, r.height].map(Math.round)} canvases ${a.querySelectorAll('canvas').length} pictures ${[...a.querySelectorAll('.picture')].map((p) => p.className.replace(/ svelte-\w+/, '') + ' ' + p.querySelector('img').src.split('/').at(-1)).join(' + ')}${a.querySelector('.emblem') ? ' emblem' : ''}`; }));
console.log('tabs', await page.evaluate(() => [...document.querySelectorAll('.strip [role=tab]')].map((e) => e.id)));
console.log('before', await places());
for (const to of ['standard', 'character', 'bangboo']) {
  const seen = await page.evaluate((to) => new Promise((done) => { const all = []; document.getElementById(`pool-stage-tab-${to}`).click(); let n = 0; const look = () => { all.push([...document.querySelectorAll('.stages > [data-leaves]')].map((a) => `${a.querySelectorAll('.picture').length} pictures, ${a.querySelectorAll('canvas').length} canvases`).join(' | ') || 'nobody leaves'); if (++n < 20) requestAnimationFrame(look); else done([...new Set(all)]); }; requestAnimationFrame(look); }), to);
  await page.waitForTimeout(800); console.log(`to ${to}:`, seen, await places());
  await page.evaluate(() => document.getElementById('pool-stage-tab-weapon').click()); await page.waitForTimeout(800);
}
await b.close();
