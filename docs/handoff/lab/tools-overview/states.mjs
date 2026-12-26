// node states.mjs <tag> WxH [mode]   the hard states, one picture each
import { launch, open, settle, pool } from './lib.mjs';
import { misfits } from '../harness.mjs';
const [tag, size = '1920x1080', mode = 'dark', only = ''] = process.argv.slice(2), [width, height] = size.split('x').map(Number);
const S = {
  gweapon: ['genshin', { poolOf: { genshin: 'weapon' } }], gstandard: ['genshin', { poolOf: { genshin: 'standard' }, pullsToSpend: { 'genshin|812345678': 30 } }], gchron: ['genshin', { poolOf: { genshin: 'chronicled' } }],
  scone: ['star_rail', { poolOf: { star_rail: 'light_cone' } }], sstandard: ['star_rail', { poolOf: { star_rail: 'standard' } }],
  zweapon: ['zenless', { poolOf: { zenless: 'weapon' } }], zstandard: ['zenless', { poolOf: { zenless: 'standard' } }], zbangboo: ['zenless', { poolOf: { zenless: 'bangboo' } }],
  aether: ['genshin', { accountOf: { genshin: '700246813' }, poolOf: { genshin: 'weapon' }, pullsToSpend: { 'genshin|700246813': 60 } }],
  aetherc: ['genshin', { accountOf: { genshin: '700246813' } }],
  wise: ['zenless', {}, '', 'Wise'], none: ['genshin', {}, '?accounts=0'], nonez: ['zenless', {}, '?accounts=0'], zero: ['star_rail', {}, '?pulls=0'], one: ['genshin', {}, '?pulls=1'],
  six: ['zenless', {}, '?day=2026-09-01'], many: ['genshin', { pullsToSpend: { 'genshin|812345678': 1234 } }, '?pulls=50000'], off: ['zenless', {}, '', '', { art: false }],
  broken: ['genshin', {}, '', '', { init: () => { window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The database is locked.' }; } }; } }]
};
const b = await launch();
await pool(Object.entries(S).filter(([n]) => !only || only.split(',').includes(n)), 5, async ([name, [game, prefs, query = '', account, more = {}]]) => {
  const { context, page, errors } = await open(b, { width, height, still: true, query, prefs: { mode, ...prefs }, store: { 'wishtory.game': game }, ...more });
  if (account) { await page.getByRole('button', { name: 'Account' }).first().click(); await page.getByRole('menuitemradio', { name: new RegExp(account) }).click(); }
  await settle(page, 900);
  await page.screenshot({ path: `e2e/out/${tag}-${name}.png` });
  const wrong = [...await misfits(page, { oneScreen: width >= 960 && height >= 504 }), ...errors];
  if (wrong.length) console.log(`${name} ${size}: ${wrong.join(' | ')}`);
  await context.close();
});
await b.close();
