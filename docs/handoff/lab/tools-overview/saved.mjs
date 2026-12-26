// node saved.mjs tag   the numbers column with several saved amounts
import { launch, open, settle } from './lib.mjs';
const [tag = 'sv'] = process.argv.slice(2), b = await launch();
for (const scheme of ['dark', 'light']) for (const [game, uid] of [['genshin', '700000001'], ['star_rail', ''], ['zenless', '']]) {
  const { page, context } = await open(b, { width: 1920, height: 1080, scheme, store: { 'wishtory.game': game } }); await settle(page, 900);
  const f = page.getByRole('spinbutton', { name: 'Pulls saved' }).first(); await f.fill('20'); await page.waitForTimeout(900);
  await page.screenshot({ path: `e2e/out/${tag}-${game}-${scheme}.png`, clip: { x: 1400, y: 160, width: 500, height: 900 } }); await context.close();
}
await b.close();
