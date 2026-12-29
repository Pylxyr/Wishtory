<script lang="ts">
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import { toasts } from '../state/toasts.svelte';
  import { aimed, fieldOf, giveBack } from './hand-on';
  import IconButton from './IconButton.svelte';
  import { opens } from './opens';
  import ToastList from './ToastList.svelte';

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
  /** Stands for this dialog among the places a short message can come to. */
  const place = {};

  /**
   * The field somebody is in stays in view, with its name above it and the words below: also when a message takes room from
   * the body, and when the words that say what is wrong only come now. Never while a button is held down, or what it was pressed on
   * would be somewhere else when it is let go: then it waits until the click is over.
   */
  function keepInView(body: HTMLElement) {
    let field: HTMLElement | undefined, whole: Element | null | undefined, room = { width: Infinity, height: Infinity }; // a message can come before the first size is known
    let pressed = false;
    const show = () => {
      if (pressed || !field || field !== document.activeElement) return;
      whole?.scrollIntoView({ block: 'nearest' });
      field.scrollIntoView({ block: 'nearest' }); // the field itself, where there is no room for all of it
    };
    const words = new MutationObserver(show);
    const size = new ResizeObserver(([{ contentRect: { width, height } }]) => {
      if (width < room.width || height < room.height) show();
      room = { width, height };
    });
    const came = ({ target }: FocusEvent) => {
      if (!(target instanceof HTMLElement) || !target.matches('input, select, textarea')) return;
      field = target;
      fieldOf.set(body.closest('dialog')!, field);
      whole = field.closest('.field, fieldset') ?? field.closest('label');
      words.disconnect();
      if (whole) words.observe(whole, { childList: true, characterData: true, subtree: true });
      show();
    };
    const press = () => { pressed = true; };
    const release = () => setTimeout(() => { pressed = false; show(); }); // the click itself comes right after the release
    size.observe(body);
    body.addEventListener('focusin', came);
    window.addEventListener('pointerdown', press, true);
    for (const end of ['pointerup', 'pointercancel']) window.addEventListener(end, release, true);
    return () => {
      size.disconnect();
      words.disconnect();
      window.removeEventListener('pointerdown', press, true);
      for (const end of ['pointerup', 'pointercancel']) window.removeEventListener(end, release, true);
    };
  }

  /**
   * Where a dialog starts: on its first field. Not on a link in its words or on what cannot be used, and in a group of radios on
   * the chosen one, because Space would change the choice. A page says otherwise with `data-autofocus`.
   */
  function start(node: HTMLElement): HTMLElement | null {
    const usable = ':is(input, select, textarea, button):not(:disabled)';
    const first = node.querySelector<HTMLElement>(`${usable}[data-autofocus], [data-autofocus] ${usable}`) ?? node.querySelector<HTMLElement>(confirm ? 'footer button' : `.body ${usable}`);
    const chosen = first?.matches('[type=radio]') && first.closest('fieldset, .body')!.querySelector<HTMLElement>('[type=radio]:checked:not(:disabled)');
    return chosen || first;
  }

  let dialog = $state<HTMLDialogElement>();
  $effect(() => {
    if (!open || !dialog) return;
    const node = dialog;
    return untrack(() => modal(node));
  });
  /**
   * The browser keeps focus inside a modal dialog and hands it back on closing; it only has to be closed properly. That is done as
   * soon as `open` is false: the page behind can be used while the dialog is still on its way out.
   */
  function modal(node: HTMLDialogElement) {
    const before = document.activeElement;
    typed = false;
    node.showModal();
    const leave = toasts.enter(place);
    const first = start(node); // not left to the browser, which would start on the box that scrolls when there is little room
    if (first) first.focus(); else if (document.activeElement?.matches('a')) node.focus();
    return () => {
      node.close();
      leave();
      giveBack(before);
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
   * it can also be about a time it was closed here, and must not close it when it was opened again since.
   */
  function closedByBrowser(node: HTMLDialogElement) {
    if (!open || node.open || !node.isConnected) return;
    if (locked) node.showModal(); else close();
  }
  /**
   * Enter that is held down goes on in whatever gets the focus meanwhile, and would send its form or press its button. Only the first
   * one counts, except where it is a new line.
   */
  function onlyOnce(e: KeyboardEvent) {
    if (e.key !== 'Enter' || !e.repeat || e.target instanceof HTMLTextAreaElement) return;
    e.preventDefault();
    e.stopPropagation();
  }
  /** A click outside closes, but not when the press began inside (selecting text), nor when it would lose something typed. */
  let pressedOutside = false, typed = false;
</script>

{#if open}
  <!-- A click outside lands on the dialog itself, whose content fills it completely (WebKitGTK has no `closedby`). -->
  <dialog class="cut opens rises" tabindex="-1" role={confirm ? 'alertdialog' : undefined} aria-labelledby={id} aria-describedby={confirm ? `${id}-body` : undefined} style:width="{width}rem" bind:this={dialog} transition:opens onclose={(e) => closedByBrowser(e.currentTarget)} oninput={() => { typed = true; }}
    oncancel={(e) => { e.preventDefault(); if (!locked) close(); }} onkeydowncapture={onlyOnce}
    onclickcapture={(e) => { if (!aimed(e)) { e.preventDefault(); e.stopPropagation(); } }}
    onpointerdown={(e) => { pressedOutside = e.target === e.currentTarget && !typed; }}
    onclick={(e) => { if (pressedOutside && e.target === e.currentTarget && !locked) close(); }}>
    <div class="content">
      <h2 {id}>{title}</h2>
      <div class="body" id="{id}-body" {@attach keepInView}>{@render children()}</div>
      <!-- Only what is in the dialog can be used, so what is said meanwhile stands here, and not over its buttons. -->
      <div class="said"><ToastList {place} /></div>
      {#if actions}<footer>{@render actions()}</footer>{/if}
      <!-- Last, so that a dialog opens with focus on what it is about: its first field, or its first button. -->
      <IconButton class="cross" icon="close" label="Close" disabled={locked} onclick={close} />
    </div>
  </dialog>
{/if}

<style>
  dialog {
    max-width: calc(100vw - 2 * var(--space-4)); max-height: none; padding: 0; overflow: hidden; border: 0; border-radius: var(--radius);
    --surface: var(--panel-2); --edge: var(--line); --cut: var(--cut-panel); position: fixed; background: none; color: var(--text); box-shadow: var(--float);
  }
  /* Title, messages and buttons stay in view; a long text scrolls between them. */
  .content { --edge: var(--space-5); display: flex; flex-direction: column; max-height: calc(100vh - 2 * var(--space-4)); }
  h2 { font-size: var(--size-h3); padding: var(--edge) calc(var(--edge) + var(--control-height)) var(--space-3) var(--edge); }
  .content > :global(.cross) { position: absolute; top: calc(var(--edge) - var(--space-2)); right: calc(var(--edge) - var(--space-2)); }
  .body { display: grid; gap: var(--space-4); overflow: auto; scroll-padding-block: var(--space-2); min-height: 0; padding: var(--space-1) var(--edge) var(--edge); }
  .said { flex: none; max-height: 40vh; overflow: auto; }
  .said:has(:global([data-message]:not([inert]))) { padding: var(--space-3) var(--edge) var(--edge); }
  .body:has(+ .said :global([data-message]:not([inert]))) { padding-bottom: var(--space-1); } /* so that what is scrolled ends short of the messages */
  footer { display: flex; flex-wrap: wrap; justify-content: end; gap: var(--space-3); padding: var(--space-4) var(--edge); border-top: 1px solid var(--line); }
  @media (max-width: 639.98px), (max-height: 559.98px) { .content { --edge: var(--space-4); } }
  /* Lower than any real window, so one that was zoomed in: there is no room to keep anything in view, and all of it scrolls. */
  @media (max-height: 399.98px) { .content { overflow: auto; } .body, .said { flex: none; max-height: none; overflow: visible; } }
</style>
