<script lang="ts">
  // A stand-in for the Overview page: real art, real text colours, every prop of the backdrop on a switch. For development only.
  import { Backdrop, measureArt, scene, type Art, type RGB, type SceneGame } from '..';

  const q = new URLSearchParams(location.search);
  const ART = 'https://enka.network/ui/';
  const GAMES: Record<
    SceneGame,
    {
      title: string;
      bg: [string, string];
      accent: [string, string];
      text: string;
      muted: string;
      font: string;
      names: string[];
      art: string[];
    }
  > = {
    genshin: {
      title: 'Genshin Impact',
      bg: ['#0C1020', '#DFE8F4'],
      accent: ['#E3CF9C', '#38568C'],
      text: '#F1EEE6',
      muted: '#AEB2C4',
      font: 'Georgia, serif',
      names: ['First banner', 'Second banner'],
      art: ['UI_Gacha_AvatarImg_Furina.png', 'UI_Gacha_AvatarImg_Shougun.png']
    },
    star_rail: {
      title: 'Honkai: Star Rail',
      bg: ['#0A0918', '#E4E5F3'],
      accent: ['#8AD7FF', '#4048C4'],
      text: '#EEF1FA',
      muted: '#A6AAC6',
      font: 'Verdana, sans-serif',
      names: ['First banner', 'Second banner'],
      art: ['hsr/SpriteOutput/AvatarDrawCard/1306.png', 'hsr/SpriteOutput/AvatarDrawCard/1309.png']
    },
    zenless: {
      title: 'Zenless Zone Zero',
      bg: ['#121310', '#E9EBE0'],
      accent: ['#D6F633', '#4D6A00'],
      text: '#F4F5EE',
      muted: '#ADB0A2',
      font: 'Impact, sans-serif',
      names: ['First banner', 'Second banner'],
      art: ['zzz/IconRole13.png', 'zzz/IconRole31.png']
    }
  };
  let game = $state((q.get('game') ?? 'genshin') as SceneGame);
  let day = $state(q.has('light'));
  let heat = $state(Number(q.get('heat') ?? 0.4));
  let dim = $state(Number(q.get('dim') ?? 0));
  let motion = $state(q.get('motion') !== '0');
  let shown = $state(true);
  let found = $state<(Art | null)[]>([]);
  const bare = q.has('bare');
  const g = $derived(GAMES[game]);
  const i = $derived(day ? 1 : 0);
  const hues = $derived.by((): RGB[] | null => {
    const [a, b] = found;
    return a && b ? [a.hues[0], b.hues[0]] : a ? a.hues : null;
  });
  $effect(() => {
    const now = game;
    void Promise.all(GAMES[now].art.map((u) => measureArt(ART + u))).then((r) => {
      if (game === now) found = r;
    });
  });
  function open(next: SceneGame) {
    game = next;
    scene.pulse();
  }
  Object.assign(window, {
    demo: {
      open,
      scene,
      set: (p: Partial<{ day: boolean; heat: number; dim: number; motion: boolean; shown: boolean }>) => {
        day = p.day ?? day;
        heat = p.heat ?? heat;
        dim = p.dim ?? dim;
        motion = p.motion ?? motion;
        shown = p.shown ?? shown;
      },
      found: () => found,
      measure: measureArt
    }
  });
</script>

{#if shown}
  <Backdrop {game} bg={g.bg[i]} accent={g.accent[i]} {day} {hues} {heat} {dim} {motion} />
{/if}

{#if !bare}
  <div
    class="page"
    style:--text={day ? '#1a1c26' : g.text}
    style:--muted={day ? '#4d5162' : g.muted}
    style:--accent={g.accent[i]}
    style:--bg={g.bg[i]}
    style:--font={g.font}
  >
    <header>
      <h1>{g.title}</h1>
      {#each Object.keys(GAMES) as k (k)}<button onclick={() => open(k as SceneGame)}>{k}</button>{/each}
      <label><input type="checkbox" bind:checked={day} /> Light</label>
      <label><input type="checkbox" bind:checked={motion} /> Motion</label>
      <label>Pity <input type="range" min="0" max="1" step="0.01" bind:value={heat} /></label>
      <label>Dim <input type="range" min="0" max="1" step="0.01" bind:value={dim} /></label>
      <button onclick={(e) => scene.burst(e.clientX, e.clientY + 300)}>Burst</button>
    </header>
    <section>
      <div class="arts">
        {#each g.art as u, n (u)}
          <div class="unit">
            <img class:painting={found[n]?.kind !== 'cutout'} src={ART + u} alt="" />
            <h2>{g.names[n]}</h2>
            <p>Darkest Night Turns to Dawn<br /><b>13 d 11 h 24 m left</b></p>
          </div>
        {/each}
      </div>
      <div class="count">
        <strong>61</strong>
        <p>of 90 pulls</p>
        <b>Guaranteed featured</b>
        <p>Soft pity in 13</p>
      </div>
    </section>
    <p>Your last five-stars here: 74, 12, 81, 33, 77. Muted text sits straight on the scene, wherever the light goes.</p>
  </div>
{/if}

<style>
  :global(body) {
    margin: 0;
    font:
      15px/1.45 system-ui,
      sans-serif;
  }
  .page {
    padding: 0 40px 0 100px;
    color: var(--text);
  }
  header {
    display: flex;
    align-items: center;
    gap: 18px;
    height: 72px;
    color: var(--muted);
  }
  h1,
  h2,
  strong {
    font-family: var(--font);
    color: var(--text);
    margin: 0;
  }
  h1 {
    font-size: 24px;
  }
  h2 {
    font-size: 32px;
  }
  p {
    margin: 4px 0;
    color: var(--muted);
  }
  section {
    display: grid;
    grid-template: minmax(0, 1fr) / 1fr 320px;
    height: 690px;
  }
  .arts {
    display: grid;
    grid-template: minmax(0, 1fr) / 1fr 1fr;
    min-height: 0;
  }
  .unit {
    display: flex;
    flex-direction: column;
    justify-content: end;
    min-width: 0;
    min-height: 0;
  }
  .unit b {
    color: var(--text);
  }
  img {
    flex: 1;
    min-height: 0;
    width: 116%;
    margin: 0 -8%;
    object-fit: contain;
  }
  img.painting {
    object-fit: cover;
    -webkit-mask-image: radial-gradient(ellipse 50% 52% at 50% 48%, #000 58%, transparent 100%);
    mask-image: radial-gradient(ellipse 50% 52% at 50% 48%, #000 58%, transparent 100%);
  }
  .count {
    align-self: center;
    text-align: center;
  }
  strong {
    font-size: 112px;
    font-weight: 400;
    line-height: 1;
  }
</style>
