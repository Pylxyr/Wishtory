import { readFileSync, writeFileSync } from 'node:fs';
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
m = m.replace("\n];\nconst UNIT", () => `,
  ['every pool of star_rail', O + 'Overview.svelte', '.upright .chosen { --under: 1; --lines: 1; }', '']
];
const UNIT`);
writeFileSync('e2e/out/mutate.mjs', m);
