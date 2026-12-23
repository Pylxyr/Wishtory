<script lang="ts">
  import { GAMES, INFO } from '../lib/domain/games';
  import { isGamePage } from '../lib/domain/pages';
  import { session } from '../lib/state';
  import { Icon, tip } from '../lib/ui';
  import { appNotes } from './notes.svelte';

  const inGame = $derived(isGamePage(session.page));
  const notes = $derived(Object.values(appNotes()).filter((n) => n !== null));
  const settings = $derived(['Open settings', ...notes].join('. '));
</script>

<nav class="rail" aria-label="Games and settings">
  {#each GAMES as game, i (game)}
    {const on = $derived(inGame && session.game === game)}
    <button type="button" class={['tile', { on }]} aria-label={INFO[game].name} aria-current={on ? 'page' : undefined}
      {@attach tip(INFO[game].name, { keys: `Ctrl+${i + 1}`, side: 'right' })} onclick={() => session.openGame(game)}>{INFO[game].abbr}</button>
  {/each}
  <span class="space"></span>
  <button type="button" class={['tile', { on: !inGame }]} aria-label={settings} aria-current={inGame ? undefined : 'page'}
    {@attach tip(settings, { keys: 'Ctrl+,', side: 'right' })} onclick={() => session.openPage('settings')}>
    <Icon name="settings" size={1.5} />{#if notes.length}<span class="dot"></span>{/if}
  </button>
</nav>

<style>
  .rail { display: flex; flex-direction: column; align-items: center; gap: var(--space-2); padding: var(--space-3) 0 var(--space-4); overflow: auto; scrollbar-width: none; background: color-mix(in oklab, var(--bg) 55%, transparent); }
  .space { flex: 1; }
  .tile {
    position: relative; display: grid; place-items: center; flex: none; width: 3rem; height: 3rem; border-radius: var(--radius-control);
    color: var(--muted); font-size: var(--size-small); font-weight: 600; transition: transform var(--quick) var(--ease-out);
  }
  .tile:hover { color: var(--text); background: var(--hover); }
  .tile:active { transform: scale(0.97); }
  .tile.on { background: var(--accent); color: var(--accent-ink); }
  .tile:focus-visible { outline-offset: 1px; }
  .dot { position: absolute; top: 0.5rem; right: 0.5rem; width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--gold); }
  .on .dot { background: var(--accent-ink); }
</style>
