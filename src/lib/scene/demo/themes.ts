import type { SceneGame } from '../types';

type Pair = [night: string, day: string];

/** The app's own themes, copied: this folder must run without the app. Base, accent, quiet text. */
export const THEMES: Record<SceneGame, { bg: Pair; accent: Pair; muted: Pair }> = {
  genshin: { bg: ['#0c1020', '#dfe8f4'], accent: ['#e3cf9c', '#38568c'], muted: ['#aeb2c4', '#4d5162'] },
  star_rail: { bg: ['#0a0918', '#e4e5f3'], accent: ['#8ad7ff', '#4a4fd1'], muted: ['#a6aac6', '#4d5162'] },
  zenless: { bg: ['#121310', '#e9ebe0'], accent: ['#d6f633', '#4d6a00'], muted: ['#adb0a2', '#50544a'] }
};
/** Gold text. By day as dark as the quiet text, or it would pale the whole scene. */
export const GOLD: Pair = ['#f2bd4b', '#6f4900'];

/** The root font size of the app for a window. */
export const rem = (w: number, h: number) => Math.min(25.6, Math.max(16, 6.4 + Math.min(w * 0.005, h * 0.008889)));
