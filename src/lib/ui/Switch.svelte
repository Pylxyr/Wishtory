<script lang="ts">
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

<label class={['switch', { disabled }]}>
  <span class="words"><b id="{id}-label">{label}</b>{#if hint}<span class="muted small" id="{id}-hint">{hint}</span>{/if}</span>
  <input type="checkbox" role="switch" bind:checked {disabled} aria-labelledby="{id}-label" aria-describedby={hint ? `${id}-hint` : undefined} onchange={() => onchange?.(checked)} />
  <span class="track" aria-hidden="true"></span>
</label>

<style>
  .switch { position: relative; display: flex; align-items: center; gap: var(--space-5); min-height: var(--control-height); cursor: pointer; }
  .words { display: grid; max-width: var(--measure); }
  input { position: absolute; opacity: 0; width: 100%; height: 100%; margin: 0; cursor: inherit; }
  .track { position: relative; flex: none; margin-left: auto; width: 2.75rem; height: 1.5rem; border: var(--stroke) solid var(--control); border-radius: var(--radius-control); background: var(--panel-2); }
  .track::after {
    content: ''; position: absolute; top: calc(0.25rem - var(--stroke)); left: calc(0.25rem - var(--stroke)); width: 1rem; height: 1rem; border-radius: calc(var(--radius-control) - var(--space-1)); background: var(--muted);
    transition: transform var(--quick) var(--ease-out);
  }
  input:checked + .track { background: var(--accent); border-color: transparent; }
  input:checked + .track::after { background: var(--accent-ink); transform: translateX(1.25rem); }
  .disabled { cursor: default; }
  .disabled, .disabled .muted { color: var(--off); }
  .disabled input + .track { background: var(--track); border-color: transparent; }
  .disabled input + .track::after { background: var(--off); }
  input:focus-visible + .track { outline: 2px solid var(--accent); outline-offset: 2px; }
  /* Windows paints every surface in one colour in its contrast themes, so the knob and what is on need theirs by name. */
  @media (forced-colors: active) {
    .track, .track::after { forced-color-adjust: none; }
    .track { background: Canvas; border-color: ButtonText; }
    .track::after { background: ButtonText; }
    input:checked + .track { background: Highlight; border-color: Highlight; }
    input:checked + .track::after { background: HighlightText; }
    .disabled input + .track { background: Canvas; border-color: GrayText; }
    .disabled input + .track::after { background: GrayText; }
  }
</style>
