import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/Numbers.svelte', [
["--last: 5.15rem; display: grid;", "--last: 5.15rem; --wide: minmax(0, 20.5rem); display: grid;"],
["  .aside .says { min-height: 0; }\n", "  .aside { --wide: auto; }\n  .aside .says { min-height: 0; }\n"],
["minmax(0, 20.5rem); justify-content: center; align-items: center; gap: var(--space-6); height: auto; --last: 5.15rem; }\n    .numbers.aside { grid-template-columns: minmax(0, var(--dial)) auto; }\n", "var(--wide); justify-content: center; align-items: center; gap: var(--space-6); height: auto; }\n"],
["/* the marks need a line of their own there */\n", "/* the marks need a line of their own there */\n  @container style(--under: 1) { .numbers { --last: 5.15rem; } }\n"]]);
edit('e2e/overview.mjs', [
["  check(`the dial and the pulls saved stay where they are when the pool changes, in ${width} by ${height}`", "}\nfor (const [width, height] of [[1366, 768], [1440, 900], [960, 1008]]) {\n  check(`the dial and the pulls saved stay where they are when the pool changes, in ${width} by ${height}`"],
["  assert.deepEqual(await who(page), ['Anastasya', 'Danica']);\n  await says(page, /^under a minute left", "  assert.deepEqual(await who(page), ['Anastasya', 'Danica']);\n  const places = () => strip(page).getByRole('tab').evaluateAll((all) => all.map((tab) => [tab.offsetLeft, tab.offsetWidth].join())), before = await places();\n  await says(page, /^under a minute left"],
["  await says(page, 'Your last 5★ here, after 67 pulls');\n", "  assert.deepEqual(await places(), before, 'no tab moves away from the pointer');\n  await says(page, 'Your last 5★ here, after 67 pulls');\n"]]);
