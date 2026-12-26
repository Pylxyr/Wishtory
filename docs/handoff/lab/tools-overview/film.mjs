// node film.mjs <tag> <what> [game] [WxH] [every] [count] [query]  the frames of one change, as the screen shows them
import { writeFileSync } from 'node:fs';
import { launch, open, settle } from './lib.mjs';
const [tag, what, game = 'genshin', size = '1366x768', every = 2, count = 24, query = '', seen = ''] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch({ args: ['--ignore-gpu-blocklist'] }), { page, context } = await open(b, { width, height, query, store: { 'wishtory.game': game }, prefs: { pullsToSpend: { 'genshin|812345678': 62 } } });
await settle(page, 2500);
const run = { pool: () => page.locator('#page [role=tab]').nth(1).click(), back: () => page.locator('#page [role=tab]').nth(0).click(), third: () => page.locator('#page [role=tab]').nth(2).click(), game: () => page.keyboard.press('Control+3'), first: () => page.reload() };
if (seen) { await run[seen](); await page.waitForTimeout(1800); }
const s = await context.newCDPSession(page), frames = [];
s.on('Page.screencastFrame', ({ data, sessionId, metadata }) => { frames.push([metadata.timestamp, data]); s.send('Page.screencastFrameAck', { sessionId }).catch(() => {}); });
await s.send('Page.startScreencast', { format: 'jpeg', quality: 70, maxWidth: 480, maxHeight: 480, everyNthFrame: 1 });
await page.waitForTimeout(120); const at = Date.now() / 1000; await run[what](); await page.waitForTimeout(1800);
await s.send('Page.stopScreencast');
const from = Math.max(0, frames.findIndex(([t]) => t >= at) - 1), use = frames.slice(from).filter((_, i) => i % +every === 0).slice(0, +count);
const p = await b.newPage({ viewport: { width: 1900, height: 800 } });
await p.setContent(`<body style="margin:0;background:#888;display:flex;flex-wrap:wrap;gap:4px;font:12px sans-serif">${use.map(([t, d]) => `<div><img style="width:470px;display:block" src="data:image/jpeg;base64,${d}">${((t - at) * 1000).toFixed(0)} ms</div>`).join('')}`);
await p.screenshot({ path: `e2e/out/film-${tag}.png`, fullPage: true }); console.log(frames.length, 'frames'); await b.close();
