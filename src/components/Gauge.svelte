<script lang="ts">
  import { countUp } from '../lib/motion';
  // A radial pity gauge: the value arc grows clockwise from the top, and the soft-pity zone is marked on the
  // track so it is clear how far away it is. The arcs are drawn as they are (nothing animates their length).
  let { value, max, soft = null, size = 92, note = '' }: { value: number; max: number; soft?: number | null; size?: number; note?: string } = $props();
  const R = 40;
  const C = 2 * Math.PI * R;
  const share = $derived(Math.min(1, value / Math.max(1, max)));
  const softAt = $derived(soft != null && soft < max ? soft / max : null);
  const inSoft = $derived(soft != null && value >= soft);
</script>

<div class="gauge" style="--size:{size}px" role="img" aria-label="{value} of {max} pulls{soft != null ? `, soft pity from ${soft}` : ''}{note ? `, ${note}` : ''}">
  <svg viewBox="0 0 100 100" aria-hidden="true">
    <circle class="track" cx="50" cy="50" r={R} />
    {#if softAt != null}<circle class="zone" cx="50" cy="50" r={R} stroke-dasharray="{C * (1 - softAt)} {C}" stroke-dashoffset={-C * softAt} />{/if}
    {#if share > 0}<circle class="val" class:soft={inSoft} cx="50" cy="50" r={R} stroke-dasharray="{C * share} {C}" />{/if}
  </svg>
  <span class="mid"><b class="num" use:countUp={{ value, ms: 700 }}>0</b><small class="num">/ {max}</small></span>
</div>
