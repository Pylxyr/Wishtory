import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/Art.svelte', [
["  import { answersKey } from './hand-on';\n", "  import { answersKey } from './hand-on';\n  import { beginnings, melts } from './leave';\n"],
["    if (!motionOn() || answersKey()) { leaving = stay; return; }\n", "    if (!melts()) { leaving = stay; return; }\n"],
["  const known = untrack(() => (wanted && pictures.seen(wanted) ? wanted : null));\n", `  let known = $state.raw(untrack(() => (wanted && pictures.seen(wanted) ? wanted : null)));
  /** For a place that is new or another one: what stood here has been left behind there, and what stands here now has just come. */
  const begins: Attachment<HTMLElement> = (node) => {
    beginnings.set(node, () => {
      known = null;
      leaving = [];
      if (shown && shown.url !== wanted) shown = null;
      for (const one of node.querySelectorAll('.visible, .emblem')) one.animate({ opacity: [0, 1] }, { duration: melts(), easing: 'ease-out' });
    });
  };
`],
["  style:--reach={reach === undefined ? null : `${reach * 100}cqw`}>\n", "  style:--reach={reach === undefined ? null : `${reach * 100}cqw`} {@attach begins}>\n"],
["transition:fade={{ duration: motionOn() && !answersKey() ? 200 : 0 }}", "transition:fade={{ duration: melts() }}"],
["  import { motionOn } from '../motion/preference';\n", ""],
["  import { fade } from 'svelte/transition';\n", "  import type { Attachment } from 'svelte/attachments';\n  import { fade } from 'svelte/transition';\n"]]);
edit('src/lib/ui/index.ts', [["export { default as Menu,", "export { leaveBehind } from './leave';\nexport { default as Menu,"]]);
edit('src/features/overview/Overview.svelte', [
["  import { fetchAhead, Tabs } from '../../lib/ui';\n", "  import { fetchAhead, leaveBehind, Tabs } from '../../lib/ui';\n"],
["  followPointer(); // the art leans that way\n", `  followPointer(); // the art leans that way

  /** Who stands where. When that changes, those who leave melt away in the place they had. */
  let floor = $state.raw<HTMLElement>(), melt: (() => void) | undefined;
  const cast = $derived([fresh, tabs[chosen]?.id, ...tabs.map(({ stage, pity }) => (stage.featured.length ? stage.featured.map((f) => f.id) : [pity?.recent_fives[0]?.item_id]).join())].join('|'));
  $effect.pre(() => { void cast; melt = untrack(() => floor && leaveBehind(floor)); });
  $effect(() => { void cast; melt?.(); melt = undefined; });
`],
["  import { tick } from 'svelte';\n", "  import { tick, untrack } from 'svelte';\n"],
["      <div class={['stages', { upright }]}>\n", "      <div class={['stages', { upright }]} bind:this={floor}>\n"],
["  .stages { display: flex; gap: var(--space-6); height: 100%; min-height: 21rem; }\n", "  .stages { position: relative; isolation: isolate; display: flex; gap: var(--space-6); height: 100%; min-height: 21rem; }\n"]]);
