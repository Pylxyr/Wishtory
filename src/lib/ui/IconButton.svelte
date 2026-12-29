<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon, { type IconName } from './Icon.svelte';
  import { tip } from './tip.svelte';

  interface Props extends HTMLButtonAttributes {
    icon: IconName;
    /** What the button does, starting with a verb: "Copy the link". Its name for a screen reader and its tooltip. */
    label: string;
    /** Its shortcut, shown in the tooltip: "Ctrl+C". */
    keys?: string;
    /** What has just come of pressing it, such as "Copied". It shows at once, in place of the tooltip. */
    says?: string;
  }
  let { icon, label, keys, says, class: extra, ...rest }: Props = $props();
</script>

<button type="button" aria-label={label} {...rest} class={['icon-button', extra]} {@attach says ? tip(says, { now: true }) : tip(label, { keys })}><Icon name={icon} size={1.25} /></button>

<style>
  .icon-button {
    display: inline-grid; place-items: center; flex: none; width: var(--control-height-small); height: var(--control-height-small); border-radius: var(--radius-control);
    color: var(--muted); transition: transform var(--quick) var(--ease-out);
  }
  @media (hover: hover) and (pointer: fine) { .icon-button:hover:not(:disabled) { color: var(--text); background: var(--hover); } }
  .icon-button:active:not(:disabled) { transform: scale(0.97); }
  .icon-button:disabled { color: var(--off); }
</style>
