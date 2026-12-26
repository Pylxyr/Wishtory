import { launch, open, settle } from './lib.mjs';
const b = await launch(); const { page } = await open(b, { width: 320, height: 240, still: true, dpr: 2, prefs: { poolOf: { genshin: 'weapon' } }, store: { 'wishtory.game': 'genshin' } });
await settle(page, 600); console.log(await page.locator('.saved').first().evaluate((e) => [...e.querySelectorAll('p, p > *')].map((x) => [x.tagName, x.className, x.getBoundingClientRect().left | 0, x.getBoundingClientRect().width | 0, getComputedStyle(x).display].join(' '))), await page.locator('#page').evaluate((e) => [e.clientWidth, e.scrollHeight]));
await page.locator('#page').evaluate((e) => { const s = e.querySelector('.saved'); s.scrollIntoView({ block: 'center' }); }); await page.screenshot({ path: 'e2e/out/tiny.png' }); await b.close();
