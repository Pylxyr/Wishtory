export type SceneGame = 'genshin' | 'star_rail' | 'zenless';
/** Red, green and blue from 0 to 1, as sRGB. */
export type RGB = [number, number, number];

/** Everything the page tells the scene, already free of CSS. */
export interface Look {
  game: SceneGame;
  day: boolean;
  bg: RGB;
  accent: RGB;
  hues: RGB[] | null;
  /** The faintest text colour that sits straight on the scene. The brightness limit follows from it. */
  ink: RGB;
  heat: number;
  dim: number;
  motion: boolean;
}

/** What the page can ask of a running scene. The worker takes the same calls as messages. */
export interface SceneCalls {
  look(look: Look): void;
  /** Size of the canvas in real screen pixels, and how many of them make one CSS pixel. */
  size(width: number, height: number, dpr: number): void;
  shown(visible: boolean): void;
  /** Pointer position from -1 to 1 on both axes, up being positive. */
  pointer(x: number, y: number): void;
  pulse(): void;
  /** A point from 0 to 1 on both axes, down being positive, as in the page. */
  burst(x: number, y: number): void;
}

export type SceneCall = { [K in keyof SceneCalls]: [K, ...Parameters<SceneCalls[K]>] }[keyof SceneCalls];

/** What a running scene reports back. */
export type SceneNews =
  | { kind: 'drawn' }
  | { kind: 'lost' }
  | { kind: 'failed' }
  | { kind: 'level'; level: number };
