// layout and style of a change of pool from idle, with a throwaway rule each: middle of 12 changes, in ms
import { launch } from './lib.mjs';
const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
const cdp = await c.newCDPSession(page); await cdp.send('Performance.enable'); const met = async () => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value * 1000]));
const mid = (l) => l.sort((x, y) => x - y)[Math.floor(l.length / 2)];
const run = async (name, css) => { const tag = css ? await page.addStyleTag({ content: css }) : null; const lay = [], sty = [], scr = []; for (let i = 0; i < 16; i++) { await page.waitForTimeout(450); const a = await met(); await page.evaluate((id) => new Promise((r) => { document.getElementById(id).click(); requestAnimationFrame(() => setTimeout(r, 0)); }), 'pool-stage-tab-' + ['weapon', 'standard', 'chronicled', 'character'][i % 4]); const z = await met(); if (i > 3) { lay.push(z.LayoutDuration - a.LayoutDuration); sty.push(z.RecalcStyleDuration - a.RecalcStyleDuration); scr.push(z.ScriptDuration - a.ScriptDuration); } } console.log(name.padEnd(46), 'layout', mid(lay).toFixed(2), 'style', mid(sty).toFixed(2), 'script', mid(scr).toFixed(2)); await tag?.evaluate((e) => e.remove()); };
await run('as it is'); await run('as it is');
await run('no masks', '.painting, .painting img { mask: none !important; }');
await run('no mask of the frame', '.painting { mask: none !important; }');
await run('no mask of the ground', '.painting img { mask: none !important; }');
await run('no will-change', '.picture { will-change: auto !important; }');
await run('no transition', '.picture { transition: none !important; }');
await run('art not a container', '.art { container-type: normal !important; }');
await run('art not a container, no masks', '.art { container-type: normal !important; } .painting, .painting img { mask: none !important; }');
await run('no art', '#pool-stage .place { display: none !important; }');
await run('as it is'); await b.close();
