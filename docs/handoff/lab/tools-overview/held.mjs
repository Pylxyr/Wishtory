// node held.mjs <game> <from> <to> [WxH]   a change of pool held in the middle of the melt, beside the states before and after it
import { launch, open, settle } from './lib.mjs';
const [game = 'genshin', from = 'character', to = 'standard', size = '1440x900'] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch(), { page } = await open(b, { width, height, game }); await settle(page, 2500);
for (const p of [to, from]) { await page.locator(`#pool-stage-tab-${p}`).click(); await page.waitForTimeout(1200); }
const where = () => page.evaluate(() => [...document.querySelectorAll('.stages .picture img')].map((e) => { const r = e.getBoundingClientRect(); return `${e.src.split('/').at(-1).slice(0, 28)} x ${Math.round(r.x)} y ${Math.round(r.y)} ${Math.round(r.width)}x${Math.round(r.height)} at ${(+getComputedStyle(e.parentElement).opacity).toFixed(2)}`; }));
console.log('before', await where()); await page.screenshot({ path: 'e2e/out/held-1.png' });
await page.evaluate((to) => new Promise((done) => { document.getElementById(`pool-stage-tab-${to}`).click(); const f = () => { const a = [...document.querySelectorAll('.stages .picture')].flatMap((p) => p.getAnimations()); if (a.length < 3) return requestAnimationFrame(f); for (const x of a) { x.pause(); x.currentTime = 50; } done(); }; f(); }), to);
console.log('middle', await where()); await page.screenshot({ path: 'e2e/out/held-2.png' });
await page.evaluate(() => { for (const x of document.getAnimations()) x.play(); }); await page.waitForTimeout(900);
console.log('after', await where()); await page.screenshot({ path: 'e2e/out/held-3.png' }); await b.close();
