import { launch, open } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1896, height: 988 }); await page.waitForTimeout(2000);
for (const k of [1, 2, 3]) { await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(1200); console.log(k, await page.evaluate(() => { const n = (s) => document.querySelectorAll(s).length; const by = {}; for (const e of document.querySelectorAll('#page *')) { const c = (e.getAttribute('class') ?? '').replace(/svelte-\w+/g, '').trim(); const k = `${e.localName}.${c}`; by[k] = (by[k] ?? 0) + 1; } return { all: n('*'), page: n('#page *'), dials: n('#page svg'), path: n('#page path'), top: Object.entries(by).sort((x, y) => y[1] - x[1]).slice(0, 8).map(([a, c]) => `${a} ${c}`).join(', ') }; })); }
await b.close();
