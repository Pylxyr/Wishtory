<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    label: string;
    /** Only for a field that takes the place of the text it changes, such as a nickname in a list. */
    hideLabel?: boolean;
    value: string;
    hint?: string;
    /** What is wrong and how to put it right; shown in place of the hint until the person types again. */
    error?: string | null;
    /** Asked when the person leaves the field, unless it is empty: what is wrong, or null. */
    check?: (value: string) => string | null;
  }
  let { label, hideLabel = false, value = $bindable(), hint, error = $bindable(null), check, class: extra, onblur, oninput, ...rest }: Props = $props();
  const id = $props.id();
  const search = $derived(rest.type === 'search');
  let input: HTMLInputElement;

  /** For the first field that is wrong when a form is sent. */
  export function focus(): void { input.focus(); }
</script>

<div class={['field', extra]}>
  <label class={hideLabel ? 'visually-hidden' : 'name'} for={id}>{label}</label>
  <div class={['box', { search }]}>
    {#if search}<Icon name="search" size={1} />{/if}
    <!-- The web view would otherwise remember what is typed here, a history link with its login key included. -->
    <input class="control" autocomplete="off" spellcheck="false" {...rest} {id} bind:value bind:this={input} aria-invalid={error ? true : undefined}
      aria-describedby={error || hint ? `${id}-note` : undefined}
      onblur={(e) => { if (check && value.trim()) error = check(value); onblur?.(e); }}
      oninput={(e) => { error = null; oninput?.(e); }} />
    {#if search && value}<IconButton icon="close" label="Clear the search" onclick={() => { value = ''; input.focus(); }} />{/if}
  </div>
  {#if error}<span class="error" id="{id}-note" role="alert">{error}</span>{:else if hint}<span class="hint" id="{id}-note">{hint}</span>{/if}
</div>

<style>
  .box { position: relative; }
  .search > :global(svg) { position: absolute; left: var(--space-3); top: calc(50% - 0.5rem); color: var(--muted); pointer-events: none; }
  .search > .control { padding: 0 2.5rem 0 2.25rem; }
  .search > .control::-webkit-search-cancel-button { appearance: none; }
  .search > :global(button) { position: absolute; right: var(--space-1); top: calc(50% - var(--control-height-small) / 2); }
</style>
