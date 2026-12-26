import { launch, open, settle } from './lib.mjs';
const b = await launch(), { page, errors } = await open(b, { width: 1360, height: 900, query: '?gallery' });
page.on('requestfailed', (r) => console.log('failed', r.url().slice(-60))); page.on('response', (r) => /enka|github/.test(r.url()) && console.log(r.status(), r.url().slice(-60)));
await settle(page, 1500);
for (let i = 0; i < 4; i++) { console.log(await page.evaluate(() => [...document.querySelectorAll('.arts .art')].map((a) => a.getAttribute('aria-label') + ': ' + [...a.querySelectorAll('.picture')].map((p) => p.className.replace(/svelte-\w+/, '') + p.querySelector('img').src.split('/').at(-1)).join(' + ')).join(' | '))); await page.getByRole('button', { name: 'Show the next one' }).click(); await page.waitForTimeout(900); }
console.log(errors); await Promise.race([b.close(), new Promise((r) => setTimeout(r, 5000))]); process.exit(0);
