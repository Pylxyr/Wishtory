import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a.slice(0, 120)); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["/** Notes at every frame which places on the stage show neither a picture nor an emblem, and any picture of a wrong person. */",
 "/** Notes at every frame which places on the stage are not covered by pictures and emblems, those that leave them included; and how much. */"],
[`      const most = Math.max(0, ...[...art.querySelectorAll('.picture, .emblem')].map((one) => Number(getComputedStyle(one).opacity)));
      if (most < 0.4) holes.push(\`\${art.closest('.face').textContent.trim()} at \${Math.round(performance.now())}: \${most.toFixed(2)}\`);
`, `      const place = art.getBoundingClientRect(), over = ({ left, right }) => Math.min(right, place.right) - Math.max(left, place.left) > place.width / 2;
      const all = [...document.querySelectorAll('.stages .art')].filter((one) => over(one.getBoundingClientRect())).flatMap((one) => [...one.querySelectorAll('.picture, .emblem')]);
      const covered = 1 - all.reduce((through, one) => { const { opacity, visibility } = getComputedStyle(one); return through * (visibility === 'hidden' ? 1 : 1 - Number(opacity)); }, 1);
      if (covered < 0.7) holes.push(\`\${art.closest('.face').textContent.trim()} at \${Math.round(performance.now())}: \${covered.toFixed(2)}\`);
`],
["    const moving = () => [...document.querySelectorAll('#pool-stage .picture')].flatMap((one) => one.getAnimations());\n",
 "    const moving = () => [...document.querySelectorAll('.stages .picture')].flatMap((one) => one.getAnimations());\n"],
["fades = all.filter((one) => one.transitionProperty === 'opacity').length;", "fades = all.filter((one) => one.effect.getKeyframes().some((key) => 'opacity' in key)).length;"],
["  const visit = async (name) => { await pool(page, name).click(); await sleep(50); await settled(page); };\n  await visit('Weapon');\n", "  const visit = async (name) => { await pool(page, name).click(); await sleep(50); await settled(page); };\n  await visit('Weapon');\n"],
["  await visit('Character');\n  await sleep(50);\n  await settled(page);\n  const seen = await page.evaluate(async () => {\n", "  // These two stand in the same place.\n  await visit('Chronicled');\n  await visit('Standard');\n  const seen = await page.evaluate(async () => {\n"],
[`    document.getElementById('pool-stage-tab-weapon').click();
    await until('the next picture comes', () => place.querySelector('.picture.visible.thing'));
    const comes = place.querySelector('.picture.visible.thing');
`, `    document.getElementById('pool-stage-tab-chronicled').click();
    const next = () => [...place.querySelectorAll('.picture.visible')].find((one) => one !== was);
    await until('the next picture comes', next);
    const comes = next();
`]]);
let c = readFileSync('e2e/overview.mjs', 'utf8'); const i = c.indexOf('turns round where it is'), j = c.indexOf("document.getElementById('pool-stage-tab-character').click();\n    await until('it comes back'", i);
if (j < 0) throw new Error('back'); c = c.slice(0, j) + c.slice(j).replace('pool-stage-tab-character', 'pool-stage-tab-standard'); writeFileSync('e2e/overview.mjs', c);
