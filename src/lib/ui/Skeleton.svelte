<script lang="ts">
  /** Holds the place of something that is loading, at its real size. It shows after a moment, so a quick answer never flashes it, and keeps still. */
  let { height = 1.25, width = '100%' }: { /** In rem, or any CSS size. */ height?: number | string; width?: number | string } = $props();
  const css = (size: number | string) => (typeof size === 'number' ? `${size}rem` : size);
</script>

<div class="skeleton" aria-hidden="true" style:height={css(height)} style:width={css(width)}></div>

<style>
  .skeleton { max-width: 100%; border-radius: var(--radius-control); background: var(--track); opacity: 0.6; animation: appear var(--calm) var(--instant) var(--ease-out) both; }
  @keyframes appear { from { opacity: 0; } }
</style>
