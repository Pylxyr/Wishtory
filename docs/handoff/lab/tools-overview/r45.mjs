import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["art without room to be seen, or in a strip with nothing but sky above it, a name wider\n", "art without room to be seen, or with nothing but sky over it, a name wider\n"],
["  for (const face of document.querySelectorAll('#page .face')) {\n    const place = face.querySelector('.place').getBoundingClientRect(), name = face.querySelector('.who'), words = document.createRange();\n    if (place.height > 3 * place.width) wrong.push(`the art has a place of ${(place.width / rem).toFixed(1)} by ${(place.height / rem).toFixed(1)} rem`);\n    if (!name) continue;\n",
`  /** How high what one sees of somebody is; of the file of a weapon most is empty, and a figure keeps its proportions. */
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
  for (const face of document.querySelectorAll('#page .face')) {
    const place = face.querySelector('.place').getBoundingClientRect(), name = face.querySelector('.who'), words = document.createRange();
    if (!name) continue;
`]]);
