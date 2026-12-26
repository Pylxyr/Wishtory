import { launch, open, settle } from './lib.mjs';
const [out = 'proto', mode = 'dark', size = '2560x1440'] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch(), { page } = await open(b, { width, height, still: true, prefs: { mode, poolOf: { zenless: 'weapon' } }, store: { 'wishtory.game': 'zenless' } });
await settle(page, 1200);
await page.evaluate(async () => {
  for (const art of document.querySelectorAll('.art')) {
    const img = art.querySelector('.small img'); if (!img) continue;
    const src = new Image(); src.crossOrigin = 'anonymous'; src.src = img.src; await src.decode();
    const N = 46, c = new OffscreenCanvas(N, N), g = c.getContext('2d', { willReadFrequently: true });
    g.imageSmoothingQuality = 'high'; g.drawImage(src, 0, 0, N, N); const d = g.getImageData(0, 0, N, N).data;
    const w = Math.min(art.clientHeight * 1.0, art.clientWidth * 1.12), dpr = devicePixelRatio, cv = document.createElement('canvas');
    cv.width = cv.height = Math.round(w * dpr); cv.style.cssText = `position:absolute;left:50%;bottom:0;width:${w}px;height:${w}px;translate:-50%;`;
    const p = cv.getContext('2d'), cell = cv.width / N;
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
      const i = (y * N + x) * 4, a = d[i + 3] / 255; if (a < 0.25) continue;
      const lum = (d[i] * 0.3 + d[i + 1] * 0.59 + d[i + 2] * 0.11) / 255, r = cell * (0.16 + 0.42 * Math.sqrt(lum)) * a;
      p.fillStyle = `rgb(${d[i]},${d[i + 1]},${d[i + 2]})`; p.beginPath(); p.arc((x + 0.5 + (y % 2 ? 0.25 : -0.25)) * cell, (y + 0.5) * cell, r, 0, 7); p.fill();
    }
    cv.style.opacity = 0.5;
    art.prepend(cv); art.querySelector('.emblem')?.remove();
    const s = Math.min(art.clientWidth * 0.5, 290); img.style.cssText += `width:${s}px;inset:auto 0 0;margin:0 auto;`;
  }
});
await page.waitForTimeout(300); await page.screenshot({ path: `${out}.png` }); await b.close();
