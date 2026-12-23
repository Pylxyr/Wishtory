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

test('an address after an underscore or an asterisk does not survive either', () => {
  for (const text of ['_www.evil.example', '*www.evil.example*', '(_www.evil.example)']) assert.ok(!plain(text).includes('www.'), plain(text));
  assert.equal(plain('newwww.thing'), 'newwww.thing');
});

test('a character reference cannot spell a mention', () => {
  for (const text of ['&#64;octocat', '&commat;octocat', '@&#111;ctocat', '&#x40;octocat']) {
    // GitHub decodes a reference only after a bare "&", so none may be left.
    assert.doesNotMatch(plain(text), /&(?!amp;|lt;)/, plain(text));
  }
  assert.equal(plain('Tom & Jerry'), 'Tom &amp; Jerry');
  assert.equal(plain(plain('a < b & c')), plain('a < b & c'));
});

test('an issue reference cannot link or close an issue', () => {
  for (const text of ['Fixes #12', 'closes owner/repo#1', 'resolves GH-7', '_GH-7_']) assert.doesNotMatch(plain(text), /#\d|GH-\d/i, plain(text));
});

test('very long text is cut', () => {
  assert.ok(plain('word '.repeat(200)).length <= 300);
});
