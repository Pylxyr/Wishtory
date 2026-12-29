<script lang="ts">
  // How many pulls the open account could make now. One number per account, the same on every page that asks for it.
  import { accountKey, MOST_PULLS, prefs } from '../state/prefs.svelte';
  import { session } from '../state/session.svelte';
  import NumberField from './NumberField.svelte';

  interface Props {
    /** Set where the words around it say what it is: "With [62] pulls saved". */
    hideLabel?: boolean;
    /** Adds a slider from 0 to here. */
    slider?: number;
  }
  let { hideLabel, slider }: Props = $props();
  const key = $derived(session.account ? accountKey(session.account) : null);
</script>

{#if key}
  <NumberField label="Pulls saved" max={MOST_PULLS} {hideLabel} {slider} bind:value={
    () => prefs.pullsToSpend[key] ?? null,
    (value) => { if (value === null) delete prefs.pullsToSpend[key]; else prefs.pullsToSpend[key] = value; }
  } />
{/if}
