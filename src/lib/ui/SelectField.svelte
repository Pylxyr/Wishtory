<script lang="ts" generics="Value extends string">
  import Icon from './Icon.svelte';

  interface Props {
    label: string;
    options: readonly { value: Value; label: string }[];
    value: Value;
    disabled?: boolean;
    onchange?: (value: Value) => void;
  }
  let { label, options, value = $bindable(), disabled = false, onchange }: Props = $props();
  const id = $props.id();
</script>

<div class="field">
  <label class="name" for={id}>{label}</label>
  <span class="box">
    <select class="control" {id} {disabled} bind:value onchange={() => onchange?.(value)}>
      {#each options as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
    </select>
    <Icon name="down" size={1} />
  </span>
</div>

<style>
  .box { display: grid; grid-template-columns: minmax(0, 1fr); align-items: center; }
  .box > :global(*) { grid-area: 1 / 1; }
  .box > :global(svg) { justify-self: end; margin-right: var(--space-3); color: var(--muted); pointer-events: none; }
  select.control { appearance: none; padding-right: calc(2 * var(--space-3) + 1rem); text-overflow: ellipsis; }
  .box > select:disabled + :global(svg) { color: var(--off); }
  /* The list itself is drawn by the system, which does not know the theme. */
  option { background: var(--panel-2); color: var(--text); }
</style>
