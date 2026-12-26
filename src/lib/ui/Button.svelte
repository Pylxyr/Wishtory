<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon, { type IconName } from './Icon.svelte';

  interface Props extends HTMLButtonAttributes {
    /** `primary` once per view, for what the page is for; `danger` for what cannot be undone; `quiet` has no outline. */
    kind?: 'primary' | 'plain' | 'quiet' | 'danger';
    small?: boolean;
    /** Before the words. `down`, for a button that opens a list, stands after them. */
    icon?: IconName;
    /** Shows that it is working and ignores clicks meanwhile, without losing keyboard focus or changing its width. */
    busy?: boolean;
    children: Snippet;
  }
  let { kind = 'plain', small = false, icon, busy = false, children, onclick, class: extra, ...rest }: Props = $props();
</script>

<button type="button" {...rest} class={['button', 'cut', kind, { small, busy, bare: !icon }, extra]} aria-busy={busy || undefined} aria-disabled={busy || undefined}
  onclick={busy ? undefined : onclick}>
  {#if busy}<span class="turning"><Icon name="refresh" size={1} /></span>{:else if icon && icon !== 'down'}<Icon name={icon} size={1} />{/if}
  {@render children()}
  {#if icon === 'down' && !busy}<Icon name="down" size={1} />{/if}
</button>

<style>
  .button {
    --side: var(--space-5); --surface: transparent; --edge: var(--control); --cut: var(--cut-control);
    display: inline-flex; align-items: center; justify-content: center; gap: var(--space-2); flex: none;
    min-height: var(--control-height); padding: 0 var(--side); border-radius: var(--radius-control);
    font-weight: 600; white-space: nowrap; user-select: none;
    transition: transform var(--quick) var(--ease-out);
  }
  .small { --side: var(--space-4); min-height: var(--control-height-small); font-size: var(--size-small); }
  .primary { --surface: var(--accent); --edge: transparent; color: var(--accent-ink); }
  .quiet { --edge: transparent; }
  .danger { --edge: var(--err); color: var(--err); }

  /* The lift under the pointer is a layer that fades in, so nothing repaints but its opacity. */
  .button::after {
    content: ''; position: absolute; inset: 0; border-radius: inherit; clip-path: var(--shape); background: currentColor; opacity: 0; pointer-events: none;
    transition: opacity var(--quick);
  }
  .primary::after { background: var(--text); } /* away from the colour of its words, which stay as clear as before */
  @media (hover: hover) and (pointer: fine) { .button:hover:not(:disabled, .busy)::after { opacity: 0.1; } }
  .button:active:not(:disabled, .busy) { transform: scale(0.97); }
  /* A flat grey face without a line: a paler button would still look like one to press. */
  .button:disabled { --surface: var(--hover); --edge: transparent; color: var(--off); }
  .quiet:disabled { --surface: transparent; }
  .busy { cursor: progress; }
  /* The sign that it is working takes its room (1rem wide and a gap of 0.5) from the sides, so the button keeps its width. */
  .busy.bare { padding: 0 calc(var(--side) - 0.75rem); }

  /* Shows after a moment, so what is done at once never flashes it. */
  .turning { display: inline-flex; align-items: center; }
  .turning::before { content: '\200b'; } /* the first thing in a button says which line it stands on: the one of its words */
  .turning > :global(svg) { animation: appear var(--instant) var(--instant) both; }
  :global(:root[data-motion='on']) .turning > :global(svg) { animation: turn 600ms linear infinite, appear var(--instant) var(--instant) both; }
  @keyframes turn { to { transform: rotate(1turn); } }
  @keyframes appear { from { opacity: 0; } }
</style>
