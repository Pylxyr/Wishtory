<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon, { type IconName } from './Icon.svelte';

  interface Props extends HTMLButtonAttributes {
    icon: IconName;
    /** What the button does. Shown as a tooltip and read out. */
    label: string;
    size?: number;
  }
  let { icon, label, size = 18, class: extra, ...rest }: Props = $props();
</script>

<button type="button" title={label} aria-label={label} {...rest} class={['icon-button', extra]}><Icon name={icon} {size} /></button>

<style>
  .icon-button {
    display: inline-grid; place-items: center; flex: none; width: 36px; height: 36px; border-radius: var(--radius-control);
    color: var(--muted); transition: transform var(--quick) var(--ease-out);
  }
  .icon-button:hover:not(:disabled) { color: var(--text); background: var(--hover); }
  .icon-button:active:not(:disabled) { transform: scale(0.94); }
  .icon-button:disabled { opacity: 0.5; }
</style>
