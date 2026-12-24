<script module lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import type { IconName } from './Icon.svelte';

  export interface MenuItem {
    label: string;
    /** A short figure at the right edge, level with the label: "1,200 pulls". */
    value?: string;
    /** A second, quieter line. A disabled item says here why it is. */
    detail?: string;
    icon?: IconName;
    /** Set for items of which one is chosen; it gets a tick. */
    checked?: boolean;
    /** Draws a line above, to set a group apart. */
    separate?: boolean;
    disabled?: boolean;
    onselect: () => void;
  }
  /** Spread these over the button that opens the menu. */
  export interface MenuTrigger {
    'aria-haspopup': 'menu'; 'aria-expanded': boolean; 'aria-controls': string;
    onclick: () => void; onkeydown: (e: KeyboardEvent) => void;
    [attachment: symbol]: Attachment<HTMLElement>;
  }
</script>

<script lang="ts">
  import { tick, untrack, type Snippet } from 'svelte';
  import { createAttachmentKey } from 'svelte/attachments';
  import { session } from '../state/session.svelte';
  import Icon from './Icon.svelte';
  import { place } from './place';

  interface Props {
    /** What the menu is about, for a screen reader. */
    label: string;
    items: readonly MenuItem[];
    /** The button that opens it: `{#snippet trigger(props)}<Button {...props}>…</Button>{/snippet}`. */
    trigger: Snippet<[MenuTrigger]>;
  }
  let { label, items, trigger }: Props = $props();

  const id = $props.id();
  let open = $state(false);
  let opener: HTMLElement;
  let menu = $state<HTMLElement>();

  const attachment = createAttachmentKey();
  const triggerProps = $derived<MenuTrigger>({
    'aria-haspopup': 'menu', 'aria-expanded': open, 'aria-controls': id,
    onclick: () => (open ? close() : show('chosen')),
    onkeydown: (e) => {
      if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
      e.preventDefault();
      void show(e.key === 'ArrowDown' ? 'chosen' : 'last');
    },
    [attachment]: (node) => { opener = node; }
  });

  const rows = () => [...(menu?.querySelectorAll<HTMLElement>('[role^=menuitem]:not(:disabled)') ?? [])];

  async function show(first: 'chosen' | 'last') {
    open = true;
    await tick();
    if (!menu) return;
    menu.showPopover(); // into the top layer, so no scrolling box can cut it off
    place(menu, opener, 'below-end');
    const list = rows();
    (first === 'last' ? list.at(-1) : list.find((r) => r.ariaChecked === 'true') ?? list[0])?.focus();
  }

  function close(returnFocus = true) {
    if (!open) return;
    open = false;
    if (returnFocus) opener.focus({ preventScroll: true });
  }
  // It belongs to the page it was opened on, and to the place its button had then. Another box may scroll meanwhile.
  $effect(() => { void session.view; untrack(close); });
  function choose(item: MenuItem) {
    close(); // first, so that a dialog this opens hands focus back to the button when it closes
    item.onselect();
  }

  function onkeydown(e: KeyboardEvent) {
    const list = rows(), at = list.indexOf(document.activeElement as HTMLElement);
    const typed = e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey && e.key !== ' ' ? e.key.toLowerCase() : null;
    if (e.key === 'Escape') close();
    else if (e.key === 'ArrowDown') list[(at + 1) % list.length]?.focus();
    else if (e.key === 'ArrowUp') list.at(at - 1)?.focus();
    else if (e.key === 'Home') list[0]?.focus();
    else if (e.key === 'End') list.at(-1)?.focus();
    else if (e.key === 'Tab') return close(); // focus goes on from the button, like after any other
    else if (typed) [...list.slice(at + 1), ...list.slice(0, at + 1)].find((r) => r.textContent?.trim().toLowerCase().startsWith(typed))?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation(); // Escape closes the menu, not the dialog it may stand in
  }

  const outside = (target: EventTarget | null) => target instanceof Node && !menu?.contains(target) && !opener.contains(target);
</script>

<svelte:window onblur={() => close()} onresize={() => close()} />
<svelte:document onpointerdowncapture={(e) => { if (open && outside(e.target)) close(false); }} onscrollcapture={(e) => { if (open && (e.target as Node).contains(opener)) close(); }} />

{@render trigger(triggerProps)}
{#if open}
  <div class="menu" {id} role="menu" tabindex="-1" aria-label={label} popover="manual" bind:this={menu} {onkeydown}>
    {#each items as item, i (i)}
      {#if item.separate}<hr />{/if}
      <button type="button" role={item.checked === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={item.checked} tabindex="-1" disabled={item.disabled}
        onclick={() => choose(item)} onpointermove={(e) => e.currentTarget.focus()}>
        <span class="mark">{#if item.checked}<Icon name="check" size={1} />{:else if item.icon}<Icon name={item.icon} size={1} />{/if}</span>
        <span class="label">{item.label}</span>
        {#if item.value}<span class="muted small">{item.value}</span>{/if}
        {#if item.detail}<span class="detail muted small">{item.detail}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed; inset: auto; margin: 0; padding: var(--space-1); min-width: 13.75rem; max-width: min(21.25rem, calc(100vw - 1rem)); max-height: calc(100vh - 1rem);
    overflow: auto; border: var(--stroke) solid var(--line); border-radius: var(--radius-control); background: var(--panel-2); color: var(--text);
    box-shadow: var(--float); animation: open var(--quick) var(--ease-out);
  }
  @keyframes open { from { opacity: 0; transform: translateY(-0.25rem); } }
  .menu:has(:focus-visible) { animation: none; } /* opened by a key, it is simply there */
  button {
    display: grid; grid-template-columns: 1rem minmax(0, 1fr) auto; align-content: center; align-items: baseline; column-gap: var(--space-2); width: 100%; min-height: 2.5rem; padding: var(--space-1) var(--space-3) var(--space-1) var(--space-2);
    border-radius: calc(var(--radius-control) - var(--space-1)); text-align: left;
  }
  button:focus { outline: none; background: var(--accent); color: var(--accent-ink); }
  button:focus .muted { color: inherit; }
  button:disabled { cursor: default; color: var(--muted); }
  .mark { display: grid; place-items: center; align-self: start; height: 1lh; } /* on the first line of the words */
  .label, .detail { overflow-wrap: anywhere; }
  .detail { grid-column: 2 / -1; }
  hr { border: 0; border-top: 1px solid var(--line); margin: var(--space-1) 0; }
</style>
