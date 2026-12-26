<script lang="ts">
  // One of a few looks, each chosen by seeing it: the picture is the colours it gives, the name stands below. Arrows go from one
  // to the next, as with any radio buttons.
  import Icon from './Icon.svelte';

  interface Props {
    label: string;
    /** `looks` is one pair of colours, or several where an option is not the same everywhere: then each takes a band. */
    options: readonly { value: string; label: string; looks: readonly { bg: string; accent: string }[] }[];
    value: string;
    onchange?: (value: string) => void;
  }
  let { label, options, value = $bindable(), onchange }: Props = $props();
  const name = $props.id();
  /** Every name in every tile, unseen: so all are as wide as the longest one, and stand in even columns. */
  const names = $derived(options.map((option) => option.label).join('\n'));

  const surface = (looks: readonly { bg: string }[]) => looks.length === 1 ? looks[0].bg
    : `linear-gradient(to right, ${looks.map(({ bg }, i) => `${bg} ${(i * 100) / looks.length}% ${((i + 1) * 100) / looks.length}%`).join(', ')})`;
</script>

<fieldset role="radiogroup">
  <legend>{label}</legend>
  <div class="options">
    {#each options as option (option.value)}
      <label>
        <input class="visually-hidden" type="radio" {name} value={option.value} bind:group={value} onchange={() => onchange?.(option.value)} />
        <span class="picture cut" style:--surface={surface(option.looks)} aria-hidden="true">
          {#each option.looks as look, i (i)}<span class="band"><span class="accent" style:background={look.accent}></span></span>{/each}
          <span class="tick"><Icon name="check" size={0.75} /></span>
        </span>
        <span class="name" data-names={names}>{option.label}</span>
      </label>
    {/each}
  </div>
</fieldset>

<style>
  legend { margin-bottom: var(--space-2); font-size: var(--size-small); font-weight: 600; }
  .options { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  label {
    display: grid; justify-items: center; align-content: start; gap: var(--space-1); min-width: 6rem; padding: var(--space-1); border-radius: var(--radius-control);
    color: var(--muted); font-size: var(--size-small); line-height: 1.25; white-space: nowrap; cursor: pointer; user-select: none; /* a name takes one line */
  }
  .name { text-align: center; }
  .name::after { content: attr(data-names); display: block; height: 0; overflow: hidden; visibility: hidden; font-weight: 600; white-space: pre; } /* as heavy as the chosen one, so that choosing widens nothing */
  label:has(:focus-visible) { outline: 2px solid var(--accent); outline-offset: 0; }
  label:has(:checked) { color: var(--text); font-weight: 600; }
  .picture { --edge: var(--control); --cut: var(--cut-control); display: flex; width: 100%; height: 3.25rem; border-radius: var(--radius-control); transition: transform var(--quick) var(--ease-out); }
  label:active .picture { transform: scale(0.97); }
  .band { display: grid; flex: 1; place-items: center; }
  .accent { width: 1.25rem; height: 1.25rem; border-radius: 50%; }
  .band:not(:only-of-type) .accent { width: 0.875rem; height: 0.875rem; }
  :checked + .picture { --edge: var(--accent); --stroke: 0.1875rem; }
  /* The chosen one is told by its shape as well as by its colour. */
  .tick { position: absolute; top: -0.3125rem; left: -0.3125rem; display: none; place-items: center; width: 1rem; height: 1rem; border-radius: 50%; background: var(--accent); color: var(--accent-ink); }
  :checked + .picture .tick { display: grid; }
  @media (hover: hover) and (pointer: fine) { label:hover { color: var(--text); background: var(--hover); } }
  /* A contrast theme takes every surface away, and here the surfaces are what is chosen from. */
  @media (forced-colors: active) {
    .picture { forced-color-adjust: none; --edge: CanvasText; }
    :checked + .picture { --edge: Highlight; }
    .tick { background: Highlight; color: HighlightText; }
    label:has(:focus-visible) { outline-color: Highlight; }
  }
</style>
