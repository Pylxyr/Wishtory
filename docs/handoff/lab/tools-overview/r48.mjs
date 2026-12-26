import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["/** Everything that is wrong with the page in a window of this size, once all that is still on its way has had the time to come. */\nasync function faults(page, size, oneScreen = onScreen(size)) {\n  for (let tries = 0; ; tries++) {\n    const found = [...await misfits(page, { oneScreen }), ...await ragged(page), ...await cramped(page, size)];\n    if (!found.length || tries === 20) return found;\n    await sleep(100);\n  }\n}\n",
`/** Everybody on the page has come and nobody of the last pool is left: each place has one picture, or the emblem alone. Then two frames for what was measured. */
async function settled(page) {
  await becomes(() => page.locator('#page .art').evaluateAll((all) => all.length > 0 && all.every((art) => {
    const pictures = art.querySelectorAll('.picture');
    return pictures.length ? pictures.length === 1 && pictures[0].matches('.visible') : art.querySelector('.emblem') !== null;
  })), true);
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done)))));
}

/** Everything that is wrong with the page in a window of this size. */
async function faults(page, size, oneScreen = onScreen(size)) {
  await settled(page);
  return [...await misfits(page, { oneScreen }), ...await ragged(page), ...await cramped(page, size)];
}
`],
["        await tabs.nth(i).click();\n        await becomes(async () => (await seen(page)).every((one) => one?.length), true);\n        // The smallest", "        await tabs.nth(i).click();\n        await becomes(() => tabs.nth(i).getAttribute('aria-selected'), 'true');\n        await settled(page);\n        // The smallest"],
["      await becomes(async () => (await seen(page)).every((one) => one?.length), true);\n      wrong.push(...(await faults", "      wrong.push(...(await faults"],
["    // The stage says which others stand beside it only after it was measured.\n    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done)))));\n    await becomes(() => faults(page, [width, height]), []);", "    assert.deepEqual(await faults(page, [width, height]), []);"]
]);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
const r = (x, y) => { if (!m.includes(x)) throw new Error(x); m = m.replace(x, () => y); };
r("['every pool of star_rail', O + 'fit.ts'", "['a game that was open before', O + 'fit.ts'");
writeFileSync('e2e/out/mutate.mjs', m);
