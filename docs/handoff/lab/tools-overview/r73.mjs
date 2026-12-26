import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a.slice(0, 120)); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["  const img = picture.querySelector('img'), { x, y, width } = img.getBoundingClientRect();\n  return strength > 0.02 ? [{ who: img.src.split('/').at(-1), x: Math.round(x), y: Math.round(y), width: Math.round(width), strength }] : [];\n",
 "  const img = picture.querySelector('img'), { x, y, width } = img.getBoundingClientRect(), frame = picture.getBoundingClientRect();\n  return strength > 0.02 ? [{ who: img.src.split('/').at(-1), x, y, width, left: frame.x, right: frame.right, top: frame.y, strength }] : [];\n"],
["['x', 'y', 'width'].every(", "['x', 'y', 'width', 'left', 'right', 'top'].every("],
["`${whose} at ${x}, ${y}`", "`${whose} at ${Math.round(x)}, ${Math.round(y)}`"],
["['star_rail', [1080, 1920], 'character', 'weapon']]) {\n  check(`nobody moves", "['genshin', [5120, 1440], 'character', 'weapon'], ['star_rail', [1080, 1920], 'character', 'weapon']]) {\n  check(`nobody moves"],
// changing back, also where both stand in the same place
["const rightAndWhole = async (page) => {\n  await becomes(() => seen(page), PEOPLE);\n  await becomes(() => stage(page).locator('.picture').count(), 2);\n  await becomes(() => stage(page).locator('.picture').evaluateAll((all) => all.map((one) => getComputedStyle(one).opacity)), ['1', '1']);\n",
 "const rightAndWhole = async (page, right) => {\n  await becomes(() => seen(page), right);\n  await becomes(() => stage(page).locator('.picture').evaluateAll((all) => all.map((one) => getComputedStyle(one).opacity)), right.map(() => '1'));\n"],
["const weapons = host(/Gacha_EquipIcon/);\ncheck('a picture that changes back before the next one has come is the right one and leaves no hole', { width: 1360, pictures: weapons.pictures }, async (page) => {\n  await becomes(() => seen(page), PEOPLE);\n",
 "/** From one pool to another and back: from one whose pictures stand elsewhere, and from one whose picture stands in the same place. */\nconst PAIRS = [['character', 'weapon', PEOPLE], ['standard', 'chronicled', ['ui/UI_Gacha_AvatarImg_Mona.png']]];\nfor (const [from, to, right] of PAIRS) {\nconst next = host(to === 'weapon' ? /Gacha_EquipIcon/ : /AvatarImg_Mizuki/);\ncheck(`a picture that changes back before the next one has come is the right one and leaves no hole, ${to}`, { width: 1360, pictures: next.pictures, prefs: { poolOf: { genshin: from } } }, async (page) => {\n  await becomes(() => seen(page), right);\n"],
["  await pool(page, 'Weapon').click();\n  await sleep(100);\n  await pool(page, 'Character').click();\n  weapons.held = null;\n  await rightAndWhole(page);\n",
 "  const go = (name) => page.evaluate((one) => document.getElementById(`pool-stage-tab-${one}`).click(), name);\n  await go(to);\n  await sleep(100);\n  await go(from);\n  next.held = null;\n  await rightAndWhole(page, right);\n"],
["check('a picture that changes back while the next one fades in is the right one and leaves no hole', { width: 1360, pictures: true }, async (page) => {\n  await becomes(() => seen(page), PEOPLE);\n",
 "check(`a picture that changes back while the next one fades in is the right one and leaves no hole, ${to}`, { width: 1360, pictures: true, prefs: { poolOf: { genshin: from } } }, async (page) => {\n  await becomes(() => seen(page), right);\n"],
["  const both = await page.evaluate(() => new Promise((done) => {", "  const both = await page.evaluate(([from, to, count]) => new Promise((done) => {"],
["    tab('weapon').click();\n    const look", "    tab(to).click();\n    const look"],
["if (fades < 4 &&", "if (fades < count &&"],
["      tab('character').click();\n      requestAnimationFrame(() => { for (const one of all)", "      tab(from).click();\n      requestAnimationFrame(() => { for (const one of all)"],
["    look();\n  }));\n  assert.equal(both, 4, 'two pictures leave and two come');\n  await rightAndWhole(page);\n});\n", "    look();\n  }), [from, to, 2 * right.length]);\n  assert.equal(both, 2 * right.length, 'as many pictures leave as come');\n  await rightAndWhole(page, right);\n});\n}\n"]]);
