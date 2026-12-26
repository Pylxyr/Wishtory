import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a.slice(0, 120)); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('e2e/overview.mjs', [
["  await becomes(async () => (await ink(page)).filter((share) => share > 0.1).length, 2);\n  const left =", "  await settled(page);\n  await sleep(250); // they have faded in\n  const left ="],
["check('nobody stands under the name of somebody else for long'", `check('nobody leaves who was not seen: the page opens without a trace of the place that waited', { width: 1360, pictures: true, init: () => {
  window.__left = [];
  const look = () => { for (const one of document.querySelectorAll('[data-leaves]')) window.__left.push(one.textContent.trim() || one.innerHTML.slice(0, 80)); requestAnimationFrame(look); };
  requestAnimationFrame(look);
} }, async (page) => {
  await settled(page);
  assert.deepEqual(await page.evaluate(() => [...new Set(window.__left)]), []);
});

check('a change in the very moment the last one comes carries nobody off either', { width: 1360, pictures: true }, async (page) => {
  await settled(page);
  const go = (name) => page.evaluate((one) => document.getElementById(\`pool-stage-tab-\${one}\`).click(), name);
  for (const name of ['weapon', 'standard', 'character']) { await go(name); await sleep(300); await settled(page); }
  await page.evaluate(\`window.__standing = \${standing}\`);
  await go('weapon');
  await sleep(300);
  await settled(page);
  const things = await page.evaluate(() => window.__standing());
  await go('character');
  await sleep(300);
  await settled(page);
  const wrong = await page.evaluate((right) => new Promise((done) => {
    const found = [], tab = (one) => document.getElementById(\`pool-stage-tab-\${one}\`).click();
    // As soon as they are there, before anything of them can be seen.
    const watching = new MutationObserver(() => {
      if (document.querySelectorAll('#pool-stage .picture.visible.thing').length < 2) return;
      watching.disconnect();
      tab('standard');
    });
    watching.observe(document.querySelector('.stages'), { subtree: true, attributes: true, childList: true });
    tab('weapon');
    const start = performance.now(), look = () => {
      for (const one of window.__standing()) if (/EquipIcon/.test(one.who) && !right.some((other) => other.who === one.who && Math.abs(other.x - one.x) < 2 && Math.abs(other.width - one.width) < 2)) found.push(\`\${one.who} at \${Math.round(one.x)}\`);
      if (performance.now() - start < 900) requestAnimationFrame(look); else done([...new Set(found)]);
    };
    requestAnimationFrame(look);
  }), things);
  assert.deepEqual(wrong, []);
  assert.deepEqual(await seen(page), ['ui/UI_Gacha_AvatarImg_Mona.png']);
});

check('nobody stands under the name of somebody else for long'`]]);
