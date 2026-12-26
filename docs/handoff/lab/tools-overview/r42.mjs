import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["/** What is no overflow but not right either: art without room to be seen, in rem, a dial whose words reach into its ticks, and a\n * strip that needs a second row on a screen. */\nconst cramped = (page, [width]) => page.evaluate((oneRow) => {",
 "/** What is no overflow but not right either: art without room to be seen, or in a strip with nothing but sky above it, a name wider\n * than the place of its figure, a dial that is small beside its words or has them in its ticks, and tabs in two rows on a screen. */\nconst cramped = (page, size) => page.evaluate((screen) => {"],
["  if (least < 12) wrong.push(`the art is only ${least.toFixed(1)} rem high`);\n",
 `  if (least < 12) wrong.push(\`the art is only \${least.toFixed(1)} rem high\`);
  for (const face of document.querySelectorAll('#pool-stage .face')) {
    const place = face.querySelector('.place').getBoundingClientRect(), name = face.querySelector('.who'), words = document.createRange();
    if (place.height > 3 * place.width) wrong.push(\`the art has a place of \${(place.width / rem).toFixed(1)} by \${(place.height / rem).toFixed(1)} rem\`);
    if (!name) continue;
    words.selectNodeContents(name);
    const wide = words.getBoundingClientRect().width;
    if (wide > place.width) wrong.push(\`"\${name.textContent}" is \${(wide / place.width).toFixed(2)} times as wide as the place of its figure\`);
  }
  const main = document.querySelector('#pool-stage .dial[role=img]')?.getBoundingClientRect().width / rem;
  if (screen && main < 10) wrong.push(\`the dial is only \${main.toFixed(1)} rem wide\`);
`],
["  if (oneRow && rows > 1)", "  if (screen && rows > 1)"],
["}, width >= 960);\n", "}, onScreen(size));\n"],
["const faults = async (page, size) => [...await misfits(page, { oneScreen: oneScreen(size) }), ...await ragged(page), ...await cramped(page, size)];\n",
 "const faults = async (page, size, oneScreen = onScreen(size)) => [...await misfits(page, { oneScreen }), ...await ragged(page), ...await cramped(page, size)];\n"],
["/** Also turned screens of 1440p and 4K, and small windows that were zoomed in. */\nconst WINDOWS = [...SIZES, [1440, 2560], [2160, 3840], [490, 800], [320, 240]];\nconst oneScreen = ([width, height]) => width >= 960 && height >= 504;\n",
 "/** Also turned screens of 1440p and 4K, a window that is only low, the width of a phone, and small windows that were zoomed in. */\nconst WINDOWS = [...SIZES, [1440, 2560], [2160, 3840], [900, 480], [390, 844], [490, 800], [320, 240]];\n"],
["        wrong.push(...(await faults(page, size)).map((line) => `${size.join('x')}, pool ${i + 1}: ${line}`));",
 "        // The smallest window shows two people, their dial and what it says without scrolling.\n        const whole = onScreen(size) || (size[0] === 640 && await stage(page).locator('.face').count() < 3);\n        wrong.push(...(await faults(page, size, whole)).map((line) => `${size.join('x')}, pool ${i + 1}: ${line}`));"],
["/** What is no overflow but not right either:", "/** From here up nothing on the page needs scrolling. */\nconst onScreen = ([width, height]) => width >= 960 && height >= 504;\n\n/** What is no overflow but not right either:"]
]);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
const r = (x, y) => { if (!m.includes(x)) throw new Error(x); m = m.replace(x, () => y); };
r("['a window that is dragged', O + 'PoolStage.svelte', '--art:", "['every pool of star_rail', O + 'PoolStage.svelte', '--art:");
r("['a window that is dragged', O + 'Overview.svelte', 'height: 100%; min-height: 21rem;'", "['every pool of star_rail', O + 'Overview.svelte', 'height: 100%; min-height: 21rem;'");
r("['a window that is dragged', O + 'Numbers.svelte', '@container stage (height < 48rem)", "['every pool of genshin', O + 'Numbers.svelte', '@container stage (height < 48rem)");
r("['a change of game has little', O + 'Figures.svelte'", "['a game that was open before', O + 'Figures.svelte'");
writeFileSync('e2e/out/mutate.mjs', m);
