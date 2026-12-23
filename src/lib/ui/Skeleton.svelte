<script lang="ts">
  /** Holds the place of something that is loading, at its real size. It fades in late, so a quick answer never flashes it. */
  let { height = 20, width = '100%' }: { height?: number | string; width?: number | string } = $props();
  const css = (size: number | string) => (typeof size === 'number' ? `${size}px` : size);
</script>

<div class="skeleton" aria-hidden="true" style:height={css(height)} style:width={css(width)}></div>

<style>
  .skeleton { max-width: 100%; border-radius: var(--radius-control); background: var(--track); animation: appear 200ms 150ms both, breathe 1.6s 350ms ease-in-out infinite alternate; }
  @keyframes appear { from { opacity: 0; } to { opacity: 0.7; } }
  @keyframes breathe { from { opacity: 0.7; } to { opacity: 0.35; } }
  :global(:root[data-motion='off']) .skeleton { animation: none; opacity: 0.6; }
</style>
