import { launch } from './lib.mjs'; import { readFileSync } from 'node:fs';
const b = await launch(), page = await b.newPage();
for (const g of ['genshin', 'star_rail']) for (const m of ['dark', 'light']) for (const s of ['1920x1080', '1080x1920']) {
  const [a, c] = ['ma', 'mb'].map((t) => `data:image/png;base64,${readFileSync(`e2e/out/${t}-${g}-${m}-${s}.png`).toString('base64')}`);
  console.log(g, m, s, await page.evaluate(async ([a, c]) => { const get = async (u) => { const i = new Image(); i.src = u; await i.decode(); const k = new OffscreenCanvas(i.width, i.height).getContext('2d'); k.drawImage(i, 0, 0); return k.getImageData(0, 0, i.width, i.height).data; }; const [p, q] = [await get(a), await get(c)]; let max = 0, n = 0; for (let i = 0; i < p.length; i++) { const d = Math.abs(p[i] - q[i]); if (d > max) max = d; if (d > 4) n++; } return `largest difference ${max} of 255, more than 4 in ${(n / p.length * 100).toFixed(3)} %`; }, [a, c]));
}
await b.close();
