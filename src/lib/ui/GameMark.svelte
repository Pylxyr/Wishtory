<script lang="ts">
  // Each game's own mark, drawn here in its own shapes and none of them a logo. Genshin has the wish star in a broken ring, as
  // its emblem has where a picture is missing; Star Rail a planet with its rail around it; Zenless a screen with an aerial.
  import type { GameId } from '../backend/types.gen';

  let { game, size = 1.75 }: { game: GameId; size?: number } = $props();
</script>

<svg viewBox="0 0 32 32" aria-hidden="true" style:--size="{size}rem">
  {#if game === 'genshin'}
    <path d="M16 .5C17.4 10.4 21.6 14.6 31.5 16 21.6 17.4 17.4 21.6 16 31.5 14.6 21.6 10.4 17.4.5 16 10.4 14.6 14.6 10.4 16 .5Z" />
    <path class="line" stroke-width="1.5" d="M27.7 21.7A13 13 0 0 1 21.7 27.7M10.3 27.7A13 13 0 0 1 4.3 21.7M4.3 10.3A13 13 0 0 1 10.3 4.3M21.7 4.3A13 13 0 0 1 27.7 10.3" />
  {:else if game === 'star_rail'}
    <circle cx="16" cy="16" r="7.5" />
    <path class="line" stroke-width="2.2" d="M9.2 13.2C4.8 15 2 17.3 2.6 19.2c.9 2.7 8 2.6 15.8-.3s13.4-7.4 12.4-10.1c-.7-1.9-4.3-2.3-9.1-1.3" />
  {:else}
    <path d="M3 9h22l4 4v16H3ZM7 13v12h18V13Z" fill-rule="evenodd" />
    <path d="M9.5 3 16 8.5 22.5 3l1.8 2.1L17.9 10h-3.8L7.7 5.1ZM9 23l8-8h4l-8 8ZM17 23l6-6v4l-2 2Z" />
  {/if}
</svg>

<style>
  svg { display: block; width: var(--size); height: var(--size); fill: currentColor; }
  .line { fill: none; stroke: currentColor; stroke-linecap: round; }
</style>
