import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
const O = 'src/features/overview/';
edit(O + 'Overview.svelte', [
["import { below, beside, castOf, heightOf, inLines, isUpright,", "import { below, beside, castOf, heightOf, isUpright,"],
[`    <div style:--lean-x={lean.x} style:--lean-y={lean.y} class={['stages', { upright, crowd: casts[chosen].faces > 2, lines: inLines(casts[chosen]), fresh }]} bind:clientWidth bind:clientHeight>
      <!-- Always the same stage, so that its pictures change into the next ones and the dial runs on from where it is. -->
      <div class="chosen" id="pool-stage" role="tabpanel" aria-labelledby="pool-stage-tab-{tabs[chosen].id}" style:--room={share(chosen)}>
        <PoolStage stage={tabs[chosen].stage} pity={tabs[chosen].pity} {told} {loading} instead={fresh ? begin : undefined} />
      </div>
      {#each row.slice(1) as i (tabs[i].id)}
        <section aria-label={tabs[i].label} style:--room={share(i, true)} style:max-width={upright ? null : \`\${room.height * 1.15}rem\`}>
          <PoolStage stage={tabs[i].stage} pity={tabs[i].pity} {told} {loading} aside={{ title: tabs[i].label, choose: () => bring(tabs[i].id) }} />
        </section>
      {/each}
    </div>
`, `    <!-- The room there is, which the stages do not change by being higher than it. -->
    <div class="room" bind:clientWidth bind:clientHeight>
      <div class={['stages', { upright }]} style:--lean-x={lean.x} style:--lean-y={lean.y}>
        <!-- Always the same stage, so that its pictures change into the next ones and the dial runs on from where it is. -->
        <div class="chosen" id="pool-stage" role="tabpanel" aria-labelledby="pool-stage-tab-{tabs[chosen].id}" style:--room={share(chosen)}>
          <PoolStage stage={tabs[chosen].stage} pity={tabs[chosen].pity} {told} {loading} instead={fresh ? begin : undefined} />
        </div>
        {#each row.slice(1) as i (tabs[i].id)}
          <section aria-label={tabs[i].label} style:--room={share(i, true)} style:max-width={upright ? null : \`\${room.height * 1.15}rem\`}>
            <PoolStage stage={tabs[i].stage} pity={tabs[i].pity} {told} {loading} aside={{ title: tabs[i].label, choose: () => bring(tabs[i].id) }} />
          </section>
        {/each}
      </div>
    </div>
`],
[`  .stages { display: flex; gap: var(--space-6); min-height: 21rem; }
  @container page (width < 44rem) { .strip { --size: 2rem; --tab-padding: var(--space-1) 0.375rem; } }
  @container page (width < 46rem) { .crowd { min-height: 36rem; } }
  @container page (width < 46rem) { .fresh { min-height: 48rem; } .fresh.lines { min-height: 58rem; } }
  @container page (width < 33rem) { .stages { min-height: 58rem; } .stages.lines { min-height: 80rem; } }
  @container page (width < 22rem) { .stages, .stages.lines { min-height: 88rem; } }
  .chosen, section { flex: var(--room) 1 0; min-width: 0; min-height: 0; }
`, `  .room { min-width: 0; min-height: 0; }
  .stages { display: flex; gap: var(--space-6); height: 100%; min-height: 21rem; }
  @container page (width < 44rem) { .strip { --size: 2rem; --tab-padding: var(--space-1) 0.375rem; } }
  .chosen, section { flex: var(--room) 1 0; min-width: 0; min-height: 0; }
`],
["  .upright { flex-direction: column; }\n", `  .upright { flex-direction: column; }
  @container page (width < 46rem) and (height < 80rem) {
    .stages { height: auto; min-height: 100%; }
    .chosen { display: grid; grid-template-columns: minmax(0, 1fr); min-height: auto; }
  }
`]]);
edit(O + 'PoolStage.svelte', [
["  @container stage (aspect-ratio < 1.2) {\n    .inside { grid-template", "  @container stage (aspect-ratio < 1.2) or (width < 43rem) {\n    .inside { grid-template"],
["  /* Where the page scrolls, how to begin comes before who is on. */\n  @container page (width < 46rem) { .instead .inside { grid-template-rows: auto minmax(0, 1fr); } }\n",
`  /* Where the page scrolls, how to begin comes before who is on. */
  @container page (width < 46rem) { .instead .inside { grid-template-rows: auto minmax(0, 1fr); } }
  /* A narrow window that has no height for all of this either: the stage is as high as what stands on it, and at least as high as
     the window. It has no height of its own to ask about then, so what depends on that asks for its width. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .inside { grid-template-rows: 1fr auto; height: auto; --dial: min(38cqw, 14rem); --art: clamp(13rem, 45cqw, 20rem); }
    .instead .inside { grid-template-rows: auto 1fr; }
  }
`]]);
edit(O + 'Numbers.svelte', [["@container stage (aspect-ratio < 1.2) {", "@container stage (aspect-ratio < 1.2) or (width < 43rem) {"]]);
edit(O + 'Figures.svelte', [
["display: grid; grid-template: minmax(0, 1fr) repeat(3, auto) / repeat(var(--faces), minmax(0, 1fr)); height: 100%; min-width: 0;",
 "/* \`--art\` is the least height of the art, on a stage that is as high as what stands on it */\n    display: grid; grid-template: minmax(var(--art, 0px), 1fr) repeat(3, auto) / repeat(var(--faces), minmax(0, 1fr)); height: 100%; min-width: 0;"],
["@container stage (aspect-ratio < 0.8) {", "@container stage (aspect-ratio < 0.8) or (width < 29rem) {"],
["repeat(var(--groups), minmax(0, 1fr) auto auto)", "repeat(var(--groups), minmax(var(--art, 0px), 1fr) auto auto)"]]);
