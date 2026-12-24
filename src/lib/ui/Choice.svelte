<script lang="ts" generics="Id extends string">
  // One of a few short options, all in view. For more than four, or long names, use a SelectField.
  interface Props {
    label: string; hideLabel?: boolean;
    options: readonly { id: Id; label: string }[];
    value: Id;
    onchange?: (id: Id) => void;
  }
  let { label, hideLabel = false, options, value = $bindable(), onchange }: Props = $props();
  const name = $props.id();
</script>

<fieldset>
  <legend class={{ 'visually-hidden': hideLabel }}>{label}</legend>
  <div class="options">
    {#each options as option (option.id)}
      <label class={{ on: option.id === value }}>
        <input class="visually-hidden" type="radio" {name} value={option.id} bind:group={value} onchange={() => onchange?.(option.id)} />{option.label}
      </label>
    {/each}
  </div>
</fieldset>

<style>
  legend { margin-bottom: var(--space-1); font-size: var(--size-small); font-weight: 600; }
  .options { display: inline-flex; flex-wrap: wrap; max-width: 100%; border: var(--stroke) solid var(--control); border-radius: var(--radius-control); padding: 0.1875rem; }
  label {
    position: relative; display: grid; place-items: center; min-height: var(--control-height-small); padding: 0 var(--space-4); border-radius: calc(var(--radius-control) - var(--space-1));
    color: var(--muted); font-weight: 500; white-space: nowrap; cursor: pointer; user-select: none;
  }
  @media (hover: hover) and (pointer: fine) { label:hover { color: var(--text); } }
  label.on { background: var(--accent); color: var(--accent-ink); }
  @media (forced-colors: active) { label.on { forced-color-adjust: none; --accent: Highlight; --accent-ink: HighlightText; } } /* contrast themes take every surface away */
  label:has(:focus-visible) { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
