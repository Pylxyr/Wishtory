import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = c.indexOf('// ---- Keyboard, screen reader, no animations ----'), b = c.indexOf('// A change of game has the time of one frame'), k = c.indexOf("check('the keyboard alone reaches");
const part = c.slice(a, b);
c = c.slice(0, a) + '// ---- No standstill ----\n\n' + c.slice(b, k) + part + c.slice(k);
writeFileSync('e2e/overview.mjs', c);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
const r = (x, y) => { if (!m.includes(x)) throw new Error(x); m = m.replace(x, () => y); };
r("'const PATIENCE = 800;', 'const PATIENCE = 60000;'", "'const PATIENCE = 400;', 'const PATIENCE = 800;'");
r("U + 'Art.svelte', '    keep(url);\\n', ''],", "U + 'ahead.ts', 'kept.set(url, held);', ''],");
r("\n];\nconst UNIT", `,
  ['what is on the stage comes first', O + 'Overview.svelte', '[chosen, ...tabs.keys()]', '[chosen]'],
  ['what is on the stage comes first', O + 'Overview.svelte', '[chosen, ...tabs.keys()]', '[...tabs.keys()].reverse()'],
  ['what is on the stage comes first', U + 'ahead.ts', 'if (await prepare(url, large)) pictures.loaded(url);', 'if (void prepare(url, large) ?? true) pictures.loaded(url);'],
  ['how long a banner still runs', O + 'words.ts', 'const label = momentLabel(end)', 'const label = momentLabel(end + 7_200_000)'],
  ['the saved pulls of an account', O + 'Numbers.svelte', 'saved={title ? 0 : saved ?? 0}', ''],
  ['the saved pulls of an account', O + 'Numbers.svelte', 'sureWords(plan, saved)', 'sureWords(plan, null)'],
  ['a wide window', O + 'Overview.svelte', 'room = roomBefore = { width, height };', 'setTimeout(() => { room = roomBefore = { width, height }; }, 40);'],
  ['every pool of zenless', O + 'Figures.svelte', '@container stage (height < 27rem) and (width < 40rem) { .until { display: none; } }', '']
];
const UNIT`);
r("\n];\nconst only", `,
  ['src/lib/domain/dial.ts', 'near: pity !== null && i >= spent', 'near: i >= spent'],
  ['src/lib/domain/dial.ts', 'i < spent + saved', 'i < saved'],
  [U + 'dial-shapes.ts', "soft ? 'near soft' : 'near'", "'near'"],
  [O + 'words.ts', "return more ? \`At least", "return true ? \`At least"],
  [O + 'words.ts', "ms < DAY ? duration(ms) :", "false ? duration(ms) :"],
  [O + 'words.ts', "['today', 'tomorrow']", "['today']"]
];
const only`);
writeFileSync('e2e/out/mutate.mjs', m);
