// node shell.mjs [css...]   first visit to Star Rail in a fresh profile: every pipeline built, how long, with rules of the shell replaced
import { launch } from './lib.mjs';
const V = {
  base: '',
  cut: '.cut::before { background: var(--surface) !important; }',
  tabs: '[role=tab]::after { background-image: none !important; }',
  bar: 'header::before { background: none !important; }',
  all: '.cut::before { background: var(--surface) !important; } [role=tab]::after { background-image: none !important; } header::before { background: none !important; }'
};
for (const [name, css] of Object.entries(V)) for (let run = 0; run < 2; run++) {
  const b = await launch({ headless: false, args: ['--window-size=1920,1080', '--window-position=0,0'] });
  const page = await (await b.newContext({ viewport: null })).newPage();
  await page.addInitScript(() => { const w = window.__m = { frames: [], on: 0 }; let last = 0; const tick = () => { const now = performance.now(); if (w.on && now - last > 25) w.frames.push([Math.round(last - w.on), Math.round(now - last)]); last = now; requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
  await page.goto('http://127.0.0.1:1483/'); await page.locator('#page[aria-busy=false]').waitFor(); if (css) await page.addStyleTag({ content: css }); await page.waitForTimeout(4000);
  const out = [];
  for (const g of [2, 3, 1]) {
    await b.startTracing(page, { categories: ['gpu', 'gpu.dawn', 'disabled-by-default-gpu.dawn'] });
    await page.evaluate(() => { window.__m.frames = []; window.__m.on = performance.now(); }); await page.keyboard.press(`Control+${g}`); await page.waitForTimeout(1600);
    const frames = await page.evaluate(() => { const f = window.__m.frames; window.__m.on = 0; return f; });
    const t = JSON.parse(await b.stopTracing()).traceEvents.filter((e) => e.name === 'CreatePipelineAsyncEvent::InitializeImpl' && e.dur > 5000).map((e) => `${Math.round(e.dur / 1000)} ${e.args.label.replace(/^RP\([^+]*\+ /, '').slice(0, 70)}`);
    out.push(`  game ${g} frames ${JSON.stringify(frames)}\n${t.map((x) => '      ' + x).join('\n')}`);
  }
  console.log(`== ${name} ${run}\n${out.join('\n')}`); await b.close();
}
