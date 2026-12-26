<script lang="ts">
  // A whole number, typed or stepped with the arrow keys; empty is null. With `slider` it can also be dragged.
  import { groupDigits } from '../domain/format';

  interface Props {
    label: string;
    /** Only where the words around the field say what it is, such as "With [62] pulls saved". */
    hideLabel?: boolean;
    value: number | null;
    max?: number;
    hint?: string;
    /** Adds a slider from 0 to here. A larger number can still be typed, up to `max`. */
    slider?: number;
    onchange?: (value: number | null) => void;
  }
  let { label, hideLabel = false, value = $bindable(), max = 9999, hint, slider, onchange }: Props = $props();
  const id = $props.id();

  function set(next: number | null) {
    next = next === null ? null : Math.max(0, Math.min(max, Math.round(next)));
    if (next === value) return;
    value = next;
    onchange?.(value);
  }
  function typed(input: HTMLInputElement) {
    const digits = input.value.replace(/\D/g, ''); // "1,200" and "1 200" too
    set(digits ? Number(digits) : null);
    // What is not a number never shows, and the field says the same as the value.
    const shown = value === null ? '' : String(value);
    if (input.value !== shown) input.value = shown;
  }
  function onkeydown(e: KeyboardEvent) {
    const step = { ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10 }[e.key];
    if (!step || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    set((value ?? 0) + step);
  }
</script>

<span class={['field', 'number', { inline: hideLabel, sliding: slider }]}>
  <label class={hideLabel ? 'visually-hidden' : 'name'} for={id}>{label}</label>
  <input class="control digits" {id} type="text" inputmode="numeric" autocomplete="off" role="spinbutton" aria-valuemin="0" aria-valuemax={max} aria-valuenow={value ?? undefined}
    aria-valuetext={value === null ? 'Empty' : groupDigits(value)} aria-describedby={hint ? `${id}-hint` : undefined} style:--digits={String(max).length}
    value={value ?? ''} oninput={(e) => typed(e.currentTarget)} {onkeydown} />
  {#if slider}
    <input class="slider" type="range" min="0" max={slider} aria-label={label} value={Math.min(value ?? 0, slider)} style:--share={Math.min(1, (value ?? 0) / slider)}
      oninput={(e) => set(Number(e.currentTarget.value))} />
  {/if}
  {#if hint}<span class="hint" id="{id}-hint">{hint}</span>{/if}
</span>

<style>
  .number { justify-items: start; }
  .inline { display: inline-grid; vertical-align: middle; margin: 0 0.25em; }
  /* As wide as its largest number, so that it stands in a sentence without moving the words when a digit is added. It outweighs the
     width of every field in `fields.css`, whichever of the two files comes last. */
  .number .control { width: calc(var(--digits) * 1ch + 2 * var(--space-3) + 2 * var(--stroke)); min-width: var(--control-height); text-align: center; font-weight: 600; }
  .sliding { grid-template-columns: auto minmax(0, 1fr); column-gap: var(--space-4); align-items: center; }
  .sliding > :global(.name), .sliding > .hint { grid-column: 1 / -1; }

  .slider { appearance: none; width: 100%; height: var(--control-height); margin: 0; background: none; cursor: pointer; }
  .slider::-webkit-slider-runnable-track {
    height: 0.25rem; border-radius: var(--radius-control);
    background: linear-gradient(to right, var(--accent) calc(var(--share) * (100% - 1.25rem) + 0.625rem), var(--track) 0);
  }
  .slider::-webkit-slider-thumb { appearance: none; width: 1.25rem; height: 1.25rem; margin-top: -0.5rem; border-radius: min(var(--radius-control), 50%); background: var(--accent); }
  .slider:focus-visible { outline: none; }
  @media (forced-colors: active) { .slider { forced-color-adjust: none; --accent: Highlight; --track: GrayText; } } /* it is made of surfaces only */
  .slider:focus-visible::-webkit-slider-thumb { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
