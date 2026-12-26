// node gate.mjs   what the items of the gate ask for, measured on the page: every game, dark and light, three sizes
import { launch, open, settle } from './lib.mjs';
const b = await launch(), sum = {};
const add = (k, v) => { (sum[k] ??= new Map()).set(v, (sum[k].get(v) ?? 0) + 1); };
for (const game of ['genshin', 'star_rail', 'zenless']) for (const scheme of ['dark', 'light']) for (const [width, height] of [[1366, 768], [2560, 1080], [1080, 1920]]) {
  const { page, context } = await open(b, { width, height, scheme, store: { 'wishtory.game': game }, prefs: { pullsToSpend: { 'genshin|812345678': 62, 'zenless|1012345678': 140 } } });
  await settle(page, 1800);
  const r = await page.evaluate(() => {
    const root = document.querySelector('.overview'), out = [], put = (k, v) => out.push([k, String(v)]);
    for (const e of root.querySelectorAll('*')) {
      if (!e.checkVisibility({ opacityProperty: true })) continue;
      const own = [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
      for (const part of ['', '::before', '::after']) {
        const s = getComputedStyle(e, part); if (part && s.content === 'none') continue;
        const where = (e.className?.baseVal ?? e.className ?? '').toString().replace(/svelte-\w+/g, '').trim() + part;
        if (/gradient/.test(s.backgroundImage)) put('gradient', where);
        if (/gradient/.test(s.maskImage)) put('gradient mask', where);
        if (s.boxShadow !== 'none') put('shadow', where + ' ' + s.boxShadow.slice(0, 60));
        if (s.backdropFilter && s.backdropFilter !== 'none') put('backdrop-filter', where);
        if (s.filter !== 'none') put('filter', where + ' ' + s.filter);
        if (s.backgroundClip === 'text') put('text clip', where);
        if (s.borderRadius !== '0px') put('radius', s.borderRadius);
        const d = s.transitionDuration.split(', '), p = s.transitionProperty.split(', ');
        p.forEach((name, i) => { const t = d[i % d.length]; if (t !== '0s') put('transition', name + ' ' + t); });
        if (s.animationName !== 'none') put('animation', s.animationName + ' ' + s.animationDuration + ' x' + s.animationIterationCount);
      }
      if (own) {
        const s = getComputedStyle(e), range = document.createRange(); range.selectNodeContents(e);
        const lines = new Set([...range.getClientRects()].map((q) => Math.round(q.top / 4))).size;
        put('family', s.fontFamily.split(',')[0]); put('weight', s.fontWeight); put('size', s.fontSize); put('leading', (parseFloat(s.lineHeight) / parseFloat(s.fontSize)).toFixed(2));
        if (s.letterSpacing !== 'normal') put('tracking', s.letterSpacing); if (s.textTransform !== 'none') put('transform', s.textTransform);
        if (lines > 1 && s.textAlign === 'center') put('centred lines', e.textContent.trim().slice(0, 50));
        const per = e.textContent.trim().length / lines; if (per > 65) put('long line', per.toFixed(0) + ' ' + e.textContent.trim().slice(0, 40));
        if (/\p{Extended_Pictographic}/u.test(e.textContent.replace(/[★✦]/g, ''))) put('emoji', e.textContent.trim().slice(0, 40));
        if (/[—·]/.test(e.textContent)) put('dash or dot', e.textContent.trim().slice(0, 50));
      }
      if (e.tagName === 'IMG' && !e.hasAttribute('alt')) put('no alt', e.src);
      if (e.matches('button, a, [role=button], [role=tab]')) { put('control', e.tagName + ' ' + (e.getAttribute('role') ?? '')); const q = e.getBoundingClientRect(); if (!(e.textContent.trim() || e.ariaLabel)) put('no name', e.outerHTML.slice(0, 80)); if (q.width < 24 || q.height < 24) put('small target', e.textContent.trim().slice(0, 30) + ` ${q.width | 0}x${q.height | 0}`); }
      else if (getComputedStyle(e).cursor === 'pointer' && !e.closest('button, a, [role=tab]') && !e.querySelector('button, a')) put('pointer without control', e.className);
      if (e.matches('input')) put('input name', e.labels?.[0]?.textContent.trim() ?? e.ariaLabel ?? 'NONE');
      if (e.tabIndex > 0) put('tabindex', e.tabIndex);
      if (/^H\d$/.test(e.tagName)) put('heading', e.tagName);
    }
    for (const t of ['main', 'nav', 'header', 'footer', 'aside', 'h1']) put('landmark ' + t, document.querySelectorAll(t).length);
    put('lang', document.documentElement.lang);
    return out;
  });
  for (const [k, v] of r) add(k, v);
  await context.close();
}
for (const [k, m] of Object.entries(sum).sort()) console.log(k.padEnd(24), [...m].sort((x, y) => y[1] - x[1]).slice(0, 12).map(([v, n]) => `${v} (${n})`).join(' | '));
await b.close();
