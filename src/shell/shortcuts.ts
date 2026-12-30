import { tick } from 'svelte';
import { GAMES } from '../lib/domain/games';
import { carryFocus } from '../lib/ui/hand-on';
import { refresh, session, startup } from '../lib/state';

/** Puts the cursor in the search of the page, its only `<TextField type="search">`. From a page without one it opens History. */
async function search(): Promise<void> {
  await session.openPage(session.page === 'collection' ? 'collection' : 'history');
  await tick();
  const field = document.querySelector<HTMLInputElement>('#page input[type=search]');
  field?.focus();
  field?.select();
}

/** The number of a key in the row of numbers. On a French keyboard that key writes "&" or "é" unless Shift is held. */
const numberOf = (e: KeyboardEvent): number => Number(/^Digit(\d)$/.exec(e.code)?.[1] ?? e.key);

/** What is written on a key; for Russian, Greek and other letters that are not Latin, what an English keyboard has there. */
function letterOf({ key, code }: KeyboardEvent): string {
  if (!/^\p{L}$/u.test(key) || /\p{Script=Latin}/u.test(key)) return key.toLowerCase();
  return code === 'Comma' ? ',' : code.replace(/^Key/, '').toLowerCase();
}

/** The keys that work on every page. They are listed in docs/using.md. */
export function onShortcut(e: KeyboardEvent): void {
  const command = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey;
  // Alt with a number is how it was before; it does no harm to keep. On the number block Windows types characters with it.
  const alt = e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey && !e.code.startsWith('Numpad');
  const letter = letterOf(e);
  const act = ((): (() => unknown) | null => {
    const game = command || alt ? GAMES[numberOf(e) - 1] : undefined;
    if (game) return () => carryFocus(() => session.openGame(game));
    if (command && letter === 'r') return () => refresh.start();
    if (command && letter === 'f') return () => carryFocus(search);
    if (command && letter === ',') return () => carryFocus(() => session.openPage('settings'));
    if (e.key === 'F1') return () => carryFocus(() => session.openPage('about'));
    return null;
  })();
  if (!act) return;
  e.preventDefault(); // the web view would reload on Ctrl+R and search the page on Ctrl+F
  if (e.repeat || document.querySelector('dialog[open]')) return;
  if (startup.phase !== 'failed') act();
  else if (letter === 'r') location.reload(); // like "Try again", the one thing on that screen
}
