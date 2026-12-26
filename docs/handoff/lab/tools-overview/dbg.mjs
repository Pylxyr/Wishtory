import { launch, open } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 2560, height: 1080, store: { 'wishtory.game': 'zenless' } });
await page.locator('#page h2').first().waitFor();
for (let i = 0; i < 6; i++) { console.log(await page.evaluate(() => [performance.now() | 0, ...[...document.querySelectorAll('.chosen, section')].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(','); }), document.documentElement.dataset.move ?? '-'].join('  '))); await page.waitForTimeout(60); }
await b.close();
