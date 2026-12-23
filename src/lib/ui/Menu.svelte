<script module lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import type { IconName } from './Icon.svelte';

  export interface MenuItem {
    label: string;
    /** A second, quieter line. */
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
  import { tick, type Snippet } from 'svelte';
  import { createAttachmentKey } from 'svelte/attachments';
  import Icon from './Icon.svelte';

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
    place(menu);
    const list = rows();
    (first === 'last' ? list.at(-1) : list.find((r) => r.ariaChecked === 'true') ?? list[0])?.focus();
  }

  /** Under the button and lined up with its right edge, but always inside the window. */
  function place(node: HTMLElement) {
    const at = opener.getBoundingClientRect(), box = node.getBoundingClientRect(), edge = 8;
    const below = at.bottom + 6;
    node.style.left = `${Math.max(edge, Math.min(at.right - box.width, innerWidth - box.width - edge))}px`;
    node.style.top = `${Math.max(edge, below + box.height > innerHeight - edge ? at.top - 6 - box.height : below)}px`;
  }

  function close(returnFocus = true) {
    if (!open) return;
    open = false;
    if (returnFocus) opener.focus();
  }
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

<svelte:window onblur={() => close(false)} onresize={() => close(false)} />
<svelte:document onpointerdowncapture={(e) => { if (open && outside(e.target)) close(false); }} />

{@render trigger(triggerProps)}
{#if open}
  <div class="menu" {id} role="menu" tabindex="-1" aria-label={label} popover="manual" bind:this={menu} {onkeydown}>
    {#each items as item (item.label)}
      {#if item.separate}<hr />{/if}
      <button type="button" role={item.checked === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={item.checked} tabindex="-1" disabled={item.disabled}
        onclick={() => choose(item)} onpointermove={(e) => e.currentTarget.focus()}>
        <span class="mark">{#if item.checked}<Icon name="check" size={16} />{:else if item.icon}<Icon name={item.icon} size={16} />{/if}</span>
        <span class="words">{item.label}{#if item.detail}<span class="muted">{item.detail}</span>{/if}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed; inset: auto; margin: 0; padding: 6px; min-width: 220px; max-width: 340px; max-height: calc(100vh - 16px); overflow: auto;
    border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--panel-2); color: var(--text);
    box-shadow: 0 14px 40px #0006; animation: open var(--quick) var(--ease-out);
  }
  @keyframes open { from { opacity: 0; transform: translateY(-6px); } }
  button { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 38px; padding: 6px 12px 6px 8px; border-radius: calc(var(--radius-control) - 5px); text-align: left; }
  button:focus { outline: none; background: var(--accent); color: var(--accent-ink); }
  button:focus .muted { color: inherit; }
  button:disabled { opacity: 0.5; }
  .mark { width: 16px; flex: none; }
  .words { display: grid; overflow-wrap: anywhere; }
  .words .muted { font-size: var(--size-small); }
  hr { border: 0; border-top: 1px solid var(--line); margin: 6px 0; }
</style>
