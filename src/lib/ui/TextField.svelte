<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    label: string;
    /** Keeps the label for screen readers only, where the place already says what the field is for. */
    hideLabel?: boolean;
    value: string;
    hint?: string;
    /** What is wrong and how to put it right; shown in place of the hint. */
    error?: string | null;
  }
  let { label, hideLabel = false, value = $bindable(), hint, error, class: extra, ...rest }: Props = $props();
  const id = $props.id();
</script>

<div class={['field', extra]}>
  <label class={hideLabel ? 'visually-hidden' : 'name'} for={id}>{label}</label>
  <!-- The web view would otherwise remember what is typed here, a history link with its login key included. -->
  <input class="control" autocomplete="off" spellcheck="false" {...rest} {id} bind:value aria-invalid={error ? true : undefined}
    aria-describedby={error || hint ? `${id}-note` : undefined} />
  {#if error}<span class="error" id="{id}-note" role="alert">{error}</span>{:else if hint}<span class="hint" id="{id}-note">{hint}</span>{/if}
</div>
