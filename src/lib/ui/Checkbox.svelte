<script lang="ts">
  import Icon from './Icon.svelte';

  interface Props {
    label: string;
    /** One sentence on what it changes. */
    hint?: string;
    checked: boolean;
    disabled?: boolean;
    onchange?: (checked: boolean) => void;
  }
  let { label, hint, checked = $bindable(), disabled = false, onchange }: Props = $props();
  const id = $props.id();
</script>

<!-- For a choice that counts once the button of its form is pressed. What applies at once is a `Switch`. -->
<label class={['checkbox', { disabled }]}>
  <input type="checkbox" bind:checked {disabled} aria-labelledby="{id}-label" aria-describedby={hint ? `${id}-hint` : undefined} onchange={() => onchange?.(checked)} />
  <span class="box" aria-hidden="true"><Icon name="check" size={1} /></span>
  <span class="words"><span class="label" id="{id}-label">{label}</span>{#if hint}<span class="muted small" id="{id}-hint">{hint}</span>{/if}</span>
</label>

<style>
  .checkbox { position: relative; display: flex; align-items: start; gap: var(--space-3); width: fit-content; min-height: var(--control-height); padding-block: calc((var(--control-height) - 1lh) / 2); cursor: pointer; }
  input { position: absolute; inset: 0; opacity: 0; width: 100%; height: 100%; margin: 0; cursor: inherit; }
  /* On the first line of the words. */
  .box {
    display: grid; place-items: center; flex: none; width: 1.25rem; height: 1.25rem; margin-top: calc((1lh - 1.25rem) / 2);
    border: var(--stroke) solid var(--control); border-radius: min(var(--radius-control), 0.25rem); background: var(--panel-2); color: var(--accent-ink);
  }
  .box > :global(svg) { visibility: hidden; }
  input:checked + .box > :global(svg) { visibility: visible; }
  .words { display: grid; max-width: var(--measure); }
  .label { font-weight: 500; }
  input:checked + .box { background: var(--accent); border-color: transparent; }
  .disabled { cursor: default; }
  .disabled, .disabled .muted { color: var(--off); }
  .disabled input + .box { background: var(--track); border-color: transparent; }
  .disabled input:checked + .box { color: var(--off); }
  input:focus-visible + .box { outline: 2px solid var(--accent); outline-offset: 2px; }
  /* Windows paints all words in one colour in its contrast themes: what is not available takes the grey it has for that. */
  @media (forced-colors: active) {
    .disabled, .disabled .muted, .disabled input + .box, .disabled input:checked + .box { color: GrayText; border-color: GrayText; }
  }
</style>
