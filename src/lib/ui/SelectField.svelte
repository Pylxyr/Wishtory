<script lang="ts" generics="Value extends string">
  interface Props {
    label: string; hideLabel?: boolean;
    options: readonly { value: Value; label: string }[];
    value: Value;
    disabled?: boolean;
    onchange?: (value: Value) => void;
  }
  let { label, hideLabel = false, options, value = $bindable(), disabled = false, onchange }: Props = $props();
  const id = $props.id();
</script>

<div class="field">
  <label class={hideLabel ? 'visually-hidden' : 'name'} for={id}>{label}</label>
  <select class="control" {id} {disabled} bind:value onchange={() => onchange?.(value)}>
    {#each options as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
  </select>
</div>

<style>
  select.control {
    appearance: none; padding-right: 34px; background-repeat: no-repeat;
    background-image: linear-gradient(45deg, transparent 50%, var(--muted) 50%), linear-gradient(-45deg, transparent 50%, var(--muted) 50%);
    background-size: 5px 5px; background-position: right 17px center, right 12px center; text-overflow: ellipsis;
  }
  /* The list itself is drawn by the system, which does not know the theme. */
  option { background: var(--panel-2); color: var(--text); }
</style>
