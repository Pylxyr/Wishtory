import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1360, height: 900, query: '?gallery' }); await settle(page, 1500);
console.log(JSON.stringify(await page.evaluate(async () => {
  const art = document.querySelector('.arts .art'), next = [...document.querySelectorAll('button')].find((one) => one.innerText === 'Show the next one'), wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const shown = () => art.querySelector('.picture.visible img')?.src, seen = [], out = [];
  for (let i = 0; i < 60; i++) { const s = shown(); if (s && seen.includes(s)) break; seen.push(s); next.click(); await wait(500); }
  const { decode } = HTMLImageElement.prototype; HTMLImageElement.prototype.decode = async () => {};
  for (let i = 0; i < 6; i++) {
    const log = [], was = shown(), t = performance.now();
    const seeing = new MutationObserver((all) => { for (const m of all) for (const n of m.addedNodes) if (n.querySelector?.('img')) log.push(`added ${(performance.now() - t).toFixed(1)} complete ${n.querySelector('img').complete} ${n.className.replace(/svelte-\w+/, '')}`); for (const m of all) if (m.type === 'attributes') log.push(`class ${(performance.now() - t).toFixed(1)} ${m.target.className.replace(/svelte-\w+/, '')}`); });
    seeing.observe(art, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
    next.click(); for (let k = 0; k < 600 && (!shown() || shown() === was); k++) await wait(0);
    const v = art.querySelector('.picture.visible'), o = v ? getComputedStyle(v).opacity + ' ' + shown().split('/').at(-1) : 'nobody ' + (art.querySelector('.emblem') ? 'emblem' : ''); seeing.disconnect(); out.push([o, ...log]); await wait(400);
  }
  HTMLImageElement.prototype.decode = decode;
  return { people: seen.length, out };
}), null, 1));
await Promise.race([b.close(), new Promise((r) => setTimeout(r, 5000))]); process.exit(0);
