<script lang="ts">
  import { GAMES, INFO } from '../lib/domain/games';
  import { isGamePage } from '../lib/domain/pages';
  import { palette } from '../lib/domain/themes';
  import { session, theme } from '../lib/state';
  import { GameMark, Icon, tip } from '../lib/ui';
  import { messages } from './messages.svelte';
  import { appNotes } from './notes.svelte';

  const inGame = $derived(isGamePage(session.page));
  /** What the app's own pages have to tell, and the news that waits for the next page. */
  const notes = $derived([...Object.values(appNotes()).filter((n) => n !== null), ...messages.held.map((s) => s.title)]);
  const settings = $derived(['Open settings', ...notes].join('. '));
</script>

<nav class="rail" aria-label="Games and settings">
  {#each GAMES as game, i (game)}
    {const on = $derived(inGame && session.game === game)}
    <!-- Each in its own game's hand and colour, whatever theme was chosen. The frame of the open one goes around its icon, not over it. -->
    <button type="button" class={['tile', 'cut', 'game']} data-game={game} style:--own={palette(INFO[game].themeId, theme.dark, game).accent} aria-label={INFO[game].name} aria-current={on ? 'page' : undefined}
      {@attach tip(INFO[game].name, { keys: `Ctrl+${i + 1}`, side: 'right' })} onclick={() => session.openGame(game)}><GameMark {game} size={3} /></button>
  {/each}
  <span class="space"></span>
  <button type="button" class={['tile', 'cut', { on: !inGame }]} aria-label={settings} aria-current={inGame ? undefined : 'page'}
    {@attach tip(settings, { keys: 'Ctrl+,', side: 'right' })} onclick={() => session.openPage('settings')}>
    <Icon name="settings" size={1.5} />{#if notes.length}<span class="dot"></span>{/if}
  </button>
</nav>

<style>
  .rail { display: flex; flex-direction: column; align-items: center; gap: var(--space-2); padding: var(--space-3) 0 var(--space-4); overflow: auto; scrollbar-width: none; background: color-mix(in oklab, var(--bg) 55%, transparent); }
  .space { flex: 1; }
  .tile {
    --surface: transparent; --edge: transparent; --cut: var(--cut-control);
    display: grid; place-items: center; flex: none; width: 3rem; height: 3rem; border-radius: var(--radius-control); color: var(--muted); transition: transform var(--quick) var(--ease-out);
  }
  .tile:not(.game)::after { content: ''; position: absolute; inset: 0; border-radius: inherit; clip-path: var(--shape); background: currentColor; opacity: 0; transition: opacity var(--quick); }
  @media (hover: hover) and (pointer: fine) {
    .tile:hover::after { opacity: 0.1; }
    .tile:not(.on):hover { color: var(--text); }
    .game:hover > :global(img) { opacity: 1; }
  }
  .game > :global(img) { opacity: 0.62; transition: opacity var(--quick) var(--ease-out); }
  .game:is([aria-current], :focus-visible) > :global(img) { opacity: 1; }
  .game[aria-current] { --surface: var(--own); --edge: var(--own); }
  :global(:root.by-key) .game > :global(img) { transition: none; }
  /* 3 pixels of frame on each side. Its place stays as large as before, so nothing moves; corner and cut are such that the frame is as wide along them. */
  .game[aria-current] > :global(img) { scale: 0.875; --corner: calc(max(0px, var(--radius-control) - 0.1875rem) / 0.875); --cut: calc(max(0px, var(--cut-control) - 0.11rem) / 0.875); }
  .tile:active { transform: scale(0.97); }
  .on { forced-color-adjust: none; } /* its own two colours belong together, also in a contrast theme */
  .on { --surface: var(--accent); color: var(--accent-ink); }
  .dot { position: absolute; top: 0.5rem; right: 0.5rem; width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--accent); }
  .on .dot { background: var(--accent-ink); }
  @media (forced-colors: active) {
    .tile:not(.on) .dot { forced-color-adjust: none; background: Highlight; }
    .game > :global(img) { opacity: 1; } /* the frame alone says which one is open */
    .game[aria-current] { --surface: Highlight; --edge: Highlight; }
    .game::before { forced-color-adjust: none; }
  }
</style>
