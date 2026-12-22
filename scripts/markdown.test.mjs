import test from 'node:test';
import assert from 'node:assert/strict';
import { plain } from './markdown.mjs';

test('links, images, markup and addresses do not survive', () => {
  const out = plain('Name [a](https://evil.example) ![p](https://t.example/p.png) <img src=x> https://x.example www.y.example <!-- c -->\n### Heading');
  for (const bad of ['http', 'www.', '<', '](', '\n']) assert.ok(!out.includes(bad), `${bad} in ${out}`);
  assert.ok(out.startsWith('Name a p'));
});

test('a mention cannot notify anyone, and ordinary text stays as it is', () => {
  assert.equal(plain('ask @octocat and @org/team'), 'ask @\u200boctocat and @\u200borg/team');
  assert.equal(plain('Raiden Shogun (7.0)'), 'Raiden Shogun (7.0)');
  assert.equal(plain('a < b'), 'a &lt; b');
});

test('very long text is cut', () => {
  assert.ok(plain('word '.repeat(200)).length <= 300);
});
