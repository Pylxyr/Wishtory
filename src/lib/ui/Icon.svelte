<script module lang="ts">
  /** Line icons on a 24 by 24 grid. Add one here rather than drawing it in a page. */
  const PATHS = {
    refresh: 'M20 11a8 8 0 0 0-14.5-4M4 4v4h4M4 13a8 8 0 0 0 14.5 4M20 20v-4h-4',
    transfer: 'M8 4v13m0 0-4-4m4 4 4-4M16 20V7m0 0-4 4m4-4 4 4',
    accounts: 'M9 11.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7ZM2.5 20c.7-3.6 3.2-5.5 6.5-5.5s5.8 1.9 6.5 5.5M16 4.8a3.5 3.5 0 0 1 0 6.4M18 14.8c1.9.7 3.2 2.4 3.5 5.2',
    settings: 'M4 7h9m5 0h2M4 17h2m5 0h9M15.5 9.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM8.5 19.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z',
    info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18ZM12 11v6M12 7.5v.01',
    warning: 'M12 4 2.8 19.5h18.4L12 4ZM12 10v4.5M12 17v.01',
    check: 'm5 12.5 4.5 4.5L19 7.5',
    close: 'm6 6 12 12M18 6 6 18',
    down: 'm6 9.5 6 6 6-6',
    search: 'M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13ZM15.3 15.3 20 20',
    plus: 'M12 5v14M5 12h14',
    minus: 'M5 12h14',
    dot: 'M12 14.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM12 12.5v-1',
    unknown: 'M8.5 8.5A3.6 3.6 0 0 1 12 5.5c2 0 3.6 1.3 3.6 3.2 0 2.6-3.6 2.8-3.6 5.3M12 18.5v.01',
    show: 'M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12ZM12 14.8a2.8 2.8 0 1 0 0-5.6 2.8 2.8 0 0 0 0 5.6Z',
    hide: 'M10 5.7a8.7 8.7 0 0 1 2-.2c6 0 9.5 6.5 9.5 6.5a15 15 0 0 1-2.6 3.3M6.2 7.2A15 15 0 0 0 2.5 12S6 18.5 12 18.5a9 9 0 0 0 4.5-1.2M4 4l16 16',
    copy: 'M9 9h10v11H9zM15 9V4H5v11h4',
    link: 'M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7l-1.3 1.3M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7l1.3-1.3',
    download: 'M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M4 19.5h16',
    trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13'
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  /** Decoration only: the words next to it, or the label of its button, say what it means. */
  let { name, size = 1.125 }: { name: IconName; /** In rem. */ size?: number } = $props();
</script>

<svg style:width="{size}rem" style:height="{size}rem" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>

<style>
  svg { flex: none; }
</style>
