import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/features/overview/Figures.svelte', [
["  @container stage (height < 27rem) { .name, .next { display: none; } }\n", "  /* Until when it lasts is said there only where it fits beside how long. */\n  @container stage (height < 27rem) { .name, .next { display: none; } .end { max-height: 1.5rem; overflow: hidden; } }\n"]]);
edit('e2e/overview.mjs', [
["  await says(page, '100% chance'); // it is guaranteed and soft pity is 13 pulls away\n  await saysNot(page, /Enter yours/);\n", `  await says(page, '100% chance'); // it is guaranteed and soft pity is 13 pulls away
  await says(page, 'At least 33 to spare');
  await saysNot(page, /Enter yours/);
  // The dial shows how far they reach: from the 62nd pull on.
  const near = () => stage(page).locator('.dial path.near').evaluateAll((all) => all.map((path) => path.getAttribute('d').match(/M/g)?.length ?? 0));
  await becomes(near, [12, 17]);
  await field.fill('4');
  await becomes(near, [4, 0]);
  await says(page, '25 more make it certain');
  await field.fill('62');
`],
["  await says(page, 'Enter yours to see your chance');\n  await field.fill('62');\n", "  await says(page, 'Enter yours to see your chance');\n  await says(page, '29 pulls make it certain');\n  await field.fill('62');\n"],
["check('games that are changed quickly", `check('how long a banner still runs is said together with the day and the time on the clock of this PC', { width: 1360 }, async (page) => {
  const [, days, hours, day, time] = (await words(page)).match(/(\\d+) d (\\d+) h left\\s+until \\w{3}, (\\w{3} \\d+), (\\d\\d:\\d\\d)/) ?? [];
  assert.ok(day, await words(page));
  const { now, year } = await page.evaluate(() => ({ now: Date.now(), year: new Date().getFullYear() }));
  const left = await page.evaluate((text) => new Date(text).getTime(), \`\${day}, \${year} \${time}\`) - now, told = (days * 24 + Number(hours)) * 3_600_000;
  const over = (left < 0 ? await page.evaluate((text) => new Date(text).getTime(), \`\${day}, \${year + 1} \${time}\`) - now : left) - told;
  assert.ok(over > -60_000 && over < 3_660_000, \`\${days} d \${hours} h is not until \${day}, \${time}\`);
});

check('games that are changed quickly`]]);
