<script lang="ts">
  import type { Snippet } from 'svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    open: boolean;
    /** Says what the dialog asks or shows: "Delete Lumine's 1,200 pulls?" */
    title: string;
    children: Snippet;
    /** The buttons at the bottom, the main one last. */
    actions?: Snippet;
    /** Runs whenever it closes, however that happened. */
    onclose?: () => void;
    /** Turns off closing with Escape, the cross or a click outside while something is being done. */
    locked?: boolean;
    width?: number;
  }
  let { open = $bindable(), title, children, actions, onclose, locked = false, width = 480 }: Props = $props();
  const id = $props.id();

  /** The browser keeps focus inside a modal dialog and hands it back on closing; it only has to be closed properly. */
  function modal(node: HTMLDialogElement) {
    const before = document.activeElement;
    node.showModal();
    return () => {
      node.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }
  function close() {
    if (!open) return;
    open = false;
    onclose?.();
  }
  /** A press that began inside, such as selecting text and letting go outside, does not close. */
  let pressedOutside = false;
</script>

{#if open}
  <!-- A click outside lands on the dialog itself, whose content fills it completely (WebKitGTK has no `closedby`).
       `onclose` is there because browsers let a second Escape through even when the first was refused. -->
  <dialog aria-labelledby={id} style:width="{width}px" {@attach modal} onclose={close}
    oncancel={(e) => { e.preventDefault(); if (!locked) close(); }}
    onpointerdown={(e) => { pressedOutside = e.target === e.currentTarget; }}
    onclick={(e) => { if (pressedOutside && e.target === e.currentTarget && !locked) close(); }}>
    <div class="content">
      <header><h2 {id}>{title}</h2><IconButton icon="close" label="Close" disabled={locked} onclick={close} /></header>
      <div class="body">{@render children()}</div>
      {#if actions}<footer>{@render actions()}</footer>{/if}
    </div>
  </dialog>
{/if}

<style>
  dialog {
    max-width: calc(100vw - 48px); max-height: calc(100vh - 48px); padding: 0; border: 1px solid var(--line); border-radius: var(--radius);
    background: var(--panel-2); color: var(--text); box-shadow: 0 24px 80px #0008; animation: rise var(--calm) var(--ease-out);
  }
  dialog::backdrop { background: #0009; animation: dim var(--calm); }
  @keyframes rise { from { opacity: 0; transform: translateY(16px) scale(0.98); } }
  @keyframes dim { from { opacity: 0; } }
  .content { padding: var(--space-5); display: grid; gap: var(--space-4); }
  header { display: flex; align-items: start; gap: var(--space-4); }
  h2 { flex: 1; font-size: var(--size-h3); line-height: 1.25; padding-top: 5px; }
  .body { display: grid; gap: var(--space-4); }
  footer { display: flex; flex-wrap: wrap; justify-content: end; gap: var(--space-3); margin-top: var(--space-2); }
</style>
