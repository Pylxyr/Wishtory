<script lang="ts">
  // How Wishtory looks. Every choice takes effect at once and is kept.
  import { GAMES } from '../../lib/domain/games';
  import { FOLLOW_GAME, palette, THEMES } from '../../lib/domain/themes';
  import { prefs, theme } from '../../lib/state';
  import { Choice, Panel, Swatches, Switch } from '../../lib/ui';

  const brightness = [{ id: 'system', label: 'System' }, { id: 'dark', label: 'Dark' }, { id: 'light', label: 'Light' }] as const;
  /** Each in the brightness that is on. "Follow the game" is the three games' own, side by side. */
  const themes = $derived([
    { value: FOLLOW_GAME, label: 'Follow the game', looks: GAMES.map((game) => palette(FOLLOW_GAME, theme.dark, game)) },
    ...THEMES.map((t) => ({ value: t.id, label: t.name, looks: [palette(t.id, theme.dark, 'genshin')] }))
  ]);
</script>

<Panel title="Look">
  <div class="choices">
    <Choice label="Brightness" options={brightness} bind:value={prefs.mode} />
    <Swatches label="Theme" options={themes} bind:value={prefs.themeId} />
  </div>
  <Switch label="Show animations" hint="Off holds the backdrop still and makes every change happen at once." bind:checked={prefs.motion} />
</Panel>

<style>
  .choices { display: grid; justify-items: start; gap: var(--space-4); margin-bottom: var(--space-4); }
</style>
