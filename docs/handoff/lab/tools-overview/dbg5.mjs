import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1366, height: 768 }); await settle(page, 2000);
for (const p of ['weapon', 'character', 'weapon']) { await page.locator(`#pool-stage-tab-${p}`).click(); await page.waitForTimeout(900); }
console.log(await page.evaluate(async () => { const { decode } = HTMLImageElement.prototype; const log = [], t = performance.now(); HTMLImageElement.prototype.decode = async function () { log.push(['decode', this.src.slice(-20), +(performance.now() - t).toFixed(1)]); };
  requestAnimationFrame(() => log.push(['frame', +(performance.now() - t).toFixed(1)]));
  new MutationObserver((all) => { for (const m of all) for (const n of m.addedNodes) if (n.classList?.contains('picture')) log.push(['added', n.className, n.querySelector('img').complete, +(performance.now() - t).toFixed(1)]); if (all.some((m) => m.attributeName === 'class' && m.target.matches('.picture.visible'))) log.push(['visible', +(performance.now() - t).toFixed(1)]); }).observe(document.querySelector('#pool-stage'), { subtree: true, childList: true, attributes: true });
  document.getElementById('pool-stage-tab-character').click(); await new Promise((r) => setTimeout(r, 300)); return log; }));
await b.close();
