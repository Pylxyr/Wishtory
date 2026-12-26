import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/PoolStage.svelte', [
["  /* Its shape is decided here once, and everything on the stage asks for it. `--under`: the dial stands under the art and not\n     beside it. `--lines`: every banner has a line of its own. */\n", "  /* Its shape is decided once, here and for an upright window in `Overview`, and everything on the stage asks for it. `--under`: the\n     dial stands under the art and not beside it. `--lines`: every banner has a line of its own. */\n"],
["  @container stage (aspect-ratio < 0.8) { .shape { --lines: 1; } }\n", ""]]);
edit('e2e/overview.mjs', [["a window that is only low, and small windows that were zoomed in. */", "and small or low windows that were zoomed in. */"], ["[900, 480], [490, 800]", "[853, 360], [490, 800]"]]);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
const r = (x, y) => { if (!m.includes(x)) throw new Error(x); m = m.replace(x, () => y); };
r("  ['every pool of star_rail', O + 'PoolStage.svelte', '@container stage (aspect-ratio < 0.8) { .shape { --lines: 1; } }', ''],\n", "  ['every pool of star_rail', O + 'PoolStage.svelte', '@container page (width < 33rem) { .shape { --under: 1; --lines: 1; } }', ''],\n");
writeFileSync('e2e/out/mutate.mjs', m);
