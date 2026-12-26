import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replaceAll(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["/** What stands in each place of the chosen stage: the picture that is seen (\"full/danica.png\")", "/** What stands in each place of the chosen stage: the picture that is seen (\"ui/UI_Gacha_AvatarImg_Danica.png\")"],
["const PEOPLE = ['full/anastasya.png', 'full/danica.png'], THINGS = ['weapons/silverdawn.png', 'weapons/torrents_of_spring.png'];",
 "const PEOPLE = ['ui/UI_Gacha_AvatarImg_Anastasya.png', 'ui/UI_Gacha_AvatarImg_Danica.png'];\nconst THINGS = ['ui/UI_Gacha_EquipIcon_Bow_Ullr.png', 'ui/UI_Gacha_EquipIcon_Claymore_Anchor.png'];"],
["while (late && /full/.test(url)) await sleep(20)", "while (late && /AvatarImg/.test(url)) await sleep(20)"],
["pictures: (url) => !/full\\/danica/.test(url) }", "pictures: (url) => !/AvatarImg_Danica/.test(url) }"],
["[PEOPLE[0], 'characters/danica.png']", "[PEOPLE[0], 'full/danica.png']"],
["// ---- Time ----\n", `const engines = { width: 1360, pictures: true, ...at('zenless'), prefs: { poolOf: { zenless: 'weapon' } } };
/** How much of each print on the stage has ink, from 0 to 1. */
const ink = (page) => stage(page).locator('.picture.visible canvas').evaluateAll((all) => all.map((canvas) => {
  const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
  return data.filter((v, i) => i % 4 === 3 && v > 0).length / (canvas.width * canvas.height);
}));
check('a small picture is not stretched: it stands in front of a print of itself that is sharp at every size', engines, async (page) => {
  const prints = async () => { const all = await ink(page); return all.length === 2 && all.every((share) => share > 0.1 && share < 0.95); };
  await becomes(prints, true);
  for (const [width, height] of [[1360, 900], [2560, 1440]]) {
    await page.setViewportSize({ width, height });
    await becomes(() => stage(page).locator('.picture canvas').evaluateAll((all) => all.every((one) => one.width === Math.round(one.clientWidth * devicePixelRatio))), true);
    assert.equal(await prints(), true);
    const large = await stage(page).locator('.picture img').evaluateAll((all) => Math.max(...all.map((img) => img.clientWidth / img.naturalWidth)));
    assert.ok(large <= 2, \`it is shown at \${large.toFixed(1)} times its size\`);
  }
});

check('a small picture whose colours cannot be read has the emblem behind it', { ...engines, mock: () => {
  CanvasRenderingContext2D.prototype.getImageData = () => { throw new DOMException('The canvas has been tainted by cross-origin data.', 'SecurityError'); };
} }, async (page) => {
  await becomes(async () => (await seen(page)).every((one) => /^zzz\\/Weapon_S_\\d+\\.png$/.test(one)), true);
  await becomes(() => stage(page).locator('.emblem').count(), 2);
  assert.equal(await stage(page).locator('canvas').count(), 0);
});

// ---- Time ----
`]]);
