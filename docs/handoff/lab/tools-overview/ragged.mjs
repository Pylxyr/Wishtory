import { launch, open, settle } from './lib.mjs'; import { readFileSync } from 'node:fs';
const src = readFileSync('e2e/overview.mjs', 'utf8'), body = src.slice(src.indexOf("const ragged = "), src.indexOf('/** Also turned screens'));
const ragged = new Function(body + '; return ragged;')();
const b = await launch();
for (const [game, acc, size] of [['genshin', '700246813', [1366, 768]], ['star_rail', '', [1366, 768]], ['star_rail', '', [960, 504]], ['genshin', '', [640, 480]], ['zenless', '', [1366, 768]], ['genshin', '', [1080, 1920]]]) {
  const { page, context } = await open(b, { width: size[0], height: size[1], still: true, prefs: { ...(acc ? { accountOf: { [game]: acc }, poolOf: { [game]: 'weapon' } } : {}), pullsToSpend: { 'genshin|812345678': 62 } }, store: { 'wishtory.game': game } });
  await settle(page, 800); console.log(game, size.join('x'), JSON.stringify(await ragged(page))); await context.close(); }
await b.close();
