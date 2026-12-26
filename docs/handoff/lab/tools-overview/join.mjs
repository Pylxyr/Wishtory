// node join.mjs out cols file...   pictures side by side
import { launch } from './lib.mjs'; import { readFileSync, writeFileSync } from 'node:fs';
const [out, cols, ...files] = process.argv.slice(2), b = await launch(), page = await b.newPage();
const url = await page.evaluate(async ([list, cols]) => { const ims = await Promise.all(list.map(async (u) => { const i = new Image(); i.src = u; await i.decode(); return i; })); const w = Math.max(...ims.map((i) => i.width)), h = Math.max(...ims.map((i) => i.height)), c = document.createElement('canvas'); c.width = w * cols; c.height = h * Math.ceil(ims.length / cols); const k = c.getContext('2d'); ims.forEach((i, n) => k.drawImage(i, (n % cols) * w, Math.floor(n / cols) * h)); return c.toDataURL('image/png'); }, [files.map((f) => `data:image/png;base64,${readFileSync(f).toString('base64')}`), +cols]);
writeFileSync(out, Buffer.from(url.split(',')[1], 'base64')); await b.close();
