// what laying out each part of the page costs: it is taken out, laid out, put back and laid out again; the middle of 25 times, in ms
import { launch } from './lib.mjs';
const [size = '1920x1080'] = process.argv.slice(2);
const b = await launch({ headless: false, args: [`--window-size=${size.replace('x', ',')}`, '--window-position=0,0'] }), c = await b.newContext({ viewport: null }), page = await c.newPage();
await page.goto('http://127.0.0.1:1483/?pulls=50000'); await page.locator('#page[aria-busy=false]').waitFor(); await page.waitForTimeout(4000);
console.log(await page.evaluate(async () => {
  const out = {}, force = () => document.querySelector('.stages').getBoundingClientRect(), mid = (l) => l.sort((a, b) => a - b)[Math.floor(l.length / 2)];
  const cost = async (name, el) => { if (!el) { out[name] = 'none'; return; } const back = [], whole = []; for (let i = 0; i < 25; i++) { el.style.display = 'none'; force(); el.style.display = ''; const t = performance.now(); force(); whole.push(performance.now() - t); await new Promise((r) => setTimeout(r, 4)); } out[name] = +mid(whole).toFixed(2); };
  const $ = (s) => document.querySelector(s);
  for (const [name, s] of Object.entries({ page: '.overview', strip: '.strip', stages: '.stages', 'whole stage': '#pool-stage .stage', figures: '#pool-stage .figures', numbers: '#pool-stage .numbers', 'one face': '#pool-stage .face', 'one name': '#pool-stage .who', 'one place': '#pool-stage .place', banner: '#pool-stage .banner', below: '#pool-stage .below', dial: '#pool-stage .dial', words: '#pool-stage .words', says: '#pool-stage .says', saved: '#pool-stage .saved', 'last five': '#pool-stage .last', fours: '#pool-stage .fours' })) await cost(name, $(s));
  // the same words again, to see what a text costs by itself
  const text = async (name, el) => { if (!el) return; const list = []; for (let i = 0; i < 25; i++) { const node = [...function* w(n) { for (const k of n.childNodes) if (k.nodeType === 3 && k.data.trim()) yield k; else yield* w(k); }(el)][0]; node.data = node.data.endsWith(' ') ? node.data.trimEnd() : node.data + ' '; const t = performance.now(); force(); list.push(performance.now() - t); await new Promise((r) => setTimeout(r, 4)); } out['new text in ' + name] = +mid(list).toFixed(2); };
  await text('a name', $('#pool-stage .who')); await text('the time', $('#pool-stage .below')); await text('the headline', $('#pool-stage .headline')); await text('the count of the dial', $('#pool-stage .count')); await text('the last five', $('#pool-stage .last'));
  const set = []; for (let i = 0; i < 25; i++) { $('#pool-stage .figures').style.setProperty('--faces', i % 2 ? 2 : 1); const t = performance.now(); force(); set.push(performance.now() - t); await new Promise((r) => setTimeout(r, 4)); } out['--faces of the figures'] = +mid(set).toFixed(2);
  return out;
})); await b.close();
