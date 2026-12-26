import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Skeleton.svelte', [
["  let { height = 1.25, width = '100%' }: { /** In rem, or any CSS size. */ height?: number | string; width?: number | string } = $props();",
 "  interface Props { /** In rem, or any CSS size. */ height?: number | string; width?: number | string; /** The place of a dial: a ring, as high as it is wide. */ ring?: boolean }\n  let { height = 1.25, width = '100%', ring = false }: Props = $props();"],
["<div class=\"skeleton\" aria-hidden=\"true\" style:height={css(height)} style:width={css(width)}></div>",
 "<div class={['skeleton', { ring }]} aria-hidden=\"true\" style:height={ring ? undefined : css(height)} style:width={css(width)}></div>"],
["  @keyframes appear", "  /* A line and not a disc with a hole: for a hole that a gradient cuts, the graphics card builds a shader first, and everything waits. */\n  .ring { aspect-ratio: 1; container-type: inline-size; background: none; }\n  .ring::before { content: ''; display: block; height: 100cqw; border: 7cqw solid var(--track); border-radius: 50%; }\n  @keyframes appear"]]);
edit('src/features/overview/PoolStage.svelte', [
["<div class=\"ring\"><Skeleton height=\"100%\" /></div>", "<div class=\"ring\"><Skeleton ring /></div>"],
["  .ring { width: min(var(--dial), 100%); aspect-ratio: 1; margin-bottom: var(--space-4); border-radius: 50%; overflow: hidden; mask: radial-gradient(closest-side, transparent 86%, black 86.5%); }", "  .ring { width: min(var(--dial), 100%); margin-bottom: var(--space-4); }"]]);
