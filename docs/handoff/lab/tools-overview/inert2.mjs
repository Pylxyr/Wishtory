import { openBrowser, sleep } from '../harness.mjs';
const { browser, page } = await openBrowser({ width: 1360, height: 900, pictures: true, still: true, init: () => { Error.stackTraceLimit = 80; const w = console.warn; window.__w = []; console.warn = (...a) => { if (String(a[0]).includes('derived_inert')) window.__w.push(new Error().stack.split('\n').filter((l) => l.includes('/src/')).map((l) => l.trim().replace(/http:\/\/127.0.0.1:1483/, '').replace(/\?[^:]*/, '')).join('\n   ')); }; } });
await page.goto(process.env.E2E_URL); await page.locator('#page h2').first().waitFor();
for (const k of [2,3,1,3,2,1,2]) { await page.keyboard.press('Control+' + k); await sleep(30); }
await sleep(800);
const got = await page.evaluate(() => window.__w); const by = new Map(); for (const g of got) by.set(g, (by.get(g) ?? 0) + 1);
for (const [s, n] of [...by].sort((a, b) => b[1] - a[1]).slice(0, 8)) console.log(n, '\n   ' + s);
await browser.close();
