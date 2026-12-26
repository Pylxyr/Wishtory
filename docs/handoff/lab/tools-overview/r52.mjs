import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/motion/index.ts', [["export { navigate,", "export { followPointer, leans } from './lean.svelte';\nexport { navigate,"]]);
edit('src/features/overview/Overview.svelte', [
["  /** Where the pointer is, from -1 to 1 across the window. The art leans that way. */\n  let lean = $state.raw({ x: 0, y: 0 });\n  function follow({ pointerType, clientX, clientY }: PointerEvent) {\n    if (pointerType === 'mouse' && motionOn()) lean = { x: (clientX / innerWidth) * 2 - 1, y: (clientY / innerHeight) * 2 - 1 };\n  }\n", "  followPointer(); // the art leans that way\n"],
["<svelte:window onpointermove={follow} />\n<svelte:document onpointerleave={() => { lean = { x: 0, y: 0 }; }} />\n\n", ""],
[" style:--lean-x={lean.x} style:--lean-y={lean.y}", ""],
["import { motionOn } from '../../lib/motion';", "import { followPointer } from '../../lib/motion';"]]);
edit('src/features/overview/Figures.svelte', [
[" translate: calc(var(--lean-x, 0) * 6px) calc(var(--lean-y, 0) * 6px); transition: translate var(--slow) var(--ease-out);", ""],
["<div class=\"place\"><Art", "<div class=\"place\" {@attach lean}><Art"],
["  import { catalog, clock, session } from '../../lib/state';\n", "  import { leans } from '../../lib/motion';\n  import { catalog, clock, session } from '../../lib/state';\n"],
["  const poolName = $derived(", "  const lean = leans(6);\n  const poolName = $derived("]]);
edit('src/lib/ui/ArtPrint.svelte', [
["    translate: calc(-50% - var(--lean-x, 0) * 5px) calc(var(--lean-y, 0) * -5px); transition: translate var(--slow) var(--ease-out);\n", "    translate: -50%;\n"],
["  /* It leans less than what stands in front of it, so that it lies farther away. */\n", ""],
["<canvas bind:this={canvas} bind:clientWidth></canvas>", "<canvas bind:this={canvas} bind:clientWidth {@attach lean}></canvas>"],
["  import { theme } from '../state/theme.svelte';\n", "  import { leans } from '../motion/lean.svelte';\n  import { theme } from '../state/theme.svelte';\n"],
["  /** While the size of the window changes", "  /** It leans less than what stands in front of it, so that it lies farther away. */\n  const lean = leans(-5, '-50%');\n  /** While the size of the window changes"]]);
