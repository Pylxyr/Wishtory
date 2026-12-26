import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1360, height: 900, still: true });
await settle(page, 1500);
console.log(await page.evaluate(async () => { const out = []; document.getElementById('pool-stage-tab-weapon').click(); for (let i = 0; i < 12; i++) { await new Promise((r) => setTimeout(r, 40)); out.push([document.querySelectorAll('#pool-stage .picture').length, document.getAnimations().map((a) => `${a.constructor.name} ${a.playState} ${a.effect.getTiming().duration}`).join(',')].join(' ')); } return out; }));
await b.close();
