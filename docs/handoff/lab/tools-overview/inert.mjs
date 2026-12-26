// who reads a derived value after its component is gone
import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page } = await open(b, { width: 1366, height: 768 });
await page.addInitScript(() => { const was = console.warn; window.__who = {}; Error.stackTraceLimit = 40; console.warn = (...a) => { const t = String(a[0]) + String(a[1] ?? ''); const s = new Error().stack.split('\n').slice(2).map((l) => l.trim().replace(/http:\/\/[^/]+\//, '').replace(/\?[^:)]*/, '')).slice(0, 14).join(' < '); const k = t.slice(0, 90).replace(/\n/g, ' ') + ' @ ' + s; window.__who[k] = (window.__who[k] ?? 0) + 1; was(...a); }; });
await page.reload(); await settle(page, 2500);
for (const p of ['weapon', 'standard', 'character']) { await page.locator(`#pool-stage-tab-${p}`).click(); await page.waitForTimeout(600); }
const pools = await page.evaluate(() => { const w = window.__who; window.__who = {}; return w; });
for (const [k, ms] of [[2, 1500], [3, 1500], [1, 1500], [2, 60], [3, 90], [1, 120], [2, 200], [1, 300], [3, 400], [2, 1500]]) { await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(ms); }
console.log('pools', pools, '\ngames', await page.evaluate(() => window.__who)); await b.close();
