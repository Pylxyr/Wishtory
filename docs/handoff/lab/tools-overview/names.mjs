import { launch, realArt, URL0 } from './lib.mjs';
const b = await launch();
for (const [width, height] of [[1440, 900], [960, 1008], [1366, 768]]) {
  const context = await b.newContext({ viewport: { width, height } }); await realArt(context); const page = await context.newPage();
  await page.addInitScript(() => { localStorage.setItem('wishtory.game', 'star_rail'); window.__painted = [];
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => { const f = document.querySelector('#pool-stage .figures'), n = [...document.querySelectorAll('#pool-stage .who')].map((w) => Math.round(w.getBoundingClientRect().width) + 'x' + w.children.length).join(' ');
      const ring = document.querySelector('#pool-stage .ring, #pool-stage .dial[role=img]')?.getBoundingClientRect();
      const now = `${f?.style.getPropertyValue('--name-size') ?? '-'} | ${n} | ${ring ? [ring.x, ring.y, ring.width, ring.height].map(Math.round) : '-'} | ${document.querySelector('#pool-stage .ring') ? 'outline' : 'dial'}`; if (window.__painted.at(-1)?.now !== now) window.__painted.push({ t: Math.round(performance.now()), now }); requestAnimationFrame(() => port2.postMessage(0)); };
    port2.postMessage(0); });
  await page.goto(`${URL0}/?slow=1`); await page.waitForTimeout(3500);
  console.log(width, height, await page.evaluate(() => window.__painted.map((p) => `${p.t}: ${p.now}`))); await context.close();
}
await b.close();
