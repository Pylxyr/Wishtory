// an empty page of its own: does it still draw after a view transition, with and without the limit of the screen?
import { launch } from './lib.mjs';
for (const flags of [[], ['--disable-frame-rate-limit'], ['--disable-gpu-vsync', '--disable-frame-rate-limit']]) {
  const b = await launch({ headless: false, args: ['--window-size=1200,800', '--window-position=0,0', ...flags] }), page = await (await b.newContext({ viewport: null })).newPage();
  await page.setContent('<!doctype html><style>div{width:200px;height:200px;background:teal;view-transition-name:box}</style><div>a</div>'); await page.waitForTimeout(800);
  const out = await page.evaluate(async () => { document.startViewTransition(() => { document.querySelector('div').textContent = 'b'; }).finished.catch(() => {}); await new Promise((r) => setTimeout(r, 900));
    return new Promise((done) => { let n = 0; const f = () => { n++; requestAnimationFrame(f); }; requestAnimationFrame(f); setTimeout(() => done(n), 1000); }); });
  console.log((flags.join(' ') || 'no flags').padEnd(56), `${out} frames in the second after it`); await b.close();
}
