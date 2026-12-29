import { prefersReducedMotion } from 'svelte/motion';
import { prefs } from '../state/prefs.svelte';

/** What the style sheets go by: everything, `less` where the system asks for reduced motion and only fades are left, or nothing at all. */
export const motion = (): 'on' | 'less' | 'off' => (!prefs.motion ? 'off' : prefersReducedMotion.current ? 'less' : 'on');
/** Whether anything may move: not when animations are off in Settings or the system asks for reduced motion. */
export const motionOn = (): boolean => motion() === 'on';
