<script lang="ts">
  // How Wishtory looks. Every choice takes effect at once and is kept.
  import { THEMES } from '../../lib/domain/themes';
  import { prefs } from '../../lib/state';
  import { Choice, Panel, SelectField, Switch } from '../../lib/ui';

  const brightness = [{ id: 'system', label: 'System' }, { id: 'dark', label: 'Dark' }, { id: 'light', label: 'Light' }] as const;
  const themes = [{ value: 'game', label: 'Follow the game' }, ...THEMES.map((t) => ({ value: t.id, label: t.name }))];
</script>

<Panel title="Look">
  <div class="choices">
    <Choice label="Brightness" options={brightness} bind:value={prefs.mode} />
    <SelectField label="Theme" options={themes} bind:value={prefs.themeId} />
  </div>
  <Switch label="Show animations" hint="Off holds the backdrop still and makes every change happen at once." bind:checked={prefs.motion} />
</Panel>

<style>
  .choices { display: flex; flex-wrap: wrap; gap: var(--space-4) var(--space-5); margin-bottom: var(--space-4); }
</style>
