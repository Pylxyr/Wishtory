import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1100, height: 900, still: true, store: { 'wishtory.game': 'zenless' }, prefs: { poolOf: { zenless: 'weapon' } } });
await settle(page, 1200);
console.log(await page.evaluate(() => { const n = document.querySelector('#pool-stage .last .note'); return [n, ...n.children, ...n.querySelectorAll('.mark')].map((e) => { const c = getComputedStyle(e), r = e.getBoundingClientRect(); return [e.className, c.display, c.flexWrap, c.justifyContent, Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)].join(' '); }); }));
await b.close();
