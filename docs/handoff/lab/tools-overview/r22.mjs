import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
const regime = `  /* Where a narrow window has no height for all of this, the stage is as high as what stands on it, and at least fills the window. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .shape { display: grid; grid-template-columns: minmax(0, 1fr); --art: clamp(13rem, 45cqw, 20rem); }
    .inside { grid-template-rows: 1fr auto; height: auto; }
    .instead .inside { grid-template-rows: auto 1fr; }
  }
`;
let c = readFileSync('src/features/overview/PoolStage.svelte', 'utf8');
if (!c.includes(regime)) throw 1;
c = c.replace(regime, '');
const under = `  @container style(--under: 1) {
    .inside { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); row-gap: var(--space-4); --dial: min(36cqh, 42cqw, 28rem); }`;
if (!c.includes(under)) throw 2;
c = c.replace(under, `  /* Where a narrow window has no height for all of this, the stage is as high as what stands on it, and at least fills the window.
     Its dial takes the height of the window that the words leave. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .shape { display: grid; grid-template-columns: minmax(0, 1fr); --rest: 1fr; --art: clamp(13rem, 45cqw, 20rem); }
    .inside { height: auto; --dial: clamp(6.5rem, 100cqh - 12.5rem, 28cqw); }
  }
  @container style(--under: 1) {
    .inside { grid-template: var(--rest) auto / minmax(0, 1fr); row-gap: var(--space-4); --dial: min(max(36cqh, 8.5rem), 42cqw, 28rem); }`);
c = c.replace(".instead .inside { grid-template-rows: auto minmax(0, 1fr); }", ".instead .inside { grid-template-rows: auto var(--rest); }");
c = c.replace("display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr) max(", "display: grid; grid-template: var(--rest) / minmax(0, 1fr) max(");
c = c.replace("  .shape { height: 100%; }\n", "  .shape { height: 100%; --rest: minmax(0, 1fr); } /* what the numbers leave belongs to the art */\n");
writeFileSync('src/features/overview/PoolStage.svelte', c);
edit('src/lib/ui/Dial.svelte', [['<span class="word">of {rates.length} pulls</span>', '<span class="word">of {rates.length}<span class="unit"> pulls</span></span>'],
["  /* Its digits stand high", "  @container (width < 8.5rem) { .unit { display: none; } } /* it would reach into the ticks */\n  /* Its digits stand high"]]);
