import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/words.test.ts', [
["chanceWords, fourWords, missingWords,", "chanceWords, fourWords, markWords, missingWords,"],
["test('how many pulls make it certain, or stay over'", `test('what the marks under the last ones mean, and only those that are there', () => {
  const said = (outcomes: (PullOutcome | null)[], odds: number | null, pity: number | null = 40) => markWords(outcomes.map((outcome) => ({ outcome, pity })), odds).map(({ mark, text }) => \`\${mark} \${text}\`);
  expect(said(['guaranteed', 'loss', 'guaranteed', 'win'], 55)).toEqual(['check won 50/50', 'close lost', 'dot guaranteed']);
  expect(said(['guaranteed', 'loss'], 75)).toEqual(['close lost 75/25', 'dot guaranteed']);
  expect(said([null, 'win', 'win'], 50)).toEqual(['check won 50/50', 'unknown not known']);
  expect(said(['win'], 50, null)).toEqual([]); // without its pulls it has no mark
  expect(said([null, null], null)).toEqual([]); // nothing to win there
});

test('how many pulls make it certain, or stay over'`],
["import type { PoolPity, PullPlan }", "import type { PoolPity, PullOutcome, PullPlan }"]]);
edit('e2e/overview.mjs', [
["  const note = 'The pulls your last 5★ took, newest first';\n", "  const note = 'Pulls each one took: won 50/50, lost, guaranteed';\n"],
["  await says(page, 'The ones before it, newest first');\n", "  await says(page, /^The ones before it: .*guaranteed$/);\n"],
["check('the saved pulls of an account give its chance", `check('the line under the last ones says what their marks mean, and only those that are there', { width: 1360 }, async (page) => {
  /** The marks of the last ones, and those of the line, each with its colour; and what the line says. */
  const marks = () => stage(page).locator('.last').evaluate((last) => {
    const of = (where) => [...new Set([...last.querySelectorAll(\`\${where} svg\`)].map((svg) => \`\${svg.querySelector('path').getAttribute('d')} \${getComputedStyle(svg).stroke}\`))].sort();
    return { drawn: of('.row'), explained: of('.note'), says: last.querySelector('.note').innerText.replace(/\\s+/g, ' ') };
  });
  for (const [game, name, says] of [
    ['Genshin Impact', 'Character', 'Pulls each one took: won 50/50, lost, guaranteed'], ['Genshin Impact', 'Weapon', 'Pulls each one took: won 75/25, lost, guaranteed'],
    ['Genshin Impact', 'Standard', 'Pulls each one took, newest first'], ['Honkai: Star Rail', 'Character', 'Pulls each one took: won 50/50, lost, guaranteed']
  ]) {
    await page.getByRole('button', { name: game }).click();
    await pool(page, name).click();
    await becomes(async () => (await marks()).says, says);
    const { drawn, explained } = await marks();
    assert.deepEqual(explained, drawn);
    assert.equal(drawn.length, (says.match(/won|lost|guaranteed/g) ?? []).length);
  }
});

check('the saved pulls of an account give its chance`]]);
