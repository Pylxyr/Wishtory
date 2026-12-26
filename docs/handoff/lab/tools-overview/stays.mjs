// where does somebody stay on the page but in another place, when another pool is chosen?
import { launch, open, settle } from './lib.mjs';
const b = await launch();
for (const [w, h] of [[2560, 1080], [3440, 1440], [5120, 1440], [3840, 1080], [1440, 2560], [1080, 1920]]) for (const game of ['genshin', 'star_rail', 'zenless']) {
  const { page, context } = await open(b, { width: w, height: h, game }); await settle(page, 1500);
  const at = () => page.evaluate(() => [...document.querySelectorAll('.stages .picture.visible img')].map((e) => { const r = e.getBoundingClientRect(); return [e.src.split('/').at(-1), Math.round(r.x), Math.round(r.y), Math.round(r.width)]; }));
  const ids = await page.evaluate(() => [...document.querySelectorAll('.strip [role=tab]')].map((e) => e.id)); const out = [];
  for (const from of ids) for (const to of ids) if (from !== to) { await page.evaluate((id) => document.getElementById(id).click(), from); await page.waitForTimeout(500); const a = await at(); await page.evaluate((id) => document.getElementById(id).click(), to); await page.waitForTimeout(500); const z = await at();
    const moved = a.filter(([n, x, y, wd]) => { const o = z.find((q) => q[0] === n); return o && (Math.abs(o[1] - x) > 2 || Math.abs(o[2] - y) > 2 || Math.abs(o[3] - wd) > 2); }); if (moved.length) out.push(`${from.slice(15)}>${to.slice(15)}: ${moved.map((m) => m[0]).join()}`); }
  console.log(w, h, game, out.slice(0, 4).join(' | ') || '-'); await (context ?? page).close?.();
}
await b.close();
