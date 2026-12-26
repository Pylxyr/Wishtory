// node var.mjs <tag> <game> WxH mode pool "css1" "css2"...   the same page under several style overrides
import { launch, open, settle } from './lib.mjs';
const [tag, game, size, mode, which, ...css] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const b = await launch();
await Promise.all(css.map(async (rules, i) => {
  const { page } = await open(b, { width, height, still: true, prefs: { mode, poolOf: { [game]: which } }, store: { 'wishtory.game': game } });
  if (rules) await page.addStyleTag({ content: rules });
  await settle(page, 900);
  await page.screenshot({ path: `e2e/out/${tag}-${i}.png` });
}));
await b.close();
