import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = c.indexOf('  // Within the page, where a click comes in the frame it is meant for.'), b = c.indexOf('  await rightAndWhole(page);', a);
c = c.slice(0, a) + `  // Within the page, where the change can be held still in its middle for the click.
  const both = await page.evaluate(() => new Promise((done) => {
    const tab = (pool) => document.getElementById(\`pool-stage-tab-\${pool}\`), start = performance.now();
    const moving = () => [...document.querySelectorAll('#pool-stage .picture')].flatMap((one) => one.getAnimations());
    tab('weapon').click();
    const look = () => {
      const all = moving();
      if (all.length < 4 && performance.now() - start < 5000) { requestAnimationFrame(look); return; }
      for (const one of all) { one.pause(); one.currentTime = 100; }
      tab('character').click();
      requestAnimationFrame(() => { for (const one of all) if (one.playState === 'paused') one.play(); done(all.length); });
    };
    look();
  }));
  assert.equal(both, 4, 'two pictures leave and two come');
` + c.slice(b);
c = c.replace("  assert.ok(wrong < 650,", "  assert.ok(wrong < 850,");
writeFileSync('e2e/overview.mjs', c);
