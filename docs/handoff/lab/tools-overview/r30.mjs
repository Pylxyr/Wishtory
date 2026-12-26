import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Art.svelte', [
[`  /* Each on a layer of its own for good: painting it into the page again after a fade makes the graphics card build a shader, for
     which the first visit to a pool stood still. */
  .picture { position: absolute; inset: 0; opacity: 0; transition: opacity var(--calm) var(--ease-out); will-change: opacity; }
  .visible { opacity: 1; }`,
`  /* Each on a layer of its own for good: painting it into the page again after a fade makes the graphics card build a shader, for
     which the first visit to a pool stood still. And hidden until it is decoded, not only transparent: a transparent picture is
     painted too, and the whole page waits while it is decoded for that. */
  .picture { position: absolute; inset: 0; visibility: hidden; opacity: 0; transition: opacity var(--calm) var(--ease-out); will-change: opacity; }
  .visible { visibility: visible; opacity: 1; }`]]);
