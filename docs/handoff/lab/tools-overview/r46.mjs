import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
[`  /** How high what one sees of somebody is; of the file of a weapon most is empty, and a figure keeps its proportions. */
  const drawn = (art) => {
    const img = art.querySelector('.visible img'), shape = img?.parentElement.classList;
    if (shape?.contains('thing')) return img.clientHeight * (img.style.getPropertyValue('--box-high') || 1);
    if (shape?.contains('figure')) return Math.min(img.clientHeight, (img.clientWidth * img.naturalHeight) / img.naturalWidth);
    return art.querySelector('.painting.visible, .emblem, .visible')?.clientHeight ?? 0;
  };
  for (const figures of document.querySelectorAll('#page .figures')) {
    const share = Math.max(...[...figures.querySelectorAll('.art')].map((art) => drawn(art) / art.clientHeight));
    if (share < 0.5) wrong.push(\`the art of "\${figures.querySelector('.who')?.textContent}" is \${share.toFixed(2)} of the height it has\`);
  }
`, `  /** How much of the place of somebody is empty above what one sees. Of the file of a weapon most is empty, and a figure keeps its proportions. */
  const sky = (art) => {
    const img = art.querySelector('.visible img'), shape = img?.parentElement.classList, high = art.clientHeight;
    if (shape?.contains('thing')) return 1 - (img.clientHeight * (img.style.getPropertyValue('--box-high') || 1)) / high;
    if (shape?.contains('figure')) return 1 - Math.min(img.clientHeight, (img.clientWidth * img.naturalHeight) / img.naturalWidth) / high;
    const seen = art.querySelector('.painting.visible, .printed.visible, .emblem');
    return seen ? (seen.getBoundingClientRect().top - art.getBoundingClientRect().top) / high : 1;
  };
  for (const figures of document.querySelectorAll('#page .figures')) {
    const empty = Math.min(...[...figures.querySelectorAll('.art')].map(sky));
    if (empty > 0.5) wrong.push(\`over "\${figures.querySelector('.who')?.textContent}" \${empty.toFixed(2)} of the stage is empty\`);
  }
`],
["/** Everything that is wrong with the page as it stands in a window of this size. */\nconst faults = async (page, size, oneScreen = onScreen(size)) => [...await misfits(page, { oneScreen }), ...await ragged(page), ...await cramped(page, size)];\n",
`/** Everything that is wrong with the page in a window of this size, once all that is still on its way has had the time to come. */
async function faults(page, size, oneScreen = onScreen(size)) {
  for (let tries = 0; ; tries++) {
    const found = [...await misfits(page, { oneScreen }), ...await ragged(page), ...await cramped(page, size)];
    if (!found.length || tries === 20) return found;
    await sleep(100);
  }
}
`]]);
edit('src/lib/ui/Art.svelte', [
["  /* A small picture would blur if it were stretched to fill the place, so the emblem does that around it. Both stand on the\n     ground as well: in a high place a picture in the middle would leave its name far below. */\n  .emblem, .small { --emblem: min(88cqw, 88cqh, 34rem); }\n  .emblem { position: absolute; inset: auto 0 0; margin: 0 auto; width: var(--emblem); aspect-ratio: 1; }\n  .small img { inset: auto 0 calc(var(--emblem) * 0.19);",
 "  /* A small picture would blur if it were stretched to fill the place, so the emblem does that around it. Both stand in the middle\n     of the height that a figure would fill: at its feet they would leave the stage empty above them. */\n  .emblem, .small { --emblem: min(88cqw, 88cqh, 34rem); --ground: calc((min(100cqh, var(--stretch, 1.8) * 100cqw) - var(--emblem)) / 2); }\n  .emblem { position: absolute; inset: auto 0 var(--ground); margin: 0 auto; width: var(--emblem); aspect-ratio: 1; }\n  .small img { inset: auto 0 calc(var(--ground) + var(--emblem) * 0.19);"]]);
