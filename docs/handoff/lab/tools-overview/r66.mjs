import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/Numbers.svelte', [["  .aside { --wide: auto; }\n", ""], [" --wide: minmax(0, 20.5rem);", ""], ["minmax(0, var(--dial)) var(--wide);", "minmax(0, var(--dial)) minmax(0, 20.5rem);"]]);
edit('src/features/overview/PoolTab.svelte', [["gap: 1rem var(--tab-inner, var(--space-3));", "column-gap: var(--tab-inner, var(--space-3));"], ["gap: inherit; height: 100%;", "column-gap: inherit; height: 100%;"], ["gap: 1rem var(--space-3);", "column-gap: var(--space-3);"]]);
edit('e2e/overview.mjs', [["of [[1366, 768], [1440, 900], [960, 1008]]) {\n  check(`the dial and", "of [[1100, 760], [1366, 768], [1440, 900], [960, 1008]]) {\n  check(`the dial and"]]);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
m = m.replace(/ {2}\['fits every window', O \+ 'PoolTab.svelte', "gap: 1rem.*\n/, '').replace(/ {2}\['fits every window', O \+ 'Numbers.svelte', " {2}\.aside.*\n/, '').replace("['fits every window', O + 'Numbers.svelte', \"  @container stage (width < 68.5rem)", "['stay where they are', O + 'Numbers.svelte', \"  @container stage (width < 68.5rem)").replace('"--wide: minmax(0, 20.5rem);", \'--wide: auto;\'', '"minmax(0, var(--dial)) minmax(0, 20.5rem);", "minmax(0, var(--dial)) auto;"');
writeFileSync('e2e/out/mutate.mjs', m);
