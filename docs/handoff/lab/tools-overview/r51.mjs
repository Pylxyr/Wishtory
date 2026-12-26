import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["  await page.mouse.move(1300, 800);\n  assert.equal(await page.locator('.stages').evaluate((e) => getComputedStyle(e).getPropertyValue('--lean-x').trim()), '0');\n",
 "  await page.mouse.move(1300, 800);\n  await sleep(300);\n  assert.deepEqual([...new Set(await leaning(page))], ['0,0']);\n"],
["check('without animations everything is there at once'",
`/** How far everybody on the page leans, in px: "4.1,3.2". */
const leaning = (page) => page.locator('#page .place').evaluateAll((all) => all.map((one) => {
  const [x = 0, y = 0] = getComputedStyle(one).translate.split(' ').map((far) => parseFloat(far) || 0);
  return [x, y].map((far) => Math.round(far * 10) / 10).join();
}));
check('the art leans toward the pointer, comes to rest, and nothing else is worked out for it', { width: 2560, height: 1080, pictures: true, ...at('zenless') }, async (page) => {
  await settled(page);
  await page.mouse.move(1280, 540);
  await becomes(async () => new Set(await leaning(page)), new Set(['0,0']));
  await sleep(1200); // the dial is full
  const devtools = await page.context().newCDPSession(page), events = [];
  devtools.on('Tracing.dataCollected', ({ value }) => events.push(...value));
  await devtools.send('Tracing.start', { transferMode: 'ReportEvents', traceConfig: { includedCategories: ['devtools.timeline'] } });
  for (let i = 1; i <= 40; i++) { await page.mouse.move(1280 + i * 32, 540 + i * 13.5); await sleep(8); }
  await becomes(async () => [...new Set(await leaning(page))], ['6,6']);
  const traced = new Promise((done) => { devtools.once('Tracing.tracingComplete', done); });
  await devtools.send('Tracing.end');
  await traced;
  const counts = events.filter((one) => one.name === 'UpdateLayoutTree').map((one) => one.args.elementCount ?? 0);
  assert.ok(Math.max(...counts) < 30, \`the styles of \${Math.max(...counts)} elements are worked out for one move\`);
  // At rest nothing runs any more.
  await sleep(300);
  assert.equal(await page.evaluate(() => new Promise((done) => {
    let writes = 0;
    const watching = new MutationObserver((all) => { writes += all.length; });
    watching.observe(document.querySelector('#page'), { subtree: true, attributes: true, attributeFilter: ['style'] });
    setTimeout(() => { watching.disconnect(); done(writes); }, 300);
  })), 0);
  await page.evaluate(() => document.dispatchEvent(new PointerEvent('pointerleave')));
  await becomes(async () => [...new Set(await leaning(page))], ['0,0']);
});

check('without animations everything is there at once'`]]);
let c = readFileSync('e2e/overview.mjs', 'utf8');
// settled() is used above the place where it is written now, which is fine for a function.
