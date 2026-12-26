import { readFileSync, writeFileSync } from 'node:fs';
let c = readFileSync('e2e/overview.mjs', 'utf8');
const a = c.indexOf("  await pool(page, 'Weapon').click();\n  await becomes(() => seen(page), THINGS);\n  assert.deepEqual(await page.evaluate(() => document.getAnimations()"), b = c.indexOf("  await page.mouse.move(1300, 800);", a);
if (a < 0) throw new Error('moved');
c = c.slice(0, a) + `  // In the frame in which the next picture is there, nobody of the last pool is, and nothing is on its way.
  const [moving, pictures] = await page.evaluate(() => new Promise((done) => {
    document.getElementById('pool-stage-tab-weapon').click();
    const look = () => {
      if (!document.querySelector('#pool-stage .picture.visible.thing')) { requestAnimationFrame(look); return; }
      requestAnimationFrame(() => done([document.getAnimations().filter((one) => one.playState === 'running').length, document.querySelectorAll('#pool-stage .picture').length]));
    };
    look();
  }));
  assert.deepEqual({ moving, pictures }, { moving: 0, pictures: 2 });
  await becomes(() => seen(page), THINGS);
` + c.slice(b);
writeFileSync('e2e/overview.mjs', c);
