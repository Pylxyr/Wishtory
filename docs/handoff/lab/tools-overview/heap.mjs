import { launch } from './lib.mjs';
const b = await launch({ args: ['--js-flags=--expose-gc'] }), page = await (await b.newContext({ viewport: { width: 1896, height: 988 } })).newPage(), cdp = await page.context().newCDPSession(page);
await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(2500);
for (const k of [2, 3, 1]) { await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(900); }
await cdp.send('HeapProfiler.enable'); await cdp.send('HeapProfiler.collectGarbage'); const mb = async () => { const u = await cdp.send('Runtime.getHeapUsage'); return Object.entries(u).map(([k, v]) => `${k} ${(v / 1e6).toFixed(1)}`).join(', '); };
console.log('after a collection:', await mb());
await cdp.send('HeapProfiler.startSampling', { samplingInterval: 4096, includeObjectsCollectedByMajorGC: true, includeObjectsCollectedByMinorGC: true });
for (let i = 0; i < 4; i++) for (const k of [2, 3, 1]) { await page.keyboard.press(`Control+${k}`); await page.waitForTimeout(900); }
const { profile } = await cdp.send('HeapProfiler.stopSampling'), own = {}; let all = 0;
const walk = (n, up) => { const f = n.callFrame, nm = `${f.functionName || '(anon)'}@${f.url.split('/').pop().replace(/-\w+\.js/, '')}:${f.lineNumber}`; own[nm] = (own[nm] ?? 0) + n.selfSize; all += n.selfSize; for (const c of n.children) walk(c, nm); }; walk(profile.head);
console.log(`garbage and all per change of game: ${(all / 12e6).toFixed(2)} MB`); console.log(Object.entries(own).sort((x, y) => y[1] - x[1]).slice(0, 22).map(([n, v]) => `${(v / 12e3).toFixed(0)} KB ${n}`).join('\n')); console.log(await mb());
await cdp.send('HeapProfiler.collectGarbage'); console.log('after a collection:', await mb());
await b.close();
