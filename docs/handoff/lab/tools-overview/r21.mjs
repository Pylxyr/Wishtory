import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
const O = 'src/features/overview/';
edit(O + 'Overview.svelte', [
["  .room { min-width: 0; min-height: 0; }\n", "  /* A stage that has no height of its own to ask about (\`PoolStage\`) asks for this room instead: it has the same name. */\n  .room { container: stage / size; min-width: 0; min-height: 0; }\n"]]);
edit(O + 'PoolStage.svelte', [
["  let { stage, pity, told, loading, aside, instead }: Props = $props();\n", "  let { stage, pity, told, loading, aside, instead }: Props = $props();\n  const crowd = $derived(stage.featured.length > 2);\n"],
[`  <div class="inside">
    {#if aside}{@render numbers()}{/if}
    <Figures {stage} {told} last={pity?.recent_fives[0] ?? null} level={aside ? 3 : 2} />
    {#if !aside}{@render numbers()}{/if}
  </div>
`, `  <div class={['shape', { roomy: crowd || instead }]}>
    <div class="inside">
      {#if aside}{@render numbers()}{/if}
      <Figures {stage} {told} last={pity?.recent_fives[0] ?? null} level={aside ? 3 : 2} />
      {#if !aside}{@render numbers()}{/if}
    </div>
  </div>
`],
["  .stage { container: stage / size; height: 100%; }\n", `  .stage { container: stage / size; height: 100%; }
  /* Its shape is decided here once, and everything on the stage asks for it. \`--under\`: the dial stands under the art and not
     beside it. \`--lines\`: every banner has a line of its own. */
  .shape { height: 100%; }
  @container stage (aspect-ratio < 1.2) { .shape { --under: 1; } }
  @container stage (aspect-ratio < 0.8) { .shape { --lines: 1; } }
  @container page (width < 46rem) { .roomy { --under: 1; } }
  @container page (width < 33rem) { .shape { --under: 1; --lines: 1; } }
`],
["  @container stage (aspect-ratio < 1.2) or (width < 43rem) {\n    .inside", "  @container style(--under: 1) {\n    .inside"],
[`  /* A narrow window that has no height for all of this either: the stage is as high as what stands on it, and at least as high as
     the window. It has no height of its own to ask about then, so what depends on that asks for its width. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .inside { grid-template-rows: 1fr auto; height: auto; --dial: min(38cqw, 14rem); --art: clamp(13rem, 45cqw, 20rem); }
    .instead .inside { grid-template-rows: auto 1fr; }
  }
`, `  /* Where a narrow window has no height for all of this, the stage is as high as what stands on it, and at least fills the window. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .shape { display: grid; grid-template-columns: minmax(0, 1fr); --art: clamp(13rem, 45cqw, 20rem); }
    .inside { grid-template-rows: 1fr auto; height: auto; }
    .instead .inside { grid-template-rows: auto 1fr; }
  }
`]]);
edit(O + 'Numbers.svelte', [["@container stage (aspect-ratio < 1.2) or (width < 43rem) {", "@container style(--under: 1) {"]]);
edit(O + 'Begin.svelte', [["@container stage (aspect-ratio < 1.2) {", "@container style(--under: 1) {"]]);
edit(O + 'Figures.svelte', [["@container stage (aspect-ratio < 0.8) or (width < 29rem) {", "@container style(--lines: 1) {"]]);
