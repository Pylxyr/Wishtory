import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a.slice(0, 120)); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/leave.ts', [
["  const stood = places().map((art) => copyOf(art, floor, ground)), opens = !stood.some(({ art, parts }) => parts.length || art.querySelector('.picture'));\n  return () => {\n    if (opens) return;\n", "  const stood = places().map((art) => copyOf(art, floor, ground));\n  return () => {\n"]]);
edit('e2e/overview.mjs', [["check('a change in the very moment the last one comes carries", `check('whoever was here before is there at once when the game comes back', { width: 1360, pictures: true }, async (page) => {
  await settled(page);
  const go = (name) => page.getByRole('button', { name }).click();
  await go('Honkai: Star Rail');
  await becomes(() => seen(page).then((all) => all.includes(PEOPLE[0])), false);
  await settled(page);
  await page.evaluate(() => {
    window.__first = null;
    const look = () => {
      const all = [...document.querySelectorAll('#pool-stage .picture.visible')].filter((one) => /Anastasya|Danica/.test(one.querySelector('img').src));
      if (all.length === 2) window.__first = all.map((one) => getComputedStyle(one).opacity); else requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await go('Genshin Impact');
  await becomes(() => page.evaluate(() => window.__first), ['1', '1']);
});

check('a change in the very moment the last one comes carries`]]);
edit('e2e/out/mutate.mjs', [["  ['fades in', U + 'leave.ts', '    if (opens) return;', ''],\n", "  ['whoever was here before', U + 'Art.svelte', 'known: url === known || (', 'known: ('],\n"]]);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8'); m = m.replace(/ {2}\['in the very moment'.*\n/, "  ['in the very moment', U + 'leave.ts', \"    for (const art of now) if (!stayed.has(art))\", '    if (gone.some((one) => one.parts.length)) for (const art of now) if (!stayed.has(art))'],\n"); writeFileSync('e2e/out/mutate.mjs', m);
