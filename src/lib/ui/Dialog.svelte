<script lang="ts">
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import { focusPage } from './hand-on';
  import IconButton from './IconButton.svelte';

  interface Props {
    open: boolean;
    /** Says what the dialog asks or does: "Use a history link". */
    title: string;
    children: Snippet;
    /** The buttons at the bottom, the safe one first and the main one last. */
    actions?: Snippet;
    /** Runs once each time it closes, however that happened. The place to forget what was typed. */
    onclose?: () => void;
    /**
     * For a question before something is lost or overwritten. Focus starts on the first button, the safe one, and a
     * screen reader hears the whole question. The title names what is lost: "Delete Lumine's 1,200 pulls?"
     */
    confirm?: boolean;
    /** Turns off closing with Escape, the cross or a click outside while something is being done. */
    locked?: boolean;
    /** In rem. It never gets wider than the window. */
    width?: number;
  }
  let { open = $bindable(), title, children, actions, onclose, confirm = false, locked = false, width = 30 }: Props = $props();
  const id = $props.id();

  /** The browser keeps focus inside a modal dialog and hands it back on closing; it only has to be closed properly. */
  function modal(node: HTMLDialogElement) {
    const before = document.activeElement;
    typed = false;
    node.showModal();
    if (confirm) node.querySelector<HTMLElement>('footer button')?.focus();
    return () => {
      node.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus();
      else focusPage(); // the message its button stood in is settled
    };
  }
  const close = () => { open = false; };
  // `onclose` follows `open` itself, so it also runs when a button sets that to false, or when the whole page goes.
  let shown = false;
  function told() {
    if (!shown) return;
    shown = false;
    onclose?.();
  }
  $effect(() => { if (open) shown = true; else untrack(told); });
  onDestroy(told);
  /**
   * The browser closed it by itself, as it does on a second Escape even when the first was refused. This arrives late:
   * one from a dialog that is already gone must not close the one opened since.
   */
  function closedByBrowser(node: HTMLDialogElement) {
    if (!node.isConnected) return;
    if (locked) node.showModal(); else close();
  }
  /** A click outside closes, but not when the press began inside (selecting text), nor when it would lose something typed. */
  let pressedOutside = false, typed = false;
</script>

{#if open}
  <!-- A click outside lands on the dialog itself, whose content fills it completely (WebKitGTK has no `closedby`). -->
  <dialog class="cut" role={confirm ? 'alertdialog' : undefined} aria-labelledby={id} aria-describedby={confirm ? `${id}-body` : undefined} style:width="{width}rem" {@attach modal} onclose={(e) => closedByBrowser(e.currentTarget)} oninput={() => { typed = true; }}
    oncancel={(e) => { e.preventDefault(); if (!locked) close(); }}
    onpointerdown={(e) => { pressedOutside = e.target === e.currentTarget && !typed; }}
    onclick={(e) => { if (pressedOutside && e.target === e.currentTarget && !locked) close(); }}>
    <div class="content">
      <h2 {id}>{title}</h2>
      <div class="body" id="{id}-body">{@render children()}</div>
      {#if actions}<footer>{@render actions()}</footer>{/if}
      <!-- Last, so that a dialog opens with focus on what it is about: its first field, or its first button. -->
      <IconButton class="cross" icon="close" label="Close" disabled={locked} onclick={close} />
    </div>
  </dialog>
{/if}

<style>
  dialog {
    max-width: calc(100vw - 2 * var(--space-4)); max-height: none; padding: 0; overflow: hidden; border: 0; border-radius: var(--radius);
    --surface: var(--panel-2); --edge: var(--line); --cut: var(--cut-panel); position: fixed; background: none; color: var(--text); box-shadow: var(--float); animation: rise var(--calm) var(--ease-out);
  }
  dialog::backdrop { background: rgb(0 0 0 / 0.6); animation: dim var(--calm) var(--ease-out); }
  @keyframes rise { from { opacity: 0; transform: translateY(0.5rem); } }
  @keyframes dim { from { opacity: 0; } }
  /* Title and buttons stay in view; a long text scrolls between them. */
  .content { --edge: var(--space-5); display: flex; flex-direction: column; max-height: calc(100vh - 2 * var(--space-4)); }
  h2 { font-size: var(--size-h3); padding: var(--edge) calc(var(--edge) + var(--control-height)) var(--space-3) var(--edge); }
  .content > :global(.cross) { position: absolute; top: calc(var(--edge) - var(--space-2)); right: calc(var(--edge) - var(--space-2)); }
  .body { display: grid; gap: var(--space-4); overflow: auto; min-height: 0; padding: var(--space-1) var(--edge) var(--edge); }
  footer { display: flex; flex-wrap: wrap; justify-content: end; gap: var(--space-3); padding: var(--space-4) var(--edge); border-top: 1px solid var(--line); }
  @media (max-width: 639.98px), (max-height: 559.98px) { .content { --edge: var(--space-4); } }
</style>
