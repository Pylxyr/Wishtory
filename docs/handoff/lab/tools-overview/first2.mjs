import { launch, open, settle, pool } from './lib.mjs';
const b = await launch(), jobs = [];
const push = (name, o) => jobs.push({ name, o });
const over = (game, extra = {}) => ({ store: { 'wishtory.game': game, 'wishtory.page': 'overview', ...extra } });
for (const g of ['genshin', 'star_rail', 'zenless']) push(`none-${g}`, { ...over(g), query: '?accounts=0' });
push('zero', { ...over('genshin'), query: '?pulls=0' }); push('one', { ...over('genshin'), query: '?pulls=1' });
push('one-star', { ...over('star_rail'), query: '?pulls=1' });
push('many', { ...over('star_rail'), query: '?day=2026-09-01' }); push('many-z', { ...over('zenless'), query: '?day=2026-09-01' });
push('aether', { ...over('genshin'), prefs: { accountOf: { genshin: '700246813' } } });
push('aether-w', { ...over('genshin'), prefs: { accountOf: { genshin: '700246813' }, poolOf: { genshin: 'weapon' } } });
push('wise', { ...over('zenless'), prefs: { accountOf: { zenless: '1300112233' } } , wise: true });
push('hsr2', { ...over('star_rail'), prefs: { accountOf: { star_rail: '801357924' } } });
const size = process.argv[2]?.split('x').map(Number) ?? [1920, 1080], tag = process.argv[3] ?? 'f';
await pool(jobs, 6, async ({ name, o }) => {
  const { context, page, errors } = await open(b, { width: size[0], height: size[1], still: true, ...o });
  if (o.wise) { await page.evaluate(async () => { const { session, library } = await import('/src/lib/state/index.ts'); await session.pickAccount(library.accounts.find((a) => a.nickname === 'Wise').uid); }); }
  await settle(page, 900);
  await page.screenshot({ path: `e2e/out/${tag}-${name}.png` });
  if (errors.length) console.log(name, errors);
  await context.close();
});
await b.close();
