import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/hand-on.ts', [
["let byKey = true;\nglobalThis.addEventListener?.('keydown', () => { byKey = true; }, true);", "let byKey = true, keyAt = -Infinity;\nglobalThis.addEventListener?.('keydown', () => { byKey = true; keyAt = performance.now(); }, true);"],
["export const lastByKey = (): boolean => byKey;\n", `export const lastByKey = (): boolean => byKey;
/** Whether what happens now is the answer to a key. It is there at once then: nothing moves or fades. What comes a second later is news. */
export const answersKey = (): boolean => byKey && performance.now() - keyAt < 1000;
`]]);
edit('src/lib/ui/Dial.svelte', [
["<script lang=\"ts\">\n  import { untrack }", `<script lang="ts" module>
  /** The accounts whose dials were on screen since the app was opened. */
  const seen = new Set<string>();
</script>

<script lang="ts">
  import { untrack }`],
["  import { dialMarks, MARKS } from './dial-shapes';\n", "  import { dialMarks, MARKS } from './dial-shapes';\n  import { answersKey } from './hand-on';\n"],
["  import { motionOn } from '../motion/preference';\n  import { session }", "  import { motionOn } from '../motion/preference';\n  import { accountKey } from '../state/prefs.svelte';\n  import { session }"],
[`  // The number is there at once; the ticks run up to it from wherever they were.
  const fill = new Tween(untrack(() => (motionOn() ? 0 : pity ?? 0)), { easing: cubicOut });
  $effect(() => { void fill.set(pity ?? 0, { duration: motionOn() ? 700 : 0 }); });
`, `  // The number is there at once; the ticks run to it from wherever they were. They take their time where that is news: for pulls that
  // were added, and when an account is seen for the first time. For another pool they are quick, and for a key they are there.
  const NEWS = 700, OTHER = 300;
  const account = $derived(session.account ? accountKey(session.account) : game), whose = $derived(\`\${account}|\${label}\`);
  const first = untrack(() => !seen.has(account));
  let before = '';
  function pace(): number {
    const same = whose === before, begins = !before && first;
    before = whose;
    seen.add(account);
    return !motionOn() || (!same && answersKey()) ? 0 : same || begins ? NEWS : OTHER;
  }
  const fill = new Tween(untrack(() => (motionOn() ? 0 : pity ?? 0)), { easing: cubicOut });
  $effect(() => { void fill.set(pity ?? 0, { duration: pace() }); });
`],
["{ duration: motionOn() ? 300 : 0 }); });", "{ duration: motionOn() && !answersKey() ? OTHER : 0 }); });"]]);
edit('src/lib/ui/Art.svelte', [
["  import { keep } from './ahead';\n", "  import { keep } from './ahead';\n"],
["  import { sample } from './halftone';\n", "  import { sample } from './halftone';\n  import { answersKey } from './hand-on';\n"],
["  let shown = $state.raw<{ url: string; who: string } | null>(null);", "  let shown = $state.raw<{ url: string; who: string; atOnce: boolean } | null>(null);"],
["shown = { url, who };", "shown = { url, who, atOnce: answersKey() };"],
["known: url === known,", "known: url === known || (url === current && shown?.atOnce),"],
["  /** What is there when the page opens and was seen before does not fade in again. */\n", "  /** One picture melts into the next, but not for a key. */\n  const melt = () => ({ duration: motionOn() && !answersKey() ? 200 : 0 });\n  /** What is there when the page opens and was seen before does not fade in again. */\n"],
["transition:fade={{ duration: motionOn() ? 200 : 0 }}", "transition:fade={melt()}"],
["out:fade={{ duration: motionOn() ? 200 : 0 }}", "out:fade={melt()}"]]);
edit('src/lib/ui/ItemIcon.svelte', [
["  import { tip } from './tip.svelte';\n", "  import { answersKey } from './hand-on';\n  import { tip } from './tip.svelte';\n"],
["  let arrived = $state('');\n", "  let arrived = $state(''), atOnce = $state(false);\n"],
["class={{ visible, round: isRound(url) }}", "class={{ visible, 'at-once': atOnce, round: isRound(url) }}"],
["pictures.loaded(url); arrived = url; }", "pictures.loaded(url); arrived = url; atOnce = answersKey(); }"],
["  img.visible { opacity: 1; }\n", "  img.visible { opacity: 1; }\n  .at-once { transition: none; }\n"]]);
let m = readFileSync('e2e/out/mutate.mjs', 'utf8');
m = m.replaceAll("out:fade={{ duration: motionOn() ? 200 : 0 }}", "duration: motionOn() && !answersKey() ? 200 : 0");
writeFileSync('e2e/out/mutate.mjs', m);
