import { tick } from 'svelte';
import { GAMES } from '../lib/domain/games';
import { refresh, session } from '../lib/state';

/** Opens History and puts the cursor in its search field: the page's only `<TextField type="search">`. */
async function searchHistory(): Promise<void> {
  await session.openPage('history');
  await tick();
  const field = document.querySelector<HTMLInputElement>('#page input[type=search]');
  field?.focus();
  field?.select();
}

/** The keys that work on every page. They are listed in docs/using.md. */
export function onShortcut(e: KeyboardEvent): void {
  const command = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey;
  const key = e.key.toLowerCase();
  const act = ((): (() => unknown) | null => {
    // Alt with a number is how it was before; it does no harm to keep.
    const game = command || (e.altKey && !e.ctrlKey) ? GAMES[Number(key) - 1] : undefined;
    if (game) return () => session.openGame(game);
    if (command && key === 'r') return () => refresh.start();
    if (command && key === 'f') return searchHistory;
    if (command && key === ',') return () => session.openPage('settings');
    if (e.key === 'F1') return () => session.openPage('about');
    return null;
  })();
  if (!act) return;
  e.preventDefault(); // the web view would reload on Ctrl+R and search the page on Ctrl+F
  if (!e.repeat && !document.querySelector('dialog[open]')) act();
}
