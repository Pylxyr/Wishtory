import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Art.svelte', [
["  const layers = $derived([...new Set([current, wanted])].filter((url) => url !== null));\n", `  /** The pictures that are on their way out stay as long as that takes. One that is wanted again meanwhile turns round where it is. */
  const LEAVING = 250;
  let leaving = $state.raw<string[]>([]);
  const layers = $derived([...new Set([...leaving, current, wanted])].filter((url) => url !== null));
  $effect(() => {
    const stay = [current, wanted].filter((url) => url !== null);
    if (!motionOn() || answersKey()) { leaving = stay; return; }
    leaving = [...new Set([...untrack(() => leaving), ...stay])];
    const timer = setTimeout(() => { leaving = stay; }, LEAVING);
    return () => clearTimeout(timer);
  });
`],
["  /** One picture melts into the next, but not for a key. */\n  const melt = () => ({ duration: motionOn() && !answersKey() ? 200 : 0 });\n", ""],
["<div class=\"emblem\" transition:fade={melt()}>", "<div class=\"emblem\" transition:fade={{ duration: motionOn() && !answersKey() ? 200 : 0 }}>"],
["    <div class={['picture', artShape(url), game, { visible: url === current, known: url === known || (url === current && shown?.atOnce), printed: prints[url] }]}\n      out:fade={melt()}>\n", "    <div class={['picture', artShape(url), game, { visible: url === current, known: url === known || (url === current && shown?.atOnce), printed: prints[url] }]}>\n"],
["  /** A picture that is wanted again while it fades out is still loaded and says so no second time. */", "  /** A picture that is wanted again while it leaves is still loaded and says so no second time. */"],
["visibility: hidden; opacity: 0; transition: opacity var(--calm) var(--ease-out); will-change: opacity; }\n  .visible { visibility: visible; opacity: 1; }\n", "visibility: hidden; opacity: 0; transition: opacity var(--calm) linear, visibility var(--calm); will-change: opacity; }\n  /* It comes quickly and the last one goes evenly, so that together they cover the place all the time. One that is decoded already is\n     visible before the browser has seen it hidden, and would be there at once. */\n  .visible { visibility: visible; opacity: 1; transition: opacity var(--calm) var(--ease-out); }\n  @starting-style { .visible { opacity: 0; } }\n"]]);
