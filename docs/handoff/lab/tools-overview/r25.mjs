import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Art.svelte', [
["  import ArtEmblem from './ArtEmblem.svelte';\n", "  import ArtEmblem from './ArtEmblem.svelte';\n  import ArtPrint from './ArtPrint.svelte';\n  import { sample } from './halftone';\n"],
["  const bare = $derived(!current && (!wanted || late));\n", "  const bare = $derived(!current && (!wanted || late));\n  /** The colours of the small pictures that stand in front of a print of themselves, by address. */\n  let prints = $state.raw<Record<string, Uint8ClampedArray>>({});\n"],
["  /** How long a picture waits to be measured before it is shown as it is. */\n  const MEASURING = 500;\n", "  /** How long a picture waits to be measured or printed before it is shown as it is. */\n  const MEASURING = 500;\n  const soon = <T,>(answer: Promise<T | null>) => Promise.race([answer, new Promise<null>((done) => { setTimeout(done, MEASURING, null); })]);\n"],
["    const measured = await Promise.race([measureArt(url), new Promise<null>((done) => { setTimeout(done, MEASURING, null); })]);\n", "    const measured = await soon(measureArt(url));\n"],
["    if (artShape(url) === 'thing') await frame(img, url);\n", "    if (artShape(url) === 'thing') await frame(img, url);\n    if (game === 'zenless' && artShape(url) === 'small' && !prints[url]) {\n      const pixels = await soon(sample(artSrc(url)));\n      if (pixels) prints = { ...prints, [url]: pixels };\n    }\n"],
["{#if bare || (current && artShape(current) === 'small')}", "{#if bare || (current && artShape(current) === 'small' && !prints[current])}"],
["    <div class={['picture', artShape(url), game, { visible: url === current, known: url === known }]}\n", "    <div class={['picture', artShape(url), game, { visible: url === current, known: url === known, printed: prints[url] }]}\n"],
["      out:fade={{ duration: motionOn() ? 200 : 0 }}>\n      <img", "      out:fade={{ duration: motionOn() ? 200 : 0 }}>\n      {#if prints[url]}<ArtPrint pixels={prints[url]} />{/if}\n      <img"],
["  /* Some of Genshin's icons", "  /* In front of its own print it needs no more than twice the size of the file, and is sharp. */\n  .printed img { bottom: 0; width: min(max(42cqh, min(62cqh, 9rem)), 62cqw, max(15rem, 290px)); }\n  /* Some of Genshin's icons"]
]);
