<script lang="ts">
  import { GAMES, INFO } from '../lib/domain/games';
  import { isGamePage } from '../lib/domain/pages';
  import { session } from '../lib/state';
  import { Icon } from '../lib/ui';
  import { appNotes } from './notes.svelte';

  const inGame = $derived(isGamePage(session.page));
  const notes = $derived(Object.values(appNotes()).filter((n) => n !== null));
</script>

<nav class="rail" aria-label="Games and app">
  {#each GAMES as game, i (game)}
    {const on = $derived(inGame && session.game === game)}
    <button type="button" class={['tile', { on }]} title="{INFO[game].name} (Ctrl+{i + 1})" aria-label={INFO[game].name} aria-current={on ? 'page' : undefined}
      onclick={() => session.openGame(game)}>{INFO[game].abbr}</button>
  {/each}
  <span class="space"></span>
  <button type="button" class={['tile', { on: !inGame }]} title="Wishtory: import, accounts, settings (Ctrl+,)" aria-current={inGame ? undefined : 'page'}
    aria-label={['Wishtory: import, accounts, settings', ...notes].join('. ')} onclick={() => session.openApp()}>
    <Icon name="settings" size={22} />{#if notes.length}<span class="dot"></span>{/if}
  </button>
</nav>

<style>
  .rail { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 18px 0; background: color-mix(in oklab, var(--bg) 55%, transparent); }
  .space { flex: 1; }
  .tile {
    position: relative; display: grid; place-items: center; width: 48px; height: 48px; border-radius: calc(var(--radius) * 0.8);
    color: var(--muted); font-size: 13px; font-weight: 600; transition: transform var(--quick) var(--ease-out);
  }
  .tile:hover { color: var(--text); background: var(--hover); }
  .tile:active { transform: scale(0.95); }
  .tile.on { background: var(--accent); color: var(--accent-ink); }
  .dot { position: absolute; top: 8px; right: 8px; width: 8px; height: 8px; border-radius: 50%; background: var(--gold); }
  .on .dot { background: var(--accent-ink); }
</style>
