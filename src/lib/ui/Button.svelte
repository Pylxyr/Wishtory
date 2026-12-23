<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon, { type IconName } from './Icon.svelte';

  interface Props extends HTMLButtonAttributes {
    /** `primary` once per view, for what the page is for; `danger` for what cannot be undone; `quiet` has no outline. */
    kind?: 'primary' | 'plain' | 'quiet' | 'danger';
    small?: boolean;
    icon?: IconName;
    /** Shows that it is working and ignores clicks meanwhile, without losing keyboard focus. */
    busy?: boolean;
    children: Snippet;
  }
  let { kind = 'plain', small = false, icon, busy = false, children, onclick, class: extra, ...rest }: Props = $props();
</script>

<button type="button" {...rest} class={['button', kind, { small, busy }, extra]} aria-disabled={busy || undefined} onclick={busy ? undefined : onclick}>
  {#if busy}<span class="turning"><Icon name="refresh" size={small ? 15 : 17} /></span>{:else if icon}<Icon name={icon} size={small ? 15 : 17} />{/if}
  {@render children()}
</button>

<style>
  .button {
    display: inline-flex; align-items: center; justify-content: center; gap: var(--space-2); flex: none;
    min-height: var(--control-height); padding: 0 20px; border: 1px solid var(--control); border-radius: var(--radius-control);
    font-weight: 600; white-space: nowrap; user-select: none; position: relative;
    transition: transform var(--quick) var(--ease-out);
  }
  .small { min-height: var(--control-height-small); padding: 0 14px; font-size: 14px; }
  .primary { background: var(--accent); border-color: transparent; color: var(--accent-ink); }
  .quiet { border-color: transparent; }
  .danger { border-color: var(--err); color: var(--err); }

  /* The lift under the pointer is a layer that fades in, so nothing repaints but its opacity. */
  .button::before {
    content: ''; position: absolute; inset: -1px; border-radius: inherit; background: currentColor; opacity: 0; pointer-events: none;
    transition: opacity var(--quick);
  }
  .button:hover:not(:disabled, .busy)::before { opacity: 0.1; }
  .button:active:not(:disabled, .busy) { transform: scale(0.97); }
  .button:disabled { opacity: 0.5; }
  .busy { cursor: progress; }

  .turning { display: inline-flex; animation: turn 900ms linear infinite; }
  @keyframes turn { to { transform: rotate(1turn); } }
</style>
