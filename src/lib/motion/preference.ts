import { prefersReducedMotion } from 'svelte/motion';
import { prefs } from '../state/prefs.svelte';

/** Whether anything may move: not when animations are off in Settings or the system asks for reduced motion. */
export const motionOn = (): boolean => prefs.motion && !prefersReducedMotion.current;
